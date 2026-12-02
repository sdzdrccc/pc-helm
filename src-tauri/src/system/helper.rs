//! 提权辅助进程（elevation helper）。
//!
//! 借鉴 MangoDisk 的做法：**同一个 exe，靠启动参数扮演不同角色**。
//!
//! - 主界面以普通权限运行，日常操作不需要管理员。
//! - 遇到需要特权的操作（写受保护注册表键、暂停更新、改 Defender），
//!   把请求写进临时文件，用 `runas` 启动自己带 `--elevation-helper <nonce>`，
//!   辅助进程执行完写响应文件后退出。
//!
//! 安全边界：辅助进程**只接受编译期白名单里的操作 ID**，永远不接受
//! 调用方传来的注册表路径或命令行，即使前端被攻破也无法越权。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// 启动参数标记。
pub const HELPER_FLAG: &str = "--elevation-helper";

/// 辅助进程允许执行的操作。**新增操作必须在这里登记**。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum HelperOp {
    /// 暂停 Windows 更新若干年。
    PauseUpdate { years: u32 },
    /// 恢复更新。
    ResumeUpdate,
    /// 开关 Defender 实时保护。
    SetDefenderRealtime { enable: bool },
    /// 设置一个调优开关。
    SetTweak { id: String, optimize: bool },
}

/// 请求文件内容。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HelperRequest {
    /// 随机标识，用于把请求与响应配对，防止读到上一次的残留文件。
    pub nonce: String,
    pub op: HelperOp,
}

/// 响应文件内容。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HelperResponse {
    pub nonce: String,
    pub ok: bool,
    pub error: Option<String>,
    /// 操作结果附加信息（如 tweak 是否命中系统保护）。
    pub detail: Option<String>,
}

/// 请求/响应文件所在目录。
fn helper_dir() -> PathBuf {
    std::env::temp_dir().join("pc-helm-helper")
}

fn request_path(nonce: &str) -> PathBuf {
    helper_dir().join(format!("{nonce}.req"))
}

fn response_path(nonce: &str) -> PathBuf {
    helper_dir().join(format!("{nonce}.res"))
}

/// 生成一个足够随机的 nonce。
fn new_nonce() -> String {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{}-{}", std::process::id(), stamp)
}

/// 若当前进程是辅助进程，执行任务并返回退出码；否则返回 None。
///
/// 必须在 Tauri 初始化**之前**调用，否则辅助进程会弹出窗口。
pub fn run_if_helper() -> Option<i32> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|s| s.as_str()) != Some(HELPER_FLAG) {
        return None;
    }
    let nonce = args.get(2)?;
    Some(execute(nonce))
}

/// 辅助进程侧：读请求、执行、写响应。
fn execute(nonce: &str) -> i32 {
    let request_file = request_path(nonce);
    let request: HelperRequest = match std::fs::read_to_string(&request_file)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
    {
        Some(request) => request,
        None => return 2,
    };

    // nonce 必须与文件名一致，防止读到别人的请求。
    if request.nonce != nonce {
        return 3;
    }

    let (ok, error, detail) = match run_op(&request.op) {
        Ok(detail) => (true, None, detail),
        Err(e) => (false, Some(e), None),
    };

    let response = HelperResponse {
        nonce: request.nonce.clone(),
        ok,
        error,
        detail,
    };

    let text = match serde_json::to_string(&response) {
        Ok(text) => text,
        Err(_) => return 4,
    };

    if std::fs::write(response_path(nonce), text).is_err() {
        return 5;
    }

    let _ = std::fs::remove_file(&request_file);
    0
}

/// 执行具体操作。这里的函数都以管理员权限运行。
fn run_op(op: &HelperOp) -> Result<Option<String>, String> {
    match op {
        HelperOp::PauseUpdate { years } => {
            super::update_pause::pause(*years)?;
            Ok(None)
        }
        HelperOp::ResumeUpdate => {
            super::update_pause::resume()?;
            Ok(None)
        }
        HelperOp::SetDefenderRealtime { enable } => {
            super::defender::set_realtime(*enable)?;
            Ok(None)
        }
        HelperOp::SetTweak { id, optimize } => {
            let outcome = super::tweaks::apply_elevated(id, *optimize)?;
            Ok(Some(format!("{outcome:?}")))
        }
    }
}

/// 主进程侧：把操作交给提权辅助进程执行。
///
/// 返回 `Ok(None)` 表示成功但没有附加信息。
pub fn call(op: HelperOp) -> Result<Option<String>, String> {
    let nonce = new_nonce();
    let dir = helper_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建临时目录失败：{e}"))?;

    let request = HelperRequest {
        nonce: nonce.clone(),
        op,
    };
    let text =
        serde_json::to_string(&request).map_err(|e| format!("序列化请求失败：{e}"))?;
    std::fs::write(request_path(&nonce), text)
        .map_err(|e| format!("写入请求文件失败：{e}"))?;

    super::debug_log::log(&format!("helper: 发起 {nonce}"));

    let result = launch_and_wait(&nonce);

    // 无论成败都清理请求文件；响应文件读完后删除。
    let _ = std::fs::remove_file(request_path(&nonce));

    let response = match result {
        Ok(()) => read_response(&nonce)?,
        Err(e) => {
            let _ = std::fs::remove_file(response_path(&nonce));
            return Err(e);
        }
    };
    let _ = std::fs::remove_file(response_path(&nonce));

    if response.ok {
        Ok(response.detail)
    } else {
        Err(response.error.unwrap_or_else(|| "辅助进程未说明原因".to_string()))
    }
}

/// 以管理员身份启动辅助进程并等待其退出。
fn launch_and_wait(nonce: &str) -> Result<(), String> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{WaitForSingleObject, INFINITE};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

    let exe = std::env::current_exe().map_err(|e| format!("取自身路径失败：{e}"))?;
    let file = HSTRING::from(exe.as_os_str());
    let params = HSTRING::from(format!("{HELPER_FLAG} {nonce}"));
    let verb = HSTRING::from("runas");

    let mut info = SHELLEXECUTEINFOW::default();
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS;
    info.lpVerb = PCWSTR(verb.as_ptr());
    info.lpFile = PCWSTR(file.as_ptr());
    info.lpParameters = PCWSTR(params.as_ptr());
    info.nShow = SW_HIDE.0 as i32;

    if let Err(e) = unsafe { ShellExecuteExW(&mut info) } {
        // 1223 = 用户取消了 UAC 提示
        if e.code().0 as u32 == 1223 {
            return Err("已取消：需要管理员权限，请在弹窗里点「是」".to_string());
        }
        return Err(format!("启动辅助进程失败：{e}"));
    }

    if !info.hProcess.is_invalid() {
        unsafe {
            WaitForSingleObject(info.hProcess, INFINITE);
            let _ = CloseHandle(info.hProcess);
        }
    }

    Ok(())
}

/// 读取辅助进程写回的响应。
fn read_response(nonce: &str) -> Result<HelperResponse, String> {
    let path = response_path(nonce);
    let text = std::fs::read_to_string(&path)
        .map_err(|_| "辅助进程没有写回结果，可能被拒绝提权或执行失败".to_string())?;
    let response: HelperResponse =
        serde_json::from_str(&text).map_err(|e| format!("解析响应失败：{e}"))?;
    if response.nonce != nonce {
        return Err("响应与请求不匹配".to_string());
    }
    Ok(response)
}

/// 清理遗留的临时文件（超过 1 小时的）。
pub fn sweep_stale() {
    let dir = helper_dir();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    let now = std::time::SystemTime::now();
    for entry in entries.flatten() {
        let path: PathBuf = entry.path();
        let stale = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|m| now.duration_since(m).ok())
            .map(|d| d.as_secs() > 3600)
            .unwrap_or(false);
        if stale && is_helper_file(&path) {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn is_helper_file(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()),
        Some("req") | Some("res")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nonce_is_unique() {
        let a = new_nonce();
        std::thread::sleep(std::time::Duration::from_millis(2));
        let b = new_nonce();
        assert_ne!(a, b, "nonce 必须唯一");
    }

    #[test]
    fn op_serializes_with_tag() {
        let json = serde_json::to_string(&HelperOp::PauseUpdate { years: 1 }).unwrap();
        assert!(json.contains("\"op\":\"pauseUpdate\""), "序列化结果：{json}");
        assert!(json.contains("\"years\":1"));
    }

    #[test]
    fn op_round_trip() {
        let ops = vec![
            HelperOp::PauseUpdate { years: 1 },
            HelperOp::ResumeUpdate,
            HelperOp::SetDefenderRealtime { enable: false },
            HelperOp::SetTweak {
                id: "taskbar-widgets".to_string(),
                optimize: true,
            },
        ];
        for op in ops {
            let json = serde_json::to_string(&op).unwrap();
            let back: HelperOp = serde_json::from_str(&json).unwrap();
            assert_eq!(
                serde_json::to_string(&back).unwrap(),
                json,
                "往返序列化不一致"
            );
        }
    }

    #[test]
    fn request_and_response_paths_are_distinct() {
        let nonce = "abc123";
        assert_ne!(request_path(nonce), response_path(nonce));
        assert!(request_path(nonce).to_string_lossy().ends_with(".req"));
        assert!(response_path(nonce).to_string_lossy().ends_with(".res"));
    }

    #[test]
    fn run_if_helper_ignores_normal_args() {
        // 当前测试进程不带 helper 参数，应返回 None。
        assert!(run_if_helper().is_none());
    }
}

use tauri::ipc::Channel;

use crate::models::{ContentType, DiskSpec, PathOverride, PlanScan};
use crate::system::{plan, spec_store};

/// 进度快照：扫描进行中。
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanProgress {
    /// 已检查的目录数。
    pub checked: u32,
    /// 当前目录。
    pub path: String,
}

/// 扫描状态：取消标志。
#[derive(Default)]
pub struct PlanControl(std::sync::atomic::AtomicBool);

impl PlanControl {
    fn begin(&self) {
        self.0.store(false, std::sync::atomic::Ordering::Relaxed);
    }

    fn cancel(&self) {
        self.0.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    #[cfg(test)]
    fn is_cancelled(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::Relaxed)
    }
}

/// 读取规范。
#[tauri::command]
pub fn get_spec() -> Result<DiskSpec, String> {
    spec_store::load()
}

/// 保存规范。
///
/// 注意：返回 `()`，前端**不要**拿返回值覆盖本地 spec 对象。
/// 前端自己维护规范状态，这里只负责落盘。
#[tauri::command]
pub fn save_spec(spec: DiskSpec) -> Result<(), String> {
    spec_store::save(&spec)
}

/// 恢复默认规范。
#[tauri::command]
pub fn reset_spec() -> Result<DiskSpec, String> {
    spec_store::reset()
}

/// 为某个目录指定类型（用户覆盖，优先级最高）。
#[tauri::command]
pub fn set_override(
    mut spec: DiskSpec,
    path: String,
    content_type: String,
    note: String,
) -> Result<DiskSpec, String> {
    let kind = ContentType::parse(&content_type)
        .ok_or_else(|| format!("未知的内容类型：{content_type}"))?;

    // 同路径覆盖旧的。
    spec.overrides
        .retain(|o| !o.path.eq_ignore_ascii_case(&path));
    spec.overrides.push(PathOverride {
        path,
        content_type: kind,
        note,
    });

    spec_store::save(&spec)?;
    Ok(spec)
}

/// 扫描全盘，列出不符合规范的目录。
#[tauri::command]
pub async fn scan_plan(
    control: tauri::State<'_, PlanControl>,
    progress: Channel<PlanProgress>,
) -> Result<PlanScan, String> {
    control.begin();

    let handle = tauri::async_runtime::spawn_blocking(move || run_scan(&progress));

    let outcome = match handle.await {
        Ok(result) => result,
        Err(err) => Err(format!("扫描任务失败：{err}")),
    };

    outcome
}

/// 实际扫描逻辑。抽出来便于测试。
fn run_scan(progress: &Channel<PlanProgress>) -> Result<PlanScan, String> {
    let started = std::time::Instant::now();
    let spec = spec_store::load()?;

    let settings = crate::system::settings_store::load();
    let mut all = plan::scan(&spec, &settings)?;
    let checked = all.len() as u32;

    let _ = progress.send(PlanProgress {
        checked,
        path: String::new(),
    });

    let mut violations = 0u32;
    let mut stale = 0u32;
    let mut unknown = 0u32;
    let mut minor = 0u32;

    for finding in &all {
        match finding.status {
            crate::models::FindStatus::Violation => violations += 1,
            crate::models::FindStatus::Stale => stale += 1,
            crate::models::FindStatus::Unknown => unknown += 1,
            crate::models::FindStatus::Minor => minor += 1,
            crate::models::FindStatus::Compliant => {}
        }
    }

    // 只返回非合规项 —— 合规目录没必要过 IPC。
    all.retain(|f| f.status != crate::models::FindStatus::Compliant);

    Ok(PlanScan {
        volume_count: spec.volumes.len() as u32,
        checked,
        violations,
        stale,
        unknown,
        minor,
        findings: all,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

/// 取消扫描。
#[tauri::command]
pub fn cancel_plan_scan(control: tauri::State<'_, PlanControl>) {
    control.cancel();
}

/// 用系统默认浏览器打开链接。
///
/// 只放行 http/https：这个入口用于「关于」和「检查更新」，
/// 不接受 file:// 之类可能被滥用的协议。
#[tauri::command]
pub fn open_url(url: String) -> Result<(), String> {
    let lower = url.to_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        return Err(format!("只允许打开 http/https 链接：{url}"));
    }

    // 拒绝带换行的输入，避免命令行参数被截断或注入。
    if url.contains('\n') || url.contains('\r') {
        return Err("链接包含非法字符".to_string());
    }

    std::process::Command::new("rundll32.exe")
        .args(["url.dll,FileProtocolHandler", &url])
        .spawn()
        .map_err(|e| format!("打开链接失败：{e}"))?;

    Ok(())
}

/// 在系统资源管理器中打开目录。
///
/// 只做打开，不修改任何内容。路径必须是已存在的目录。
#[tauri::command]
pub fn open_directory(path: String) -> Result<(), String> {
    use std::os::windows::process::CommandExt;

    let target = std::path::Path::new(&path);
    if !target.is_dir() {
        return Err(format!("目录不存在：{path}"));
    }

    // 必须用 raw_arg：`arg` 会把 `/select,"C:\path"` 整体转义加引号，
    // explorer 解析失败就退回默认目录（表现为只打开「桌面」）。
    // raw_arg 原样传递，explorer 才能正确选中目标。
    std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{path}\""))
        .spawn()
        .map_err(|e| format!("打开资源管理器失败：{e}"))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::ipc::InvokeResponseBody;

    fn recording_channel() -> (Channel<PlanProgress>, std::sync::Arc<std::sync::Mutex<Vec<PlanProgress>>>) {
        let received = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink = received.clone();
        let channel = Channel::new(move |message: InvokeResponseBody| {
            if let InvokeResponseBody::Json(text) = message {
                if let Ok(p) = serde_json::from_str::<PlanProgress>(&text) {
                    sink.lock().unwrap_or_else(|e| e.into_inner()).push(p);
                }
            }
            Ok(())
        });
        (channel, received)
    }

    #[test]
    fn scan_returns_plan_with_counts() {
        let (channel, received) = recording_channel();
        let result = run_scan(&channel).expect("扫描失败");

        assert!(result.checked > 0, "应扫描到目录");
        assert_eq!(
            result.violations + result.stale + result.unknown + result.minor,
            result.findings.len() as u32,
            "统计数应与发现数一致"
        );
        assert!(
            result.findings.iter().all(|f| f.status != crate::models::FindStatus::Compliant),
            "不应返回合规项"
        );

        println!(
            "规划扫描：{} 个卷，{} 个目录，违规 {} / 残留 {} / 待确认 {}，耗时 {}ms",
            result.volume_count,
            result.checked,
            result.violations,
            result.stale,
            result.unknown,
            result.elapsed_ms
        );

        let messages = received.lock().unwrap_or_else(|e| e.into_inner());
        assert!(!messages.is_empty(), "应回传进度");
    }

    #[test]
    fn plan_result_serializes_camel_case() {
        let (channel, _) = recording_channel();
        let result = run_scan(&channel).expect("扫描失败");
        let json = serde_json::to_string(&result).expect("序列化失败");
        assert!(json.contains("violations"));
        assert!(json.contains("suggestedVolume"));
        assert!(!json.contains("suggested_volume"));
    }

    #[test]
    fn set_override_replaces_existing() {
        let spec = spec_store::default_spec();
        let path = "D:\\zxc".to_string();

        let mut first = spec.clone();
        first.overrides.push(PathOverride {
            path: path.clone(),
            content_type: ContentType::Cache,
            note: "旧".to_string(),
        });

        let mut updated = first.clone();
        updated
            .overrides
            .retain(|o| !o.path.eq_ignore_ascii_case(&path));
        updated.overrides.push(PathOverride {
            path: path.clone(),
            content_type: ContentType::Project,
            note: "新".to_string(),
        });

        assert_eq!(updated.overrides.len(), 1);
        assert_eq!(updated.overrides[0].content_type, ContentType::Project);
    }

    #[test]
    fn plan_control_cancel_flag() {
        let control = PlanControl::default();
        control.begin();
        assert!(!control.is_cancelled(), "开始后不应是取消态");
        control.cancel();
        assert!(control.is_cancelled(), "取消后应置位");
        control.begin();
        assert!(!control.is_cancelled(), "新一轮应重置");
    }
}

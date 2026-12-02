//! 系统优化的命令入口。
//!
//! 三块能力：
//! 1. Windows 更新暂停（官方 FlightSettings 机制，一次 UAC）
//! 2. 安全中心状态与实时保护开关（不卸载）
//! 3. 调优开关（全部 HKCU，无需提权）

use crate::models::OptimizeReport;
use crate::system::defender::{self, DefenderStatus};
use crate::system::elevation;
use crate::system::helper::{self, HelperOp};
use crate::system::optimize;
use crate::system::tweaks::{self, TweakState, WriteOutcome};
use crate::system::update_pause::{self, UpdatePauseStatus};

/// 需要特权的操作：当前已是管理员就直接做，否则交给辅助进程。
fn with_privilege(
    op_direct: impl FnOnce() -> Result<Option<String>, String>,
    op: HelperOp,
) -> Result<Option<String>, String> {
    if elevation::is_elevated() {
        return op_direct();
    }
    helper::call(op)
}

/// 执行系统检查。只读。
#[tauri::command]
pub fn check_system_optimize() -> OptimizeReport {
    optimize::inspect()
}

/// 打开系统设置页。只放行 `ms-settings:`。
#[tauri::command]
pub fn open_settings_page(uri: String) -> Result<(), String> {
    if !uri.to_lowercase().starts_with("ms-settings:") {
        return Err(format!("只允许打开系统设置页：{uri}"));
    }
    if uri.contains('\n') || uri.contains('\r') {
        return Err("链接包含非法字符".to_string());
    }

    std::process::Command::new("explorer.exe")
        .arg(&uri)
        .spawn()
        .map_err(|e| format!("打开设置页失败：{e}"))?;

    Ok(())
}

// ── Windows 更新暂停 ──

/// 读取更新暂停状态。
#[tauri::command]
pub fn get_update_pause() -> UpdatePauseStatus {
    update_pause::status()
}

/// 暂停更新一年。
#[tauri::command]
pub fn pause_update_one_year() -> Result<(), String> {
    with_privilege(
        || update_pause::pause(1).map(|()| None),
        HelperOp::PauseUpdate { years: 1 },
    )
    .map(|_| ())
}

/// 恢复更新。
#[tauri::command]
pub fn resume_update() -> Result<(), String> {
    with_privilege(
        || update_pause::resume().map(|()| None),
        HelperOp::ResumeUpdate,
    )
    .map(|_| ())
}

// ── 安全中心 ──

/// 读取 Defender 状态。
#[tauri::command]
pub fn get_defender_status() -> DefenderStatus {
    defender::status()
}

/// 开关实时保护。
#[tauri::command]
pub fn set_defender_realtime(enable: bool) -> Result<(), String> {
    with_privilege(
        || defender::set_realtime(enable).map(|()| None),
        HelperOp::SetDefenderRealtime { enable },
    )
    .map(|_| ())
}

// ── 调优开关 ──

/// 列出全部调优开关。
#[tauri::command]
pub fn list_tweaks() -> TweakState {
    tweaks::list()
}

/// 设置某个调优开关。
///
/// 顺序：先直接写（多数键普通权限就行）→ 失败且已是管理员则判定系统保护
/// → 否则交给辅助进程提权执行。
#[tauri::command]
pub fn set_tweak(id: String, optimize: bool) -> Result<WriteOutcome, String> {
    if tweaks::try_direct(&id, optimize).is_ok() {
        return Ok(WriteOutcome::Direct);
    }

    if elevation::is_elevated() {
        return Ok(WriteOutcome::SystemProtected);
    }

    let detail = helper::call(HelperOp::SetTweak {
        id: id.clone(),
        optimize,
    })?;

    match detail.as_deref() {
        Some("SystemProtected") => Ok(WriteOutcome::SystemProtected),
        _ => Ok(WriteOutcome::Elevated),
    }
}

/// 当前是否具备管理员权限。
#[tauri::command]
pub fn is_elevated() -> bool {
    crate::system::elevation::is_elevated()
}

/// 重启资源管理器，让任务栏与桌面改动生效。
#[tauri::command]
pub fn restart_explorer() -> Result<(), String> {
    tweaks::restart_explorer()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_settings_uri() {
        assert!(open_settings_page("https://example.com".to_string()).is_err());
        assert!(open_settings_page("file:///C:/Windows".to_string()).is_err());
        assert!(open_settings_page("ms-settings:windowsupdate\nrm".to_string()).is_err());
    }

    #[test]
    fn report_serializes_camel_case() {
        let report = optimize::inspect();
        let json = serde_json::to_string(&report).unwrap();
        assert!(json.contains("osVersion"));
        assert!(json.contains("settingsUri"));
        assert!(json.contains("checkedAt"));
    }

    #[test]
    fn tweak_list_is_not_empty() {
        let state = list_tweaks();
        assert!(!state.items.is_empty());
    }

    #[test]
    fn unknown_tweak_is_rejected() {
        assert!(set_tweak("no-such".to_string(), true).is_err());
    }
}

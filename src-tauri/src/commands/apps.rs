use tauri::command;

use crate::models::PreinstalledApp;
use crate::system::apps;

/// 前端调用入口：列出 LTSC 差异预装应用。纯只读。
#[command]
pub fn list_preinstalled_apps() -> Result<Vec<PreinstalledApp>, String> {
    apps::list_preinstalled_apps()
}

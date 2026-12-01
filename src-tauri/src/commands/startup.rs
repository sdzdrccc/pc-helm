use tauri::command;

use crate::models::StartupEntry;
use crate::system::startup;

/// 前端调用入口：读取全部启动项。纯只读。
#[command]
pub fn list_startup_entries() -> Result<Vec<StartupEntry>, String> {
    startup::list_startup_entries()
}

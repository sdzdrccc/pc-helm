use tauri::command;

use crate::models::DiskInfo;
use crate::system::disk;

/// 前端调用入口：枚举所有磁盘卷。纯只读。
#[command]
pub fn list_disks() -> Result<Vec<DiskInfo>, String> {
    disk::list_disks()
}

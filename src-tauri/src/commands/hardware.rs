use tauri::command;

use crate::models::hardware::HardwareSection;
use crate::system::hardware;

/// 前端调用入口：读取分类硬件信息。纯只读。
#[command]
pub fn get_hardware_info() -> Result<Vec<HardwareSection>, String> {
    hardware::get_hardware_info()
}

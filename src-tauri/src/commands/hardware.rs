use tauri::command;

use crate::models::HardwareInfo;
use crate::system::hardware;

/// 前端调用入口：读取硬件信息。纯只读。
#[command]
pub fn get_hardware_info() -> Result<HardwareInfo, String> {
    hardware::get_hardware_info()
}

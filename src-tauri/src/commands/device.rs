use tauri::command;

use crate::models::DeviceInfo;
use crate::system::device;

/// 前端调用入口：读取本机设备信息。纯只读。
#[command]
pub fn get_device_info() -> Result<DeviceInfo, String> {
    device::get_device_info()
}

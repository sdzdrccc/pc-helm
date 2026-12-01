use serde::Serialize;

/// 本机设备信息。
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    /// 计算机名。
    pub name: String,
    /// Windows 版本，中文显示名。
    pub os_version: String,
}

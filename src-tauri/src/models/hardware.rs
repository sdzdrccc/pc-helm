use serde::Serialize;

/// 硬件检测结果。
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HardwareInfo {
    pub cpu: String,
    pub cpu_cores: u32,
    pub memory_gb: u32,
    pub motherboard: String,
    pub gpu: String,
    pub architecture: String,
}

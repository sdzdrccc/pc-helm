use serde::Serialize;

/// 单个磁盘卷的信息。
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DiskInfo {
    /// 盘符，如 "C:"。
    pub letter: String,
    /// 卷标，可能为空。
    pub label: String,
    /// 文件系统，如 NTFS。
    pub file_system: String,
    /// 类型：固定 / 可移动 / 网络 / 光驱 / 内存盘。
    pub kind: String,
    /// 总容量 GB。
    pub total_gb: f64,
    /// 可用容量 GB。
    pub free_gb: f64,
    /// 已用百分比 0-100。
    pub used_percent: u8,
}

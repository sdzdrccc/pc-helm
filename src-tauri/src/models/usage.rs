use serde::{Deserialize, Serialize};

/// 扫描结果里的一条记录：一个目录或一个文件。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UsageNode {
    /// 条目名（不含路径）。
    pub name: String,
    /// 完整路径。
    pub path: String,
    /// 是否是目录。
    pub is_dir: bool,
    /// 实际磁盘占用字节（目录为整棵子树的汇总）。
    pub bytes: u64,
    /// 逻辑大小字节（目录为整棵子树的汇总）。
    pub logical_bytes: u64,
    /// 子树内的文件数。
    pub file_count: u32,
}

/// 扫描进度快照：某个直属子项已算完。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UsageProgress {
    /// 已算完的子项路径。
    pub path: String,
    /// 该子项的实际占用字节。
    pub bytes: u64,
    /// 该子项的逻辑大小字节。
    pub logical_bytes: u64,
    /// 该子项的文件数。
    pub file_count: u32,
    /// 是否是目录。
    pub is_dir: bool,
}

/// 一次目录扫描的完整结果。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UsageScan {
    /// 被扫描的目录。
    pub path: String,
    /// 直属子项，按实际占用降序。
    pub entries: Vec<UsageNode>,
    /// 整棵子树的总实际占用。
    pub total_bytes: u64,
    /// 整棵子树的总逻辑大小。
    pub total_logical_bytes: u64,
    /// 整棵子树的文件数。
    pub total_files: u32,
    /// 扫描耗时毫秒。
    pub elapsed_ms: u64,
    /// 跳过的重解析点（符号链接 / Junction）数量。
    pub skipped_links: u32,
    /// 因权限不足无法读取的目录数量。
    pub denied_dirs: u32,
    /// 判定为硬链接重复、只计一次的份数。
    pub hardlink_dupes: u32,
}

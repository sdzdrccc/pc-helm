use serde::Serialize;

/// 硬件信息中的一条键值。
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HardwareItem {
    pub label: String,
    pub value: String,
}

/// 一个硬件分类（可展开）。
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HardwareSection {
    /// 分类名，如「处理器」。
    pub title: String,
    /// 收起时显示的一行摘要。
    pub summary: String,
    /// 展开后的详情。
    pub items: Vec<HardwareItem>,
}

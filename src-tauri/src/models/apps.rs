use serde::Serialize;

/// 一条预装应用记录（仅普通版有、LTSC 精简版没有的那些）。
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PreinstalledApp {
    /// 中文显示名。
    pub name: String,
    /// Appx 包名（family name）。
    pub package: String,
    /// 类别。
    pub category: String,
    /// 说明。
    pub note: String,
}

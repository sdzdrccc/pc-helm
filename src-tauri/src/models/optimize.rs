use serde::{Deserialize, Serialize};

/// 单项检查的结论。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Verdict {
    /// 已经是推荐状态。
    Ok,
    /// 建议调整。
    Suggest,
    /// 仅需了解，没有明确建议（需要实测或涉及取舍）。
    Info,
}

/// 一条优化检查项。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OptimizeItem {
    /// 稳定标识，前端用来记住折叠状态。
    pub id: String,
    /// 所属步骤，对应指南章节。
    pub group: String,
    /// 检查项名称。
    pub title: String,
    /// 当前状态的人话描述。
    pub status: String,
    /// 结论。
    pub verdict: Verdict,
    /// 建议做什么。
    pub advice: String,
    /// 跳转用的 ms-settings: URI，没有则为空。
    pub settings_uri: Option<String>,
}

impl OptimizeItem {
    pub fn new(
        id: &str,
        group: &str,
        title: &str,
        status: String,
        verdict: Verdict,
        advice: &str,
        settings_uri: Option<&str>,
    ) -> Self {
        Self {
            id: id.to_string(),
            group: group.to_string(),
            title: title.to_string(),
            status,
            verdict,
            advice: advice.to_string(),
            settings_uri: settings_uri.map(|s| s.to_string()),
        }
    }
}

/// 一次系统检查的汇总。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OptimizeReport {
    /// 系统版本描述，如 "Windows 11 24H2 · 26100.9974"。
    pub os_version: String,
    /// 全部检查项。
    pub items: Vec<OptimizeItem>,
    /// 检测时间（毫秒时间戳）。
    pub checked_at: i64,
}

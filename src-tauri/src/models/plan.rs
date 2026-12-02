use serde::{Deserialize, Serialize};

/// 内容类型。八类细分 + 未识别兜底。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum ContentType {
    /// 系统组件。
    System,
    /// 桌面应用。
    Application,
    /// 游戏与游戏平台。
    Game,
    /// 源码与工程。
    Project,
    /// 可再生缓存。
    Cache,
    /// 用户数据（聊天记录、接收文件等）。
    UserData,
    /// 图片 / 视频 / 音频。
    Media,
    /// 冷数据与归档。
    Archive,
    /// 未识别 —— 不参与合规判断。
    Unknown,
}

impl ContentType {
    /// 中文显示名。
    pub fn label(self) -> &'static str {
        match self {
            ContentType::System => "系统",
            ContentType::Application => "应用",
            ContentType::Game => "游戏",
            ContentType::Project => "项目",
            ContentType::Cache => "缓存",
            ContentType::UserData => "用户数据",
            ContentType::Media => "媒体",
            ContentType::Archive => "归档",
            ContentType::Unknown => "未知",
        }
    }

    /// 全部可配置类型（不含 Unknown）。
    pub const CONFIGURABLE: [ContentType; 8] = [
        ContentType::System,
        ContentType::Application,
        ContentType::Game,
        ContentType::Project,
        ContentType::Cache,
        ContentType::UserData,
        ContentType::Media,
        ContentType::Archive,
    ];

    /// 从字符串解析（用于前端传递）。
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "system" | "System" => Some(ContentType::System),
            "application" | "Application" => Some(ContentType::Application),
            "game" | "Game" => Some(ContentType::Game),
            "project" | "Project" => Some(ContentType::Project),
            "cache" | "Cache" => Some(ContentType::Cache),
            "userData" | "UserData" => Some(ContentType::UserData),
            "media" | "Media" => Some(ContentType::Media),
            "archive" | "Archive" => Some(ContentType::Archive),
            "unknown" | "Unknown" => Some(ContentType::Unknown),
            _ => None,
        }
    }
}

/// 识别置信度。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Confidence {
    /// 用户手动指定。
    Confirmed,
    /// 规则或特征推断。
    Probable,
    /// 未识别。
    Unknown,
}

impl Confidence {
    pub fn label(self) -> &'static str {
        match self {
            Confidence::Confirmed => "确认",
            Confidence::Probable => "可能",
            Confidence::Unknown => "未知",
        }
    }
}

/// 发现状态。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum FindStatus {
    /// 不符合规范，且值得处理。
    Violation,
    /// 不符合规范但体量太小，搬移收益低于风险，不建议处理。
    Minor,
    /// 无法识别，待人工确认。
    Unknown,
    /// 疑似残留（长期无写入的空壳或旧版本文件）。
    Stale,
    /// 符合规范（不显示）。
    Compliant,
}

/// 单块盘的规范策略。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VolumePolicy {
    /// 盘符标识，如 "C:"。
    pub volume_id: String,
    /// 盘符字母，如 "C"。
    pub drive: String,
    /// 该盘允许的内容类型。
    pub allowed_types: Vec<ContentType>,
}

/// 用户对单个目录的类型指定，优先级最高。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PathOverride {
    /// 完整路径。
    pub path: String,
    /// 用户指定的类型。
    pub content_type: ContentType,
    /// 备注。
    pub note: String,
}

/// 磁盘规范（spec.json 的根结构）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DiskSpec {
    /// 规范版本。
    pub version: u32,
    /// 最后更新时间。
    pub updated_at: String,
    /// 每盘策略。
    pub volumes: Vec<VolumePolicy>,
    /// 用户手动指定。
    pub overrides: Vec<PathOverride>,
}

impl DiskSpec {
    /// 找某盘的策略。
    pub fn policy_for(&self, volume_id: &str) -> Option<&VolumePolicy> {
        self.volumes
            .iter()
            .find(|v| v.volume_id.eq_ignore_ascii_case(volume_id))
    }

    /// 找某盘的策略（可变）。
    pub fn policy_for_mut(&mut self, volume_id: &str) -> Option<&mut VolumePolicy> {
        self.volumes
            .iter_mut()
            .find(|v| v.volume_id.eq_ignore_ascii_case(volume_id))
    }

    /// 用户是否指定了某个路径的类型。
    pub fn override_for(&self, path: &str) -> Option<&PathOverride> {
        self.overrides
            .iter()
            .find(|o| o.path.eq_ignore_ascii_case(path))
    }
}

/// 扫描发现的一条目录记录。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    /// 完整路径。
    pub path: String,
    /// 目录名。
    pub name: String,
    /// 所属盘，如 "C:"。
    pub volume: String,
    /// 识别出的内容类型。
    pub content_type: ContentType,
    /// 置信度。
    pub confidence: Confidence,
    /// 识别依据。
    pub evidence: String,
    /// 实际磁盘占用字节。
    pub bytes: u64,
    /// 目录内文件数。
    pub file_count: u32,
    /// 发现状态。
    pub status: FindStatus,
    /// 违规原因，其他状态为空。
    pub reason: String,
    /// 建议目标盘，如 "E:"。活跃应用数据为空。
    pub suggested_volume: String,
    /// 目录内最后写入时间（毫秒时间戳）。
    pub last_write: Option<i64>,
}

/// 一次规划扫描的结果。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlanScan {
    /// 扫描的卷数量。
    pub volume_count: u32,
    /// 检查的目录数。
    pub checked: u32,
    /// 违规目录数。
    pub violations: u32,
    /// 疑似残留数。
    pub stale: u32,
    /// 待确认数。
    pub unknown: u32,
    /// 小额违规数（不符合规范但体量太小，不建议处理）。
    pub minor: u32,
    /// 全部发现（含合规项，前端按需过滤）。
    pub findings: Vec<Finding>,
    /// 耗时毫秒。
    pub elapsed_ms: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_type_round_trip() {
        for kind in ContentType::CONFIGURABLE {
            let camel = serde_json::to_string(&kind).unwrap();
            let back: ContentType = serde_json::from_str(&camel).unwrap();
            assert_eq!(kind, back, "{camel} 往返不一致");
        }
    }

    #[test]
    fn finding_serializes_camel_case() {
        let finding = Finding {
            path: "C:\\Temp".to_string(),
            name: "Temp".to_string(),
            volume: "C:".to_string(),
            content_type: ContentType::Cache,
            confidence: Confidence::Probable,
            evidence: "目录名含 Temp".to_string(),
            bytes: 1024,
            file_count: 3,
            status: FindStatus::Violation,
            reason: "系统盘仅允许系统内容".to_string(),
            suggested_volume: "D:".to_string(),
            last_write: Some(1_700_000_000_000),
        };
        let json = serde_json::to_string(&finding).unwrap();
        assert!(json.contains("contentType"), "缺少 camelCase 字段");
        assert!(json.contains("fileCount"));
        assert!(json.contains("suggestedVolume"));
        assert!(json.contains("lastWrite"));
        assert!(!json.contains("content_type"));
    }

    #[test]
    fn spec_lookup_by_volume() {
        let spec = DiskSpec {
            version: 1,
            updated_at: "now".to_string(),
            volumes: vec![VolumePolicy {
                volume_id: "C:".to_string(),
                drive: "C".to_string(),
                allowed_types: vec![ContentType::System],
            }],
            overrides: vec![PathOverride {
                path: "D:\\zxc".to_string(),
                content_type: ContentType::Project,
                note: "工程".to_string(),
            }],
        };
        assert!(spec.policy_for("c:").is_some(), "盘符查找应忽略大小写");
        assert!(spec.policy_for("D:").is_none());
        assert!(spec.override_for("d:\\ZXC").is_some());
    }
}

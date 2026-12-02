use serde::{Deserialize, Serialize};

/// 应用设置。存在 `%LOCALAPPDATA%\PC Helm\settings.json`。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    /// 设置版本，便于将来迁移。
    pub version: u32,
    /// 扫描递归深度。越深越准，也越慢。
    pub scan_depth: u32,
    /// 小额阈值（MB）。低于此值的违规不列为「需处理」。
    pub minor_threshold_mb: u64,
    /// 忽略的目录路径。命中的目录不报违规，但仍计入父目录大小。
    pub ignored_paths: Vec<String>,
    /// 界面主题：system / light / dark。
    #[serde(default = "default_theme")]
    pub theme: String,
}

fn default_theme() -> String {
    "system".to_string()
}

impl AppSettings {
    /// 允许的扫描深度范围。
    pub const DEPTH_MIN: u32 = 3;
    pub const DEPTH_MAX: u32 = 24;

    /// 允许的小额阈值范围（MB）。
    pub const THRESHOLD_MIN: u64 = 0;
    pub const THRESHOLD_MAX: u64 = 10_240;

    /// 小额阈值的字节表示。
    pub fn minor_threshold_bytes(&self) -> u64 {
        self.minor_threshold_mb.saturating_mul(1024 * 1024)
    }

    /// 某路径是否在忽略列表里（忽略大小写）。
    pub fn is_ignored(&self, path: &str) -> bool {
        self.ignored_paths
            .iter()
            .any(|item| item.eq_ignore_ascii_case(path))
    }

    /// 把越界的数值拉回合法范围。
    pub fn clamp(&mut self) {
        if !matches!(self.theme.as_str(), "system" | "light" | "dark") {
            self.theme = default_theme();
        }
        self.scan_depth = self.scan_depth.clamp(Self::DEPTH_MIN, Self::DEPTH_MAX);
        self.minor_threshold_mb = self
            .minor_threshold_mb
            .clamp(Self::THRESHOLD_MIN, Self::THRESHOLD_MAX);
        self.ignored_paths.sort();
        self.ignored_paths.dedup();
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            version: 1,
            // 8 层：实测覆盖 93% 的字节量，全盘约 9 秒。
            scan_depth: 8,
            // 100 MB：更小的目录搬移收益低于风险。
            minor_threshold_mb: 100,
            ignored_paths: Vec::new(),
            theme: default_theme(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_values_are_sane() {
        let settings = AppSettings::default();
        assert_eq!(settings.scan_depth, 8);
        assert_eq!(settings.minor_threshold_mb, 100);
        assert_eq!(settings.minor_threshold_bytes(), 100 * 1024 * 1024);
    }

    #[test]
    fn clamp_pulls_values_into_range() {
        let mut settings = AppSettings {
            version: 1,
            scan_depth: 999,
            minor_threshold_mb: 999_999,
            ignored_paths: vec![],
            theme: "system".to_string(),
        };
        settings.clamp();
        assert_eq!(settings.scan_depth, AppSettings::DEPTH_MAX);
        assert_eq!(settings.minor_threshold_mb, AppSettings::THRESHOLD_MAX);

        settings.scan_depth = 1;
        settings.clamp();
        assert_eq!(settings.scan_depth, AppSettings::DEPTH_MIN);
    }

    #[test]
    fn ignored_paths_match_case_insensitively() {
        let mut settings = AppSettings::default();
        settings.ignored_paths.push("C:\\Temp".to_string());
        assert!(settings.is_ignored("c:\\temp"));
        assert!(!settings.is_ignored("C:\\Temp2"));
    }

    #[test]
    fn serializes_camel_case() {
        let json = serde_json::to_string(&AppSettings::default()).unwrap();
        assert!(json.contains("scanDepth"));
        assert!(json.contains("minorThresholdMb"));
        assert!(json.contains("ignoredPaths"));
        assert!(!json.contains("scan_depth"));
    }
}

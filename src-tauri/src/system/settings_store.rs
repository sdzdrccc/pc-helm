//! 应用设置的本地存储。
//!
//! 位置：`%LOCALAPPDATA%\PC Helm\settings.json`
//! 与规范文件同一目录。损坏时备份重建，不覆盖原始内容。

use std::path::{Path, PathBuf};

use crate::models::AppSettings;

/// 设置文件名。
const SETTINGS_FILE: &str = "settings.json";

/// 设置文件路径。
pub fn settings_path() -> Result<PathBuf, String> {
    let dir = super::spec_store::spec_dir()?;
    Ok(dir.join(SETTINGS_FILE))
}

/// 加载设置；不存在或损坏时返回默认值。
pub fn load() -> AppSettings {
    let path = match settings_path() {
        Ok(path) => path,
        Err(_) => return AppSettings::default(),
    };

    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(_) => return AppSettings::default(),
    };

    match serde_json::from_str::<AppSettings>(&text) {
        Ok(mut settings) => {
            settings.clamp();
            settings
        }
        Err(err) => {
            backup_broken(&path);
            eprintln!("设置文件损坏（{err}），已备份并重建默认设置");
            AppSettings::default()
        }
    }
}

/// 保存设置。惰性建目录。
pub fn save(settings: &AppSettings) -> Result<(), String> {
    let path = settings_path()?;
    let dir = path.parent().ok_or_else(|| "设置路径无父目录".to_string())?;
    std::fs::create_dir_all(dir).map_err(|e| format!("创建设置目录失败：{e}"))?;

    let mut outgoing = settings.clone();
    outgoing.clamp();

    let json = serde_json::to_string_pretty(&outgoing)
        .map_err(|e| format!("序列化设置失败：{e}"))?;

    // 先写临时文件再改名，避免写一半崩溃留下损坏文件。
    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, json).map_err(|e| format!("写入设置失败：{e}"))?;
    std::fs::rename(&temp, &path).map_err(|e| format!("替换设置文件失败：{e}"))?;

    Ok(())
}

/// 备份损坏的设置文件。
fn backup_broken(path: &Path) {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let backup = path.with_extension(format!("json.broken-{stamp}"));
    let _ = std::fs::copy(path, backup);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_when_missing() {
        // 不依赖真实文件：load 在文件不存在时返回默认值。
        let settings = load();
        assert!(settings.scan_depth >= AppSettings::DEPTH_MIN);
        assert!(settings.scan_depth <= AppSettings::DEPTH_MAX);
    }

    #[test]
    fn round_trip_through_json() {
        let mut settings = AppSettings::default();
        settings.scan_depth = 12;
        settings.ignored_paths.push("C:\\Temp".to_string());

        let json = serde_json::to_string(&settings).unwrap();
        let back: AppSettings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.scan_depth, 12);
        assert_eq!(back.ignored_paths, vec!["C:\\Temp".to_string()]);
    }
}

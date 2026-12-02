use crate::models::AppSettings;
use crate::system::settings_store;

/// 读取应用设置。
#[tauri::command]
pub fn get_settings() -> AppSettings {
    settings_store::load()
}

/// 保存应用设置。
#[tauri::command]
pub fn save_settings(settings: AppSettings) -> Result<AppSettings, String> {
    let mut outgoing = settings;
    outgoing.clamp();
    settings_store::save(&outgoing)?;
    // 回传规范化后的值，前端据此刷新控件。
    Ok(outgoing)
}

/// 把目录加入忽略列表。
#[tauri::command]
pub fn ignore_path(path: String) -> Result<AppSettings, String> {
    let mut settings = settings_store::load();
    if !settings.is_ignored(&path) {
        settings.ignored_paths.push(path);
    }
    settings.clamp();
    settings_store::save(&settings)?;
    Ok(settings)
}

/// 从忽略列表移除目录。
#[tauri::command]
pub fn unignore_path(path: String) -> Result<AppSettings, String> {
    let mut settings = settings_store::load();
    settings
        .ignored_paths
        .retain(|item| !item.eq_ignore_ascii_case(&path));
    settings_store::save(&settings)?;
    Ok(settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_camel_case() {
        let json = serde_json::to_string(&AppSettings::default()).unwrap();
        assert!(json.contains("scanDepth"));
        assert!(json.contains("ignoredPaths"));
    }

    #[test]
    fn clamp_applied_on_save_payload() {
        let mut settings = AppSettings::default();
        settings.scan_depth = 999;
        settings.clamp();
        assert_eq!(settings.scan_depth, AppSettings::DEPTH_MAX);
    }
}

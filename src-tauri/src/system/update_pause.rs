//! Windows 更新暂停。
//!
//! 走微软预留的官方机制（`HKLM\SOFTWARE\Microsoft\WindowsUpdate\UX\Settings`），
//! 不是禁用服务：不禁 wuauserv、不影响 Store、不影响手动打补丁、随时可恢复。
//!
//! 官方 UI 只允许暂停 5 周；`FlightSettingsMaxPauseDays` 决定下拉菜单的上限，
//! 三个 `Pause*` 键决定实际截止时间。

use windows::core::w;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;

use crate::system::registry::read_reg_sz;

/// 更新设置所在的注册表路径。
const UX_SETTINGS: &str = "SOFTWARE\\Microsoft\\WindowsUpdate\\UX\\Settings";

/// 暂停状态。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePauseStatus {
    /// 是否处于暂停中。
    pub paused: bool,
    /// 暂停截止日期（原样返回注册表里的字符串），未暂停时为空。
    pub until: String,
    /// 距离截止还有几天，未暂停时为 0。
    pub days_left: i64,
}

/// 读取当前暂停状态。
pub fn status() -> UpdatePauseStatus {
    let until = read_reg_sz(
        HKEY_LOCAL_MACHINE,
        w!("SOFTWARE\\Microsoft\\WindowsUpdate\\UX\\Settings"),
        w!("PauseUpdatesExpiryTime"),
    )
    .unwrap_or_default();

    if until.is_empty() {
        return UpdatePauseStatus {
            paused: false,
            until: String::new(),
            days_left: 0,
        };
    }

    match days_until(&until) {
        Some(days) if days > 0 => UpdatePauseStatus {
            paused: true,
            until,
            days_left: days,
        },
        _ => UpdatePauseStatus {
            paused: false,
            until,
            days_left: 0,
        },
    }
}

/// 粗略计算截止日期距今还有几天。只用于展示，不做精确日历。
fn days_until(iso: &str) -> Option<i64> {
    let date = iso.split('T').next()?;
    let mut parts = date.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: i64 = parts.next()?.parse().ok()?;
    let day: i64 = parts.next()?.parse().ok()?;
    if !(2000..=2200).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }

    let target = to_days(year, month, day);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs() as i64
        / 86_400;
    Some(target - now)
}

/// 自 1970-01-01 起的天数。
fn to_days(year: i64, month: i64, day: i64) -> i64 {
    let mut days = 0i64;
    for y in 1970..year {
        days += if is_leap(y) { 366 } else { 365 };
    }
    const MONTH_DAYS: [i64; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    for m in 1..month {
        days += MONTH_DAYS[(m - 1) as usize];
        if m == 2 && is_leap(year) {
            days += 1;
        }
    }
    days + day - 1
}

fn is_leap(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// 生成暂停用的 .reg 内容。
///
/// `days` 是暂停天数：同时写入「最大可暂停天数」和三个截止时间。
fn build_pause_reg(days: u32) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let start = format_iso(now);
    let end = format_iso(now + days as u64 * 86_400);

    format!(
        "Windows Registry Editor Version 5.00\r\n\r\n\
[HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\WindowsUpdate\\UX\\Settings]\r\n\
\"FlightSettingsMaxPauseDays\"=dword:{:08x}\r\n\
\"PauseUpdatesStartTime\"=\"{start}\"\r\n\
\"PauseUpdatesExpiryTime\"=\"{end}\"\r\n\
\"PauseFeatureUpdatesStartTime\"=\"{start}\"\r\n\
\"PauseFeatureUpdatesEndTime\"=\"{end}\"\r\n\
\"PauseQualityUpdatesStartTime\"=\"{start}\"\r\n\
\"PauseQualityUpdatesEndTime\"=\"{end}\"\r\n",
        days.max(35)
    )
}

/// 生成恢复用的 .reg 内容（删除这些值，回到系统默认）。
fn build_resume_reg() -> String {
    "Windows Registry Editor Version 5.00\r\n\r\n\
[HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\WindowsUpdate\\UX\\Settings]\r\n\
\"PauseUpdatesStartTime\"=-\r\n\
\"PauseUpdatesExpiryTime\"=-\r\n\
\"PauseFeatureUpdatesStartTime\"=-\r\n\
\"PauseFeatureUpdatesEndTime\"=-\r\n\
\"PauseQualityUpdatesStartTime\"=-\r\n\
\"PauseQualityUpdatesEndTime\"=-\r\n\
\"FlightSettingsMaxPauseDays\"=-\r\n"
        .to_string()
}

/// 把 Unix 秒格式化成 `YYYY-MM-DDTHH:MM:SSZ`。
fn format_iso(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (y, m, d) = from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// 自 1970-01-01 起的天数转回年月日。
fn from_days(mut days: i64) -> (i64, i64, i64) {
    let mut year = 1970;
    loop {
        let len = if is_leap(year) { 366 } else { 365 };
        if days < len {
            break;
        }
        days -= len;
        year += 1;
    }
    const MONTH_DAYS: [i64; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut month = 1;
    loop {
        let mut len = MONTH_DAYS[(month - 1) as usize];
        if month == 2 && is_leap(year) {
            len += 1;
        }
        if days < len {
            break;
        }
        days -= len;
        month += 1;
    }
    (year, month, days + 1)
}

/// 通过 `.reg` 导入提权写入注册表。
///
/// 一次 UAC 完成全部改动，比逐条 `reg add` 弹多次框好得多。
pub fn apply_reg(content: &str) -> Result<(), String> {
    let path = std::env::temp_dir().join("pc-helm-regedit.reg");
    std::fs::write(&path, content).map_err(|e| format!("写入临时文件失败：{e}"))?;

    // reg.exe 的路径参数用双引号包住，防止用户名带空格。
    let command = format!(
        "$p = Start-Process -FilePath reg.exe -ArgumentList 'import','\"{}\"' -Verb RunAs -Wait -PassThru; \
         Write-Output $p.ExitCode",
        path.display()
    );

    let output = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &command])
        .output()
        .map_err(|e| format!("调用 PowerShell 失败：{e}"))?;

    let _ = std::fs::remove_file(&path);

    let text = String::from_utf8_lossy(&output.stdout);
    let code = text.trim();

    if code.is_empty() {
        // 用户取消了 UAC：PowerShell 会抛「操作已被用户取消」。
        let err = String::from_utf8_lossy(&output.stderr);
        if err.contains("取消") || err.to_lowercase().contains("cancel") {
            return Err("已取消（需要在弹出的窗口里允许管理员权限）".to_string());
        }
        return Err(format!("提权执行未返回结果：{}", err.trim()));
    }

    if code != "0" {
        return Err(format!("注册表导入失败，退出码 {code}"));
    }
    Ok(())
}

/// 暂停更新若干年。
pub fn pause(years: u32) -> Result<(), String> {
    if !(1..=20).contains(&years) {
        return Err(format!("暂停年限需在 1–20 年之间，收到 {years}"));
    }
    // 一年按 365 天算；这里只为「暂停到很久以后」，不需要闰年精度。
    apply_reg(&build_pause_reg(years * 365))
}

/// 恢复更新（清除暂停标记）。
pub fn resume() -> Result<(), String> {
    apply_reg(&build_resume_reg())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_round_trip() {
        // 2026-12-02T12:00:00Z = 1796212800
        let secs = 1_796_212_800u64;
        let iso = format_iso(secs);
        assert_eq!(iso, "2026-12-02T12:00:00Z", "格式化结果不符：{iso}");
        let days = days_until(&iso).expect("应能解析");
        // 与当前时间比较只验证符号合理性，不绑定具体日期。
        assert!(days.abs() < 4000, "天数差距异常：{days}");
    }

    #[test]
    fn pause_reg_contains_all_keys() {
        let reg = build_pause_reg(3650);
        assert!(reg.contains("FlightSettingsMaxPauseDays"));
        assert!(reg.contains("PauseUpdatesExpiryTime"));
        assert!(reg.contains("PauseFeatureUpdatesEndTime"));
        assert!(reg.contains("PauseQualityUpdatesEndTime"));
        // 3650 的十六进制是 e42
        assert!(reg.contains("00000e42"), "天数十六进制不对：{reg}");
    }

    #[test]
    fn resume_reg_deletes_values() {
        let reg = build_resume_reg();
        assert!(reg.contains("\"PauseUpdatesExpiryTime\"=-"));
    }

    #[test]
    fn pause_rejects_out_of_range() {
        assert!(pause(0).is_err());
        assert!(pause(21).is_err());
    }

    #[test]
    fn status_reads_without_crashing() {
        // 只验证能读、不崩，具体值取决于本机。
        let status = status();
        assert!(status.days_left >= 0);
    }
}

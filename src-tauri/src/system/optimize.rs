//! 系统优化检查：全部只读。
//!
//! 设计立场：**不做「一键优化」**。
//!
//! 「优化指南」里大量条目是有害或收益极低的（禁 Windows Update、禁 Defender、
//! 关页面文件、SSD 碎片整理……），一键执行等于把风险打包塞给用户。
//! 这里只做三件事：读出当前状态、标注是否值得改、给一个直达设置页的入口。
//! 改不改、怎么改，由用户决定。

use std::path::Path;

use windows::core::w;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;

use crate::models::{OptimizeItem, OptimizeReport, Verdict};
use crate::system::registry::{read_reg_dword, read_reg_sz};

/// 电源计划 GUID → 名称。
const POWER_SCHEMES: &[(&str, &str)] = &[
    ("381b4222-f694-41f0-9685-ff5bb260df2e", "平衡"),
    ("8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c", "高性能"),
    ("a1841308-3541-4fab-bc81-f71556f20b4a", "节能"),
    ("e9a42b02-d5df-448d-aa00-03f14749eb61", "卓越性能"),
];

/// 已停止安全更新的版本（家用 / 专业版）。数据来自微软生命周期页，2026-12 核对。
fn version_support(display_version: &str) -> Option<&'static str> {
    match display_version.to_uppercase().as_str() {
        "24H2" => Some("家用/专业版已于 2026-11 停止安全更新，建议升级到 25H2 或 26H2"),
        "23H2" => Some("已停止安全更新，建议升级"),
        "22H2" => Some("已停止安全更新，建议升级"),
        _ => None,
    }
}

/// 执行全部检查。
pub fn inspect() -> OptimizeReport {
    let current_version = read_reg_sz(
        HKEY_LOCAL_MACHINE,
        w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
        w!("DisplayVersion"),
    )
    .unwrap_or_default();

    let build = read_reg_sz(
        HKEY_LOCAL_MACHINE,
        w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
        w!("CurrentBuild"),
    )
    .unwrap_or_default();

    let ubr = read_reg_dword(
        HKEY_LOCAL_MACHINE,
        w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
        w!("UBR"),
    )
    .unwrap_or(0);

    let os_version = if current_version.is_empty() {
        format!("未知版本 · {build}.{ubr}")
    } else {
        format!("Windows 11 {current_version} · {build}.{ubr}")
    };

    let mut items = Vec::new();
    items.extend(check_update(&current_version));
    items.push(check_power());
    items.extend(check_appearance());
    items.extend(check_storage());
    items.extend(check_gaming());
    items.extend(check_security());
    items.push(check_start_recommendations());

    OptimizeReport {
        os_version,
        items,
        checked_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0),
    }
}

/// 步骤 1：系统更新。
fn check_update(display_version: &str) -> Vec<OptimizeItem> {
    let mut items = Vec::new();

    // 1.1 版本支持状态
    match version_support(display_version) {
        Some(warning) => items.push(OptimizeItem::new(
            "os-support",
            "系统更新",
            "版本支持状态",
            display_version.to_string(),
            Verdict::Suggest,
            warning,
            Some("ms-settings:windowsupdate"),
        )),
        None => items.push(OptimizeItem::new(
            "os-support",
            "系统更新",
            "版本支持状态",
            format!("{display_version}（支持期内）"),
            Verdict::Ok,
            "当前版本仍在安全更新支持期内，保持自动更新即可。",
            Some("ms-settings:windowsupdate"),
        )),
    }

    // 1.2 上次检查更新时间
    let last = read_reg_sz(
        HKEY_LOCAL_MACHINE,
        w!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\WindowsUpdate\\Auto Update\\Results\\Detect"),
        w!("LastSuccessTime"),
    )
    .unwrap_or_default();

    if last.is_empty() {
        items.push(OptimizeItem::new(
            "update-check",
            "系统更新",
            "上次检查更新",
            "无记录".to_string(),
            Verdict::Info,
            "系统可能从未成功检查过更新，建议手动检查一次。",
            Some("ms-settings:windowsupdate"),
        ));
    } else {
        // 记录形如 2026-11-20 10:30:00，只取日期部分做粗略判断。
        let days = days_since_date(&last);
        let (verdict, advice) = match days {
            Some(d) if d > 45 => (
                Verdict::Suggest,
                "超过 45 天未检查更新，建议现在检查一次。",
            ),
            Some(_) => (Verdict::Ok, "近期检查过更新，保持即可。"),
            None => (Verdict::Info, "无法解析检查时间，建议手动确认一次。"),
        };
        items.push(OptimizeItem::new(
            "update-check",
            "系统更新",
            "上次检查更新",
            last.clone(),
            verdict,
            advice,
            Some("ms-settings:windowsupdate"),
        ));
    }

    items
}

/// 粗略计算某个日期距今天数。只为「是否超过 45 天」服务，不做精确日历运算。
fn days_since_date(text: &str) -> Option<i64> {
    let date = text.split_whitespace().next()?;
    let mut parts = date.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: i64 = parts.next()?.parse().ok()?;
    let day: i64 = parts.next()?.parse().ok()?;
    if !(2000..=2200).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day)
    {
        return None;
    }

    // 自 2000-01-01 起的天数，够用且不引入日期库。
    let mut days = 0i64;
    for y in 2000..year {
        days += if is_leap(y) { 366 } else { 365 };
    }
    const MONTH_DAYS: [i64; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    for m in 1..month {
        days += MONTH_DAYS[(m - 1) as usize];
        if m == 2 && is_leap(year) {
            days += 1;
        }
    }
    days += day - 1;

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs() as i64;
    let today = now / 86_400 + 10_957; // 2000-01-01 的 Unix 天数
    Some(today - days)
}

fn is_leap(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// 步骤 2：电源。
fn check_power() -> OptimizeItem {
    let guid = read_reg_sz(
        HKEY_LOCAL_MACHINE,
        w!("SYSTEM\\CurrentControlSet\\Control\\Power\\User\\PowerSchemes"),
        w!("ActivePowerScheme"),
    )
    .unwrap_or_default();

    let name = POWER_SCHEMES
        .iter()
        .find(|(id, _)| id.eq_ignore_ascii_case(&guid))
        .map(|(_, name)| *name);

    match name {
        Some(scheme) if scheme == "平衡" || scheme == "节能" => OptimizeItem::new(
            "power-plan",
            "电源",
            "电源计划",
            scheme.to_string(),
            Verdict::Suggest,
            "台式机或插电使用时可切到「高性能」；笔记本用电池时保持「平衡」更省电。",
            Some("ms-settings:powersleep"),
        ),
        Some(scheme) => OptimizeItem::new(
            "power-plan",
            "电源",
            "电源计划",
            scheme.to_string(),
            Verdict::Ok,
            "已使用高性能计划，注意笔记本不插电时功耗与发热会上升。",
            Some("ms-settings:powersleep"),
        ),
        None => OptimizeItem::new(
            "power-plan",
            "电源",
            "电源计划",
            "自定义或未知".to_string(),
            Verdict::Info,
            "当前使用自定义电源计划，请自行确认是否符合使用场景。",
            Some("ms-settings:powersleep"),
        ),
    }
}

/// 步骤 3：外观与响应。
fn check_appearance() -> Vec<OptimizeItem> {
    let mut items = Vec::new();

    let fx = read_reg_dword(
        HKEY_CURRENT_USER,
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VisualEffects"),
        w!("VisualFXSetting"),
    )
    .unwrap_or(0);

    // 0=让 Windows 选择，1=最佳外观，2=最佳性能，3=自定义
    let (status, verdict, advice) = match fx {
        2 => (
            "最佳性能".to_string(),
            Verdict::Ok,
            "已关闭大部分动画效果。若想找回缩略图，可在自定义里只勾选「显示缩略图」。",
        ),
        3 => (
            "自定义".to_string(),
            Verdict::Info,
            "已自定义视觉效果，按需保留即可。",
        ),
        _ => (
            "最佳外观 / 系统决定".to_string(),
            Verdict::Suggest,
            "老机器或核显可改为「最佳性能」；但要保留「显示缩略图」，否则图片只显示图标。",
        ),
    };
    items.push(OptimizeItem::new(
        "visual-effects",
        "外观与响应",
        "视觉效果",
        status,
        verdict,
        advice,
        None,
    ));

    let transparency = read_reg_dword(
        HKEY_CURRENT_USER,
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
        w!("EnableTransparency"),
    )
    .unwrap_or(1);

    items.push(OptimizeItem::new(
        "transparency",
        "外观与响应",
        "透明效果",
        if transparency == 0 { "已关闭" } else { "开启" }.to_string(),
        if transparency == 0 {
            Verdict::Ok
        } else {
            Verdict::Suggest
        },
        if transparency == 0 {
            "已关闭透明效果。"
        } else {
            "核显或高分屏机型关闭后合成开销略降；独显机器收益很小，可忽略。"
        },
        Some("ms-settings:colors"),
    ));

    items
}

/// 步骤 4：存储。
fn check_storage() -> Vec<OptimizeItem> {
    let mut items = Vec::new();

    // 4.1 系统盘剩余空间
    if let Ok(disks) = crate::system::disk::list_disks() {
        if let Some(c) = disks.iter().find(|d| d.letter.eq_ignore_ascii_case("C:")) {
            let ratio = if c.total_gb > 0.0 {
                c.free_gb / c.total_gb
            } else {
                1.0
            };
            let percent = (ratio * 100.0).round() as i64;
            items.push(OptimizeItem::new(
                "disk-free",
                "存储",
                "系统盘剩余空间",
                format!("{:.1} GB 可用（{}%）", c.free_gb, percent),
                if percent < 15 {
                    Verdict::Suggest
                } else {
                    Verdict::Ok
                },
                if percent < 15 {
                    "低于 15%，会影响更新安装与缓存写入。建议清理临时文件或把大目录迁到其他盘。"
                } else {
                    "空间充足，保持即可。"
                },
                Some("ms-settings:storagesense"),
            ));
        }
    }

    // 4.2 存储感知
    let sense = read_reg_dword(
        HKEY_CURRENT_USER,
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\StorageSense\\Parameters\\StoragePolicy"),
        w!("01"),
    )
    .unwrap_or(0);

    items.push(OptimizeItem::new(
        "storage-sense",
        "存储",
        "存储感知",
        if sense == 0 { "未开启" } else { "已开启" }.to_string(),
        if sense == 0 {
            Verdict::Suggest
        } else {
            Verdict::Ok
        },
        if sense == 0 {
            "开启后系统会自动清理临时文件与回收站，不需要手动干预。"
        } else {
            "已开启，保持即可。"
        },
        Some("ms-settings:storagesense"),
    ));

    // 4.3 临时文件体积
    let temp_bytes = temp_dir_size();
    if temp_bytes > 0 {
        let mb = temp_bytes as f64 / 1024.0 / 1024.0;
        items.push(OptimizeItem::new(
            "temp-size",
            "存储",
            "用户临时文件",
            format!("{mb:.0} MB"),
            if mb > 1024.0 {
                Verdict::Suggest
            } else {
                Verdict::Ok
            },
            if mb > 1024.0 {
                "超过 1 GB，可用「存储感知」或磁盘清理回收。"
            } else {
                "体积正常。"
            },
            Some("ms-settings:storagesense"),
        ));
    }

    items
}

/// 统计用户临时目录体积，只下探 4 层并限制文件数，避免拖慢检查。
fn temp_dir_size() -> u64 {
    let temp = match std::env::var("TEMP") {
        Ok(path) => path,
        Err(_) => return 0,
    };
    let mut total = 0u64;
    let mut budget = 5000u32;
    walk_size(Path::new(&temp), 0, &mut total, &mut budget);
    total
}

fn walk_size(dir: &Path, depth: u32, total: &mut u64, budget: &mut u32) {
    if depth > 4 || *budget == 0 {
        return;
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        if *budget == 0 {
            return;
        }
        *budget -= 1;
        let path = entry.path();
        if let Ok(meta) = entry.metadata() {
            if meta.is_dir() {
                walk_size(&path, depth + 1, total, budget);
            } else {
                *total += meta.len();
            }
        }
    }
}

/// 步骤 5：游戏（只提示，不建议自动改）。
fn check_gaming() -> Vec<OptimizeItem> {
    let game_mode = read_reg_dword(
        HKEY_CURRENT_USER,
        w!("Software\\Microsoft\\GameBar"),
        w!("AutoGameModeEnabled"),
    )
    .unwrap_or(1);

    let hags = read_reg_dword(
        HKEY_LOCAL_MACHINE,
        w!("SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers"),
        w!("HwSchMode"),
    )
    .unwrap_or(1);

    vec![
        OptimizeItem::new(
            "game-mode",
            "游戏",
            "游戏模式",
            if game_mode == 0 { "已关闭" } else { "已开启" }.to_string(),
            Verdict::Info,
            "官方建议开启；个别机器关闭后帧数更稳。建议开/关各测一局，以实测为准。",
            Some("ms-settings:gaming-gamemode"),
        ),
        OptimizeItem::new(
            "hags",
            "游戏",
            "硬件加速 GPU 计划",
            if hags >= 2 { "已开启" } else { "已关闭" }.to_string(),
            Verdict::Info,
            "收益因显卡与游戏而异，需重启生效。建议实测帧数与延迟后再决定。",
            Some("ms-settings:display-advancedgraphics"),
        ),
    ]
}

/// 步骤 6：安全（只提示，明确不建议为了性能关闭）。
fn check_security() -> Vec<OptimizeItem> {
    let hvci = read_reg_dword(
        HKEY_LOCAL_MACHINE,
        w!("SYSTEM\\CurrentControlSet\\Control\\DeviceGuard\\Scenarios\\HypervisorEnforcedCodeIntegrity"),
        w!("Enabled"),
    )
    .unwrap_or(0);

    let telemetry = read_reg_dword(
        HKEY_LOCAL_MACHINE,
        w!("SOFTWARE\\Policies\\Microsoft\\Windows\\DataCollection"),
        w!("AllowTelemetry"),
    );

    vec![
        OptimizeItem::new(
            "memory-integrity",
            "安全",
            "内存完整性",
            if hvci == 1 { "已开启" } else { "已关闭" }.to_string(),
            Verdict::Info,
            "开启会校验驱动完整性，有少量性能开销。日常与网银场景建议开启；\
             纯游戏主机且愿承担风险时才考虑关闭，关闭后需重启。",
            Some("ms-settings:windowsdefender"),
        ),
        OptimizeItem::new(
            "telemetry",
            "安全",
            "诊断数据级别",
            match telemetry {
                Ok(0) => "仅必需".to_string(),
                Ok(1) => "必需".to_string(),
                Ok(2) => "增强".to_string(),
                Ok(3) => "完整".to_string(),
                _ => "未设置（默认）".to_string(),
            },
            Verdict::Info,
            "这是隐私偏好，不是性能项。系统默认值通常已经够用。",
            Some("ms-settings:privacy"),
        ),
    ]
}

/// 步骤 7：界面减负。
fn check_start_recommendations() -> OptimizeItem {
    let recommend = read_reg_dword(
        HKEY_CURRENT_USER,
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager"),
        w!("SubscribedContent-338389Enabled"),
    )
    .unwrap_or(1);

    OptimizeItem::new(
        "start-recommend",
        "界面减负",
        "开始菜单推荐内容",
        if recommend == 0 { "已关闭" } else { "开启" }.to_string(),
        if recommend == 0 {
            Verdict::Ok
        } else {
            Verdict::Suggest
        },
        if recommend == 0 {
            "已关闭，保持即可。"
        } else {
            "关闭后开始菜单不再推送应用建议，纯属清爽，无功能损失。"
        },
        Some("ms-settings:personalization-start"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspect_returns_items_on_real_machine() {
        let report = inspect();
        assert!(!report.items.is_empty(), "应至少产出一项检查");
        assert!(!report.os_version.is_empty());
        // 每项都必须有结论与建议，不能留空。
        for item in &report.items {
            assert!(!item.title.is_empty(), "检查项缺标题：{}", item.id);
            assert!(!item.status.is_empty(), "检查项缺状态：{}", item.id);
            assert!(!item.advice.is_empty(), "检查项缺建议：{}", item.id);
        }
    }

    #[test]
    fn ids_are_unique() {
        let report = inspect();
        let mut seen = std::collections::HashSet::new();
        for item in &report.items {
            assert!(seen.insert(item.id.clone()), "重复的检查项 id：{}", item.id);
        }
    }

    #[test]
    fn version_support_flags_end_of_life() {
        assert!(version_support("24H2").is_some(), "24H2 家用版已停更");
        assert!(version_support("23H2").is_some());
        assert!(version_support("26H2").is_none(), "26H2 在支持期内");
        assert!(version_support("25H2").is_none());
    }

    #[test]
    fn days_since_date_parses_registry_format() {
        // 今天算起，昨天应约等于 1 天。
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        let yesterday = now - 86_400;
        let days_total = yesterday / 86_400 + 10_957;
        let mut y = 2000i64;
        let mut rest = days_total;
        loop {
            let len = if is_leap(y) { 366 } else { 365 };
            if rest < len {
                break;
            }
            rest -= len;
            y += 1;
        }
        const MONTH_DAYS: [i64; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        let mut m = 1;
        while rest >= MONTH_DAYS[(m - 1) as usize] {
            rest -= MONTH_DAYS[(m - 1) as usize];
            m += 1;
        }
        let text = format!("{y}-{m:02}-{day:02} 12:00:00", day = rest + 1);
        let parsed = days_since_date(&text).expect("应能解析");
        assert!(
            (parsed - 1).abs() <= 1,
            "昨天距今天数应约为 1，实际 {parsed}（输入 {text}）"
        );
    }

    #[test]
    fn days_since_date_rejects_garbage() {
        assert!(days_since_date("").is_none());
        assert!(days_since_date("not-a-date").is_none());
        assert!(days_since_date("2026-13-01 00:00:00").is_none());
    }
}

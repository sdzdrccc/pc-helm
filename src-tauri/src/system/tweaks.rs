//! 系统调优开关：把不影响功能、只影响清爽度的设置关掉。
//!
//! 全部落在 `HKEY_CURRENT_USER`，**不需要管理员权限**，也不碰系统核心组件。
//!
//! 取舍原则（详见 README「系统优化」）：
//! - 只做「关了不损失功能」的项：广告、推荐、通知、外观。
//! - 有代价的（搜索索引、Edge 服务、CPU 核心数）不做，或只做提示。
//! - Defender 与 Windows Update 不在这里动。

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

use crate::system::registry::{read_reg_dword, write_reg_dword};

/// 内容投放（广告与推荐）所在键。
const CDM: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager";
/// 资源管理器高级设置。
const EXPLORER_ADV: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced";
/// 搜索设置。
const SEARCH: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Search";
/// 视觉效果。
const VISUAL_FX: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VisualEffects";
/// 策略键（删除确认）。
const POLICIES: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\Explorer";
/// 桌面图标。
const DESKTOP_ICONS: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\HideDesktopIcons\\NewStartPanel";
/// 「此电脑」图标的 CLSID。
const CLSID_COMPUTER: &str = "{20D04FE0-3AEA-1069-A2D8-08002B30309D}";

/// 一个开关的定义。
struct TweakDef {
    id: &'static str,
    group: &'static str,
    title: &'static str,
    /// 关掉之后会发生什么（人话）。
    detail: &'static str,
    subkey: &'static str,
    value: &'static str,
    /// 「已优化」对应的值。
    optimized: u32,
    /// 系统默认值（恢复时写回）。
    default_value: u32,
    /// 是否要重启资源管理器才生效。
    needs_explorer: bool,
}

/// 全部开关。顺序即界面顺序。
const TWEAKS: &[TweakDef] = &[
    // ── 任务栏 ──
    TweakDef {
        id: "taskbar-search",
        group: "任务栏",
        title: "隐藏任务栏搜索框",
        detail: "任务栏少一个搜索框，按 Win 键仍可搜索。",
        subkey: SEARCH,
        value: "SearchboxTaskbarMode",
        optimized: 0,
        default_value: 1,
        needs_explorer: true,
    },
    TweakDef {
        id: "taskbar-taskview",
        group: "任务栏",
        title: "关闭任务视图按钮",
        detail: "Win + Tab 仍可打开任务视图，只是不再占任务栏。",
        subkey: EXPLORER_ADV,
        value: "ShowTaskViewButton",
        optimized: 0,
        default_value: 1,
        needs_explorer: true,
    },
    TweakDef {
        id: "taskbar-widgets",
        group: "任务栏",
        title: "关闭小组件",
        detail: "少一个常驻的资讯进程，能省下内存与后台唤醒。",
        subkey: EXPLORER_ADV,
        value: "TaskbarDa",
        optimized: 0,
        default_value: 1,
        needs_explorer: true,
    },
    // ── 锁屏 ──
    TweakDef {
        id: "lockscreen-spotlight",
        group: "锁屏",
        title: "关闭锁屏聚焦推广",
        detail: "锁屏只显示你自己的壁纸，不再推送资讯与广告图。",
        subkey: CDM,
        value: "RotatingLockScreenEnabled",
        optimized: 0,
        default_value: 1,
        needs_explorer: false,
    },
    TweakDef {
        id: "lockscreen-tips",
        group: "锁屏",
        title: "关闭锁屏花絮提示",
        detail: "锁屏上不再出现「你知道吗」这类提示。",
        subkey: CDM,
        value: "RotatingLockScreenOverlayEnabled",
        optimized: 0,
        default_value: 1,
        needs_explorer: false,
    },
    // ── 开始菜单 ──
    TweakDef {
        id: "start-recommend",
        group: "开始菜单",
        title: "关闭应用推荐",
        detail: "开始菜单不再出现「建议的应用」。",
        subkey: CDM,
        value: "SubscribedContent-338389Enabled",
        optimized: 0,
        default_value: 1,
        needs_explorer: false,
    },
    TweakDef {
        id: "start-suggestions",
        group: "开始菜单",
        title: "关闭开始菜单提示",
        detail: "不再提示「了解此图片」「试试这个」之类。",
        subkey: CDM,
        value: "SubscribedContent-338388Enabled",
        optimized: 0,
        default_value: 1,
        needs_explorer: false,
    },
    // ── 通知与隐私 ──
    TweakDef {
        id: "settings-suggestions",
        group: "通知与隐私",
        title: "关闭设置页建议",
        detail: "设置应用里不再出现推荐卡片。",
        subkey: CDM,
        value: "SubscribedContent-338393Enabled",
        optimized: 0,
        default_value: 1,
        needs_explorer: false,
    },
    TweakDef {
        id: "notification-suggestions",
        group: "通知与隐私",
        title: "关闭提示与建议通知",
        detail: "不再弹「完成设备设置」「试试新功能」。",
        subkey: CDM,
        value: "SoftLandingEnabled",
        optimized: 0,
        default_value: 1,
        needs_explorer: false,
    },
    TweakDef {
        id: "privacy-ad-id",
        group: "通知与隐私",
        title: "关闭广告 ID",
        detail: "系统不再用你的使用习惯生成广告标识。",
        subkey: CDM,
        value: "SubscribedContent-338387Enabled",
        optimized: 0,
        default_value: 1,
        needs_explorer: false,
    },
    // ── 外观与桌面 ──
    TweakDef {
        id: "visual-effects",
        group: "外观与桌面",
        title: "视觉效果调为最佳性能",
        detail: "关闭窗口动画与淡入淡出，操作更跟手；缩略图保留。",
        subkey: VISUAL_FX,
        value: "VisualFXSetting",
        optimized: 2,
        default_value: 0,
        needs_explorer: false,
    },
    TweakDef {
        id: "delete-confirm",
        group: "外观与桌面",
        title: "删除时显示确认框",
        detail: "误删文件时多一道确认，避免直接进回收站。",
        subkey: POLICIES,
        value: "ConfirmFileDelete",
        optimized: 1,
        default_value: 0,
        needs_explorer: false,
    },
    TweakDef {
        id: "desktop-computer",
        group: "外观与桌面",
        title: "桌面显示「此电脑」图标",
        detail: "传统使用习惯；不需要可以再关掉。",
        subkey: DESKTOP_ICONS,
        value: CLSID_COMPUTER,
        optimized: 0,
        default_value: 1,
        needs_explorer: true,
    },
];

/// 开关的对外表示。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TweakItem {
    pub id: String,
    pub group: String,
    pub title: String,
    pub detail: String,
    /// 是否已处于「优化后」状态。
    pub optimized: bool,
    /// 是否需要重启资源管理器才生效。
    pub needs_explorer: bool,
}

/// 一个开关的完整快照。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TweakState {
    pub items: Vec<TweakItem>,
}

/// 读取全部开关的当前状态。
pub fn list() -> TweakState {
    let items = TWEAKS
        .iter()
        .map(|def| {
            let current = read_value(def);
            TweakItem {
                id: def.id.to_string(),
                group: def.group.to_string(),
                title: def.title.to_string(),
                detail: def.detail.to_string(),
                optimized: current == def.optimized,
                needs_explorer: def.needs_explorer,
            }
        })
        .collect();

    TweakState { items }
}

/// 设置某个开关。
///
/// 写入结果的来源。
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum WriteOutcome {
    /// 普通权限直接写入成功。
    Direct,
    /// 普通权限被拒，改用管理员权限写入成功。
    Elevated,
    /// 已是管理员仍被拒 —— 系统独占保护，只能走设置界面。
    SystemProtected,
}

/// 设置某个开关。
///
/// `optimize` 为 true 时写入优化值，false 时写回系统默认值。
pub fn set(id: &str, optimize: bool) -> Result<WriteOutcome, String> {
    let def = TWEAKS
        .iter()
        .find(|d| d.id == id)
        .ok_or_else(|| format!("未知的开关：{id}"))?;

    let target = if optimize {
        def.optimized
    } else {
        def.default_value
    };

    let elevated_now = super::elevation::is_elevated();
    super::debug_log::log(&format!(
        "tweak set: id={id} target={target} 当前管理员={elevated_now}"
    ));

    // 先走普通写入：大多数键（内容投放、视觉效果等）根本不需要提权。
    let subkey = HSTRING::from(def.subkey);
    let value = HSTRING::from(def.value);
    let direct = write_reg_dword(
        HKEY_CURRENT_USER,
        PCWSTR(subkey.as_ptr()),
        PCWSTR(value.as_ptr()),
        target,
    );

    if direct.is_ok() {
        super::debug_log::log(&format!("tweak set: {id} 直接写入成功"));
        return Ok(WriteOutcome::Direct);
    }

    let code = direct
        .as_ref()
        .err()
        .map(|e| e.code().0)
        .unwrap_or_default();
    super::debug_log::log(&format!(
        "tweak set: {id} 直接写入失败（{code:#010X}），管理员={elevated_now}"
    ));

    // 已经是管理员还写不进 —— 这不是权限问题，是系统独占。
    // Win11 25H2 起，UAC 开启时任务栏相关设置被系统组件持有，
    // 第三方（含 NSudo 提权）都无法写入，只能走设置界面。
    if elevated_now {
        super::debug_log::log(&format!("tweak set: {id} 判定为系统独占保护"));
        return Ok(WriteOutcome::SystemProtected);
    }

    // 非管理员：尝试提权写入。
    match elevated_write(def, target) {
        Ok(()) => Ok(WriteOutcome::Elevated),
        Err(e) => {
            super::debug_log::log(&format!("tweak set: {id} 提权写入失败：{e}"));
            // 提权后仍报拒绝访问，同样说明是系统独占。
            if e.contains("拒绝访问") {
                Ok(WriteOutcome::SystemProtected)
            } else {
                Err(e)
            }
        }
    }
}

/// 通过临时 .reg 文件 + 提权导入写入单个值。
fn elevated_write(def: &TweakDef, target: u32) -> Result<(), String> {
    let body = build_elevated_reg(def, target);

    super::update_pause::apply_reg(&body)
        .map_err(|e| format!("写入被系统拒绝，提权也未成功（{}）：{e}", def.title))
}

/// 生成单值写入的 .reg 内容。
///
/// `HKEY_CURRENT_USER` 在 UAC 提权后仍指向同一用户
/// （提权只提升完整性级别，不切换账户），所以这里用 HKCU 是安全的。
fn build_elevated_reg(def: &TweakDef, target: u32) -> String {
    format!(
        "Windows Registry Editor Version 5.00\r\n\r\n[HKEY_CURRENT_USER\\{}]\r\n\"{}\"=dword:{:08x}\r\n",
        def.subkey, def.value, target
    )
}

/// 读当前值，读不到就用默认值。
fn read_value(def: &TweakDef) -> u32 {
    let subkey = HSTRING::from(def.subkey);
    let value = HSTRING::from(def.value);
    read_reg_dword(
        HKEY_CURRENT_USER,
        PCWSTR(subkey.as_ptr()),
        PCWSTR(value.as_ptr()),
    )
    .unwrap_or(def.default_value)
}

/// 重启资源管理器，让任务栏与桌面改动生效。
pub fn restart_explorer() -> Result<(), String> {
    // 先结束后台资源管理器，再拉起新进程。
    let _ = std::process::Command::new("taskkill.exe")
        .args(["/f", "/im", "explorer.exe"])
        .status();

    std::process::Command::new("explorer.exe")
        .spawn()
        .map_err(|e| format!("重启资源管理器失败：{e}"))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn ids_are_unique() {
        let mut seen = HashSet::new();
        for def in TWEAKS {
            assert!(seen.insert(def.id), "重复的开关 id：{}", def.id);
        }
    }

    #[test]
    fn every_tweak_has_human_readable_text() {
        for def in TWEAKS {
            assert!(!def.title.is_empty(), "{} 缺标题", def.id);
            assert!(!def.detail.is_empty(), "{} 缺说明", def.id);
            assert!(!def.group.is_empty(), "{} 缺分组", def.id);
        }
    }

    #[test]
    fn list_reads_without_crashing() {
        let state = list();
        assert_eq!(state.items.len(), TWEAKS.len(), "读取项数应与定义一致");
    }

    #[test]
    fn unknown_id_is_rejected() {
        assert!(set("no-such-tweak", true).is_err());
    }

    #[test]
    fn elevated_reg_is_well_formed() {
        // 这两个键在本机被系统保护，只能提权写；同时它们最容易被写错格式。
        for id in ["taskbar-search", "taskbar-widgets"] {
            let def = TWEAKS.iter().find(|d| d.id == id).unwrap();
            let reg = build_elevated_reg(def, def.optimized);

            assert!(
                reg.starts_with("Windows Registry Editor Version 5.00\r\n\r\n"),
                "{id} 缺文件头"
            );
            assert!(
                reg.contains(&format!("[HKEY_CURRENT_USER\\{}]", def.subkey)),
                "{id} 键路径不对：{reg}"
            );
            assert!(
                reg.contains(&format!("\"{}\"=dword:{:08x}", def.value, def.optimized)),
                "{id} 值行不对：{reg}"
            );
            // .reg 必须是 CRLF，否则 regedit 会解析失败。
            assert_eq!(
                reg.matches("\r\n").count(),
                4,
                "{id} 换行数不对：{reg}"
            );
        }
    }

    #[test]
    fn protected_keys_are_marked_needing_explorer() {
        // 这两个键改完必须重启资源管理器才可见，标记不能丢。
        for id in ["taskbar-search", "taskbar-widgets", "taskbar-taskview"] {
            let def = TWEAKS.iter().find(|d| d.id == id).unwrap();
            assert!(def.needs_explorer, "{id} 应标记需要重启资源管理器");
        }
    }
}

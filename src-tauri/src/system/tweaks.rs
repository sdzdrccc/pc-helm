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
    /// 系统 build 达到此值时，该项改由系统接管、第三方写不进。
    /// `None` 表示不受版本限制。
    max_build: Option<u32>,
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
        max_build: Some(26_100),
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
        max_build: Some(26_100),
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
        max_build: Some(26_100),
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
        max_build: None,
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
        max_build: None,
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
        max_build: None,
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
        max_build: None,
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
        max_build: None,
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
        max_build: None,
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
        max_build: None,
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
        max_build: None,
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
        max_build: None,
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
        max_build: None,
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
    /// 当前系统版本下该项是否已被系统接管（写不进，只能去设置里改）。
    pub blocked: bool,
}

/// 一个开关的完整快照。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TweakState {
    pub items: Vec<TweakItem>,
}

/// 读取全部开关的当前状态。
pub fn list() -> TweakState {
    let build = current_build();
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
                blocked: def.max_build.is_some_and(|max| build >= max),
            }
        })
        .collect();

    TweakState { items }
}

/// 当前系统 build 号。读不到返回 0（视为旧系统，不拦）。
fn current_build() -> u32 {
    use windows::core::w;
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;

    crate::system::registry::read_reg_sz(
        HKEY_LOCAL_MACHINE,
        w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
        w!("CurrentBuild"),
    )
    .ok()
    .and_then(|text| text.trim().parse().ok())
    .unwrap_or(0)
}

/// 设置某个开关。
///
/// 写入结果的来源。
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum WriteOutcome {
    /// 当前权限下直接写入成功。
    Direct,
    /// 普通权限写不进，交给管理员辅助进程后成功。
    Elevated,
    /// 已是管理员仍被拒 —— 系统独占保护，只能走设置界面。
    SystemProtected,
}

/// 只做一次直接写入，不涉及提权。
///
/// 大多数键（内容投放、视觉效果等）在普通权限下就能写。
pub fn try_direct(id: &str, optimize: bool) -> Result<(), String> {
    let def = TWEAKS
        .iter()
        .find(|d| d.id == id)
        .ok_or_else(|| format!("未知的开关：{id}"))?;

    let target = if optimize {
        def.optimized
    } else {
        def.default_value
    };

    let subkey = HSTRING::from(def.subkey);
    let value = HSTRING::from(def.value);
    write_reg_dword(
        HKEY_CURRENT_USER,
        PCWSTR(subkey.as_ptr()),
        PCWSTR(value.as_ptr()),
        target,
    )
    .map_err(|e| format!("写入注册表失败（{}）：{e}", def.title))
}

/// 在**已具备管理员权限**的辅助进程里执行设置。
///
/// 写不进去就是系统独占保护 —— Win11 25H2 起，UAC 开启时任务栏相关值
/// 被系统组件持有，管理员也改不了。
pub fn apply_elevated(id: &str, optimize: bool) -> Result<WriteOutcome, String> {
    // 未知 id 必须报错，不能混进「系统保护」——那是两种完全不同的失败。
    if !TWEAKS.iter().any(|d| d.id == id) {
        return Err(format!("未知的开关：{id}"));
    }

    match try_direct(id, optimize) {
        Ok(()) => Ok(WriteOutcome::Direct),
        Err(e) => {
            super::debug_log::log(&format!(
                "apply_elevated: {id} 在管理员权限下仍失败：{e}"
            ));
            Ok(WriteOutcome::SystemProtected)
        }
    }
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
        assert!(try_direct("no-such-tweak", true).is_err());
        assert!(apply_elevated("no-such-tweak", true).is_err());
    }

    #[test]
    fn taskbar_tweaks_declare_build_limit() {
        // 任务栏三值在 Win11 24H2（build 26100）起被系统接管。
        for id in ["taskbar-search", "taskbar-taskview", "taskbar-widgets"] {
            let def = TWEAKS.iter().find(|d| d.id == id).unwrap();
            assert_eq!(def.max_build, Some(26_100), "{id} 应声明版本门限");
        }
    }

    #[test]
    fn current_build_is_readable() {
        let build = current_build();
        assert!(build > 10_000, "build 号看起来不对：{build}");
    }

    #[test]
    fn blocked_agrees_with_build_and_limit() {
        let build = current_build();
        for item in &list().items {
            let def = TWEAKS.iter().find(|d| d.id == item.id).unwrap();
            if let Some(max) = def.max_build {
                assert_eq!(
                    item.blocked,
                    build >= max,
                    "{} 的 blocked 与版本门限不一致（build={build}, max={max}）",
                    item.id
                );
            } else {
                assert!(!item.blocked, "{} 没有门限却被标记为 blocked", item.id);
            }
        }
    }

    #[test]
    fn write_outcome_serializes_camel_case() {
        for (outcome, expected) in [
            (WriteOutcome::Direct, "direct"),
            (WriteOutcome::Elevated, "elevated"),
            (WriteOutcome::SystemProtected, "systemProtected"),
        ] {
            let json = serde_json::to_string(&outcome).unwrap();
            assert_eq!(json, format!("\"{expected}\""));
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

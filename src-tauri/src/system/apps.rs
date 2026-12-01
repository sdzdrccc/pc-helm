//! 应用管理：只列出「普通版预装、LTSC 精简版不含」的应用。
//!
//! 思路：维护一份 LTSC 差异清单（静态规则），扫描本机已注册的 Appx 包，
//! 只保留命中清单的项。纯只读，不卸载、不修改。

use std::collections::BTreeSet;

use windows::core::{w, PWSTR};
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
};

use crate::models::PreinstalledApp;

const PACKAGES_KEY: windows::core::PCWSTR = w!(
    "Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\CurrentVersion\\AppModel\\Repository\\Packages"
);

/// LTSC 精简版不包含、普通版预装的应用清单。
/// 静态规则：随 Windows 版本可能变化，命中与否只决定显示，不决定删除。
const LTSC_DIFF: &[(&str, &str, &str, &str)] = &[
    ("Microsoft.WindowsStore", "微软商店", "应用商店", "LTSC 不含商店"),
    ("Microsoft.XboxApp", "Xbox", "游戏", "LTSC 不含 Xbox"),
    ("Microsoft.GamingApp", "Xbox 应用", "游戏", "LTSC 不含 Xbox"),
    ("Microsoft.XboxGameOverlay", "Xbox 游戏覆盖层", "游戏组件", "LTSC 不含 Xbox 组件"),
    ("Microsoft.XboxGamingOverlay", "Xbox Game Bar", "游戏组件", "LTSC 不含 Xbox 组件"),
    ("Microsoft.XboxSpeechToTextOverlay", "Xbox 语音转文字", "游戏组件", "LTSC 不含 Xbox 组件"),
    ("Microsoft.Xbox.TCUI", "Xbox 界面组件", "游戏组件", "LTSC 不含 Xbox 组件"),
    ("Microsoft.XboxIdentityProvider", "Xbox 身份提供程序", "游戏组件", "LTSC 不含 Xbox 组件"),
    ("Microsoft.MixedReality.Portal", "混合现实门户", "扩展现实", "LTSC 不含"),
    ("Microsoft.MSPaint", "画图 3D", "创作", "LTSC 不含 3D 画图"),
    ("Microsoft.Microsoft3DViewer", "3D 查看器", "创作", "LTSC 不含"),
    ("Microsoft.MicrosoftStickyNotes", "便笺", "效率", "LTSC 不含"),
    ("Microsoft.SkypeApp", "Skype", "通讯", "LTSC 不含"),
    ("MicrosoftTeams", "Teams（个人版）", "通讯", "LTSC 不含"),
    ("Microsoft.Windows.DevHome", "开发者主页", "开发", "LTSC 不含"),
    ("Clipchamp.Clipchamp", "Clipchamp 视频编辑器", "创作", "LTSC 不含"),
    ("Microsoft.BingWeather", "天气", "资讯", "LTSC 不含"),
    ("Microsoft.BingNews", "资讯", "资讯", "LTSC 不含"),
    ("Microsoft.BingFinance", "财经", "资讯", "LTSC 不含"),
    ("Microsoft.BingSports", "体育", "资讯", "LTSC 不含"),
    ("Microsoft.WindowsMaps", "地图", "工具", "LTSC 不含"),
    ("Microsoft.ZuneMusic", "媒体播放器", "媒体", "LTSC 不含"),
    ("Microsoft.ZuneVideo", "电影和电视", "媒体", "LTSC 不含"),
    ("Microsoft.MicrosoftSolitaireCollection", "微软纸牌合集", "游戏", "LTSC 不含"),
    ("Microsoft.People", "人脉", "通讯", "LTSC 不含"),
    ("Microsoft.windowscommunicationsapps", "邮件和日历", "效率", "LTSC 不含"),
    ("Microsoft.WindowsFeedbackHub", "反馈中心", "系统", "LTSC 不含"),
    ("Microsoft.GetHelp", "获取帮助", "系统", "LTSC 不含"),
    ("Microsoft.Getstarted", "使用技巧", "系统", "LTSC 不含"),
    ("Microsoft.OneConnect", "移动套餐", "网络", "LTSC 不含"),
    ("Microsoft.MicrosoftOfficeHub", "Office 中心", "办公", "LTSC 不含"),
    ("Microsoft.OutlookForWindows", "新版 Outlook", "办公", "LTSC 不含"),
    ("Microsoft.Todos", "Microsoft 待办", "效率", "LTSC 不含"),
    ("Microsoft.PowerAutomateDesktop", "Power Automate", "效率", "LTSC 不含"),
    ("Microsoft.WindowsAlarms", "时钟", "工具", "LTSC 不含"),
    ("Microsoft.WindowsCamera", "相机", "媒体", "LTSC 不含"),
    ("Microsoft.WindowsSoundRecorder", "录音机", "媒体", "LTSC 不含"),
];

pub fn list_preinstalled_apps() -> Result<Vec<PreinstalledApp>, String> {
    let installed = installed_packages().map_err(|e| e.to_string())?;

    let mut seen = BTreeSet::new();
    let mut result = Vec::new();

    for (package, name, category, note) in LTSC_DIFF {
        if installed.contains(*package) && seen.insert(*package) {
            result.push(PreinstalledApp {
                name: name.to_string(),
                package: package.to_string(),
                category: category.to_string(),
                note: note.to_string(),
            });
        }
    }

    Ok(result)
}

/// 读取本机已注册的 Appx 包名（family name）集合。
fn installed_packages() -> windows::core::Result<BTreeSet<String>> {
    let mut hkey = HKEY::default();
    unsafe {
        RegOpenKeyExW(HKEY_CURRENT_USER, PACKAGES_KEY, Some(0), KEY_READ, &mut hkey).ok()?;
    }

    let mut packages = BTreeSet::new();
    let mut index = 0u32;

    loop {
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let rc = unsafe {
            RegEnumKeyExW(
                hkey,
                index,
                Some(PWSTR(buf.as_mut_ptr())),
                &mut len,
                None,
                None,
                None,
                None,
            )
        };

        if rc.is_err() {
            break;
        }

        let full = String::from_utf16_lossy(&buf[..len as usize]);
        // 跳过语言/缩放资源包，只保留主包。
        if !full.contains("split.language") && !full.contains("split.scale") {
            if let Some(family) = full.split('_').next() {
                packages.insert(family.to_string());
            }
        }

        index += 1;
    }

    unsafe {
        RegCloseKey(hkey).ok()?;
    }
    Ok(packages)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_ltsc_diff_apps() {
        let apps = list_preinstalled_apps().expect("读取预装应用失败");
        println!("命中 {} 个 LTSC 差异应用", apps.len());
        for app in &apps {
            println!("{} | {} | {}", app.name, app.package, app.note);
        }
        for app in &apps {
            assert!(!app.package.is_empty());
        }
    }
}

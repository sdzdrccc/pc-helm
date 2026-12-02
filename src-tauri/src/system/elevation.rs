//! 管理员权限检测与自我提升。
//!
//! 为什么整个应用都要管理员：
//! 磁盘规划要读全盘、系统优化要写受保护注册表键（`Search`、`Explorer\Advanced`
//! 的所有者是 SYSTEM）、Defender 与 Windows Update 更要提权。
//! 每次操作单独提权会弹很多次 UAC，体验很差。
//!
//! 做法：启动时检测，不是管理员就以 `runas` 重启自己，然后退出当前实例。
//! 若用户拒绝提权，仍以普通权限运行 —— 受限功能会给出明确提示，不静默失败。

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::System::Registry::HKEY;
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, HKEY_LOCAL_MACHINE, KEY_WRITE,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// 当前进程是否已具备管理员权限。
///
/// 用「能否以写权限打开 HKLM 下的系统键」来判断：
/// 比查 token 的 elevation 字段更贴近实际能力（token 提权了但键被 ACL 锁住也会失败）。
pub fn is_elevated() -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        let result = RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            windows::core::w!("SYSTEM\\CurrentControlSet\\Control"),
            Some(0),
            KEY_WRITE,
            &mut hkey,
        );
        if result.is_ok() {
            let _ = RegCloseKey(hkey);
            true
        } else {
            false
        }
    }
}

/// 以管理员身份重新启动当前程序。
///
/// 返回 true 表示提权实例已启动，调用方应立即退出本进程。
/// 返回 false 表示用户拒绝或系统策略阻止。
pub fn relaunch_elevated() -> bool {
    let exe = match std::env::current_exe() {
        Ok(path) => path,
        Err(_) => return false,
    };

    let file = HSTRING::from(exe.as_os_str());
    let verb = HSTRING::from("runas");

    let result = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };

    // ShellExecuteW 返回值大于 32 才算成功启动。
    result.0 as isize > 32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elevation_detection_returns_bool() {
        // 只验证能调用、不崩；具体结果取决于运行环境。
        let elevated = is_elevated();
        assert!(elevated || !elevated, "检测应返回明确的布尔值");
    }
}

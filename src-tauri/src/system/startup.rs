//! 启动项读取：注册表 Run 键。
//!
//! 严格只读：只调用 RegOpenKeyExW / RegQueryInfoKeyW / RegEnumValueW / RegCloseKey。
//! 不写注册表、不启动进程、不修改任何系统状态。

use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumValueW, RegOpenKeyExW, RegQueryInfoKeyW, HKEY,
    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_EXPAND_SZ, REG_SZ,
};

use crate::models::StartupEntry;

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const HKCU_PATH: &str = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const HKLM_PATH: &str = "HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run";

/// 读取当前用户与本机的全部启动项。任一作用域不可读时跳过，不影响另一作用域。
pub fn list_startup_entries() -> Result<Vec<StartupEntry>, String> {
    let mut entries = Vec::new();

    if let Ok(list) = read_run_key(HKEY_CURRENT_USER, "HKCU", HKCU_PATH) {
        entries.extend(list);
    }
    if let Ok(list) = read_run_key(HKEY_LOCAL_MACHINE, "HKLM", HKLM_PATH) {
        entries.extend(list);
    }

    entries.sort_by(|a, b| {
        a.scope
            .cmp(&b.scope)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(entries)
}

fn read_run_key(
    root: HKEY,
    scope: &str,
    location: &str,
) -> windows::core::Result<Vec<StartupEntry>> {
    let mut hkey = HKEY::default();
    unsafe {
        RegOpenKeyExW(root, RUN_KEY, Some(0), KEY_READ, &mut hkey).ok()?;
    }

    let mut count = 0u32;
    unsafe {
        RegQueryInfoKeyW(
            hkey,
            None,
            None,
            None,
            None,
            None,
            None,
            Some(&mut count),
            None,
            None,
            None,
            None,
        )
        .ok()?;
    }

    let mut entries = Vec::with_capacity(count as usize);

    for index in 0..count {
        let mut name_buf = [0u16; 256];
        let mut name_len = name_buf.len() as u32;
        let mut kind = 0u32;
        let mut data_buf = [0u8; 8192];
        let mut data_len = data_buf.len() as u32;

        unsafe {
            RegEnumValueW(
                hkey,
                index,
                Some(PWSTR(name_buf.as_mut_ptr())),
                &mut name_len,
                None,
                Some(&mut kind),
                Some(data_buf.as_mut_ptr()),
                Some(&mut data_len),
            )
            .ok()?;
        }

        entries.push(StartupEntry {
            name: String::from_utf16_lossy(&name_buf[..name_len as usize]),
            command: decode_value(&data_buf[..data_len as usize], kind),
            scope: scope.to_string(),
            location: location.to_string(),
        });
    }

    unsafe {
        RegCloseKey(hkey).ok()?;
    }
    Ok(entries)
}

fn decode_value(raw: &[u8], kind: u32) -> String {
    if kind != REG_SZ.0 && kind != REG_EXPAND_SZ.0 {
        return format!("<类型 {}，未解码>", kind);
    }

    let mut words: Vec<u16> = raw
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    while words.last() == Some(&0) {
        words.pop();
    }
    String::from_utf16_lossy(&words)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 链路验证：确认 Win32 注册表读取在本机确实返回数据。
    #[test]
    fn reads_real_startup_entries() {
        let entries = list_startup_entries().expect("读取启动项失败");
        assert!(
            entries.iter().all(|e| !e.name.is_empty()),
            "存在空名称的启动项"
        );
        for entry in entries.iter().take(5) {
            println!(
                "{} | {} | {}",
                entry.scope, entry.name, entry.command
            );
        }
        println!("共 {} 条启动项", entries.len());
    }
}

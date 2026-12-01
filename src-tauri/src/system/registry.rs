//! 注册表只读工具：读取 REG_SZ 字符串值。

use windows::core::PCWSTR;
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, KEY_READ, REG_VALUE_TYPE, REG_SZ,
};

/// 读取指定键下的 REG_SZ 值；键不存在或值不是字符串时返回空串。
pub(crate) fn read_reg_sz(
    root: HKEY,
    subkey: PCWSTR,
    value: PCWSTR,
) -> windows::core::Result<String> {
    let mut hkey = HKEY::default();
    unsafe {
        RegOpenKeyExW(root, subkey, Some(0), KEY_READ, &mut hkey).ok()?;
    }

    let mut buf = [0u16; 512];
    let mut len = (buf.len() * 2) as u32;
    let mut kind = REG_VALUE_TYPE::default();
    unsafe {
        RegQueryValueExW(
            hkey,
            value,
            None,
            Some(&mut kind),
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut len),
        )
        .ok()?;
        RegCloseKey(hkey).ok()?;
    }

    if kind != REG_SZ {
        return Ok(String::new());
    }

    let mut words = buf[..(len as usize / 2)].to_vec();
    while words.last() == Some(&0) {
        words.pop();
    }
    Ok(String::from_utf16_lossy(&words))
}

/// 读取 DWORD 值。
pub(crate) fn read_reg_dword(
    root: HKEY,
    subkey: PCWSTR,
    value: PCWSTR,
) -> windows::core::Result<u32> {
    let mut hkey = HKEY::default();
    unsafe {
        RegOpenKeyExW(root, subkey, Some(0), KEY_READ, &mut hkey).ok()?;
    }

    let mut data = 0u32;
    let mut len = std::mem::size_of::<u32>() as u32;
    let mut kind = REG_VALUE_TYPE::default();
    unsafe {
        RegQueryValueExW(
            hkey,
            value,
            None,
            Some(&mut kind),
            Some(&mut data as *mut u32 as *mut u8),
            Some(&mut len),
        )
        .ok()?;
        RegCloseKey(hkey).ok()?;
    }
    Ok(data)
}

/// 读取 QWORD 值（如显卡显存）。
pub(crate) fn read_reg_qword(
    root: HKEY,
    subkey: PCWSTR,
    value: PCWSTR,
) -> windows::core::Result<u64> {
    let mut hkey = HKEY::default();
    unsafe {
        RegOpenKeyExW(root, subkey, Some(0), KEY_READ, &mut hkey).ok()?;
    }

    let mut data = 0u64;
    let mut len = std::mem::size_of::<u64>() as u32;
    let mut kind = REG_VALUE_TYPE::default();
    unsafe {
        RegQueryValueExW(
            hkey,
            value,
            None,
            Some(&mut kind),
            Some(&mut data as *mut u64 as *mut u8),
            Some(&mut len),
        )
        .ok()?;
        RegCloseKey(hkey).ok()?;
    }
    Ok(data)
}

//! 本机设备信息读取：计算机名 + Windows 中文版本名。纯只读。

use windows::core::w;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;

use crate::models::DeviceInfo;
use crate::system::registry::read_reg_sz;

const CURRENT_VERSION: windows::core::PCWSTR =
    w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");

pub fn get_device_info() -> Result<DeviceInfo, String> {
    let name = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "未知设备".to_string());

    let product =
        read_reg_sz(HKEY_LOCAL_MACHINE, CURRENT_VERSION, w!("ProductName")).unwrap_or_default();
    let build: u32 = read_reg_sz(HKEY_LOCAL_MACHINE, CURRENT_VERSION, w!("CurrentBuild"))
        .unwrap_or_default()
        .parse()
        .unwrap_or(0);

    Ok(DeviceInfo {
        name,
        os_version: format_windows_version(&product, build),
    })
}

/// Windows 11 的注册表 ProductName 仍写着 "Windows 10"（微软历史遗留），
/// 因此用 build number 判定主版本，用 ProductName 判定版本类型。
fn format_windows_version(product: &str, build: u32) -> String {
    let major = if build >= 22000 {
        "Windows 11"
    } else {
        "Windows 10"
    };

    let edition = if product.contains("Workstations") {
        "专业工作站版"
    } else if product.contains("Enterprise") {
        "企业版"
    } else if product.contains("Education") {
        "教育版"
    } else if product.contains("Home") {
        "家庭版"
    } else if product.contains("Pro") {
        "专业版"
    } else {
        ""
    };

    if edition.is_empty() {
        major.to_string()
    } else {
        format!("{} {}", major, edition)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_real_device_info() {
        let info = get_device_info().expect("读取设备信息失败");
        assert!(!info.name.is_empty(), "设备名为空");
        assert!(info.os_version.starts_with("Windows"), "版本格式异常");
        println!("设备：{} | {}", info.name, info.os_version);
    }

    #[test]
    fn maps_workstations_to_windows_11() {
        assert_eq!(
            format_windows_version("Windows 10 Pro for Workstations", 26300),
            "Windows 11 专业工作站版"
        );
        assert_eq!(
            format_windows_version("Windows 10 Pro", 19045),
            "Windows 10 专业版"
        );
    }
}

//! 硬件检测：CPU / 内存 / 主板 / 显卡 / 架构。纯只读。

use windows::core::w;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::System::SystemInformation::{GetSystemInfo, SYSTEM_INFO};

use crate::models::HardwareInfo;
use crate::system::registry::read_reg_sz;

const CPU_KEY: windows::core::PCWSTR = w!("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0");
const BIOS_KEY: windows::core::PCWSTR = w!("HARDWARE\\DESCRIPTION\\System\\BIOS");
const GPU_KEY: windows::core::PCWSTR = w!(
    "SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}\\0000"
);

pub fn get_hardware_info() -> Result<HardwareInfo, String> {
    let cpu = read_reg_sz(HKEY_LOCAL_MACHINE, CPU_KEY, w!("ProcessorNameString"))
        .unwrap_or_default()
        .trim()
        .to_string();

    let mut si = SYSTEM_INFO::default();
    unsafe { GetSystemInfo(&mut si) };
    let cpu_cores = si.dwNumberOfProcessors;

    let memory_gb = total_memory_gb();

    let manufacturer =
        read_reg_sz(HKEY_LOCAL_MACHINE, BIOS_KEY, w!("BaseBoardManufacturer")).unwrap_or_default();
    let model =
        read_reg_sz(HKEY_LOCAL_MACHINE, BIOS_KEY, w!("BaseBoardProduct")).unwrap_or_default();
    let motherboard = format!("{} {}", manufacturer, model).trim().to_string();

    let gpu = read_reg_sz(HKEY_LOCAL_MACHINE, GPU_KEY, w!("DriverDesc"))
        .unwrap_or_default()
        .trim()
        .to_string();

    let architecture = match std::env::consts::ARCH {
        "x86_64" => "x64".to_string(),
        "x86" => "x86".to_string(),
        "aarch64" => "ARM64".to_string(),
        other => other.to_string(),
    };

    Ok(HardwareInfo {
        cpu,
        cpu_cores,
        memory_gb,
        motherboard,
        gpu,
        architecture,
    })
}

/// 从 GlobalMemoryStatusEx 读取物理内存总量，向上取整到 GB。
fn total_memory_gb() -> u32 {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    let mut status = MEMORYSTATUSEX::default();
    status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    unsafe {
        if GlobalMemoryStatusEx(&mut status).is_err() {
            return 0;
        }
    }
    let bytes_per_gb = 1024u64 * 1024 * 1024;
    ((status.ullTotalPhys + bytes_per_gb - 1) / bytes_per_gb) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_real_hardware_info() {
        let info = get_hardware_info().expect("读取硬件信息失败");
        assert!(!info.cpu.is_empty(), "CPU 名为空");
        assert!(info.cpu_cores > 0, "核心数为 0");
        assert!(info.memory_gb > 0, "内存为 0");
        println!(
            "CPU: {} | 核心: {} | 内存: {}GB | 主板: {} | 显卡: {} | 架构: {}",
            info.cpu, info.cpu_cores, info.memory_gb, info.motherboard, info.gpu, info.architecture
        );
    }
}

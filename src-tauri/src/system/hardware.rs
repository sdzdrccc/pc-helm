//! 硬件检测：按分类返回可直接展示的键值。纯只读。

use windows::core::w;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::System::SystemInformation::{
    GetSystemInfo, GlobalMemoryStatusEx, MEMORYSTATUSEX, SYSTEM_INFO,
};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

use crate::models::hardware::{HardwareItem, HardwareSection};
use crate::system::registry::{read_reg_dword, read_reg_qword, read_reg_sz};

const CPU_KEY: windows::core::PCWSTR = w!("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0");
const BIOS_KEY: windows::core::PCWSTR = w!("HARDWARE\\DESCRIPTION\\System\\BIOS");
const GPU_KEY: windows::core::PCWSTR = w!(
    "SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}\\0000"
);

fn item(label: &str, value: impl Into<String>) -> HardwareItem {
    HardwareItem {
        label: label.to_string(),
        value: value.into(),
    }
}

fn reg(key: windows::core::PCWSTR, name: windows::core::PCWSTR) -> String {
    read_reg_sz(HKEY_LOCAL_MACHINE, key, name)
        .unwrap_or_default()
        .trim()
        .to_string()
}

pub fn get_hardware_info() -> Result<Vec<HardwareSection>, String> {
    Ok(vec![
        overview_section(),
        cpu_section(),
        memory_section(),
        motherboard_section(),
        gpu_section(),
        display_section(),
        storage_section(),
    ])
}

fn overview_section() -> HardwareSection {
    let name = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "未知".to_string());
    let manufacturer = reg(BIOS_KEY, w!("SystemManufacturer"));
    let model = reg(BIOS_KEY, w!("SystemProductName"));
    let architecture = match std::env::consts::ARCH {
        "x86_64" => "x64".to_string(),
        "aarch64" => "ARM64".to_string(),
        other => other.to_string(),
    };

    HardwareSection {
        title: "电脑概览".to_string(),
        summary: format!("{} · {}", manufacturer, model).trim_matches(' ').to_string(),
        items: vec![
            item("设备名称", name),
            item("制造商", manufacturer),
            item("型号", model),
            item("系统架构", architecture),
            item("开机时长", uptime_text()),
        ],
    }
}

fn cpu_section() -> HardwareSection {
    let cpu = reg(CPU_KEY, w!("ProcessorNameString"));
    let identifier = reg(CPU_KEY, w!("Identifier"));
    let mhz = read_reg_dword(HKEY_LOCAL_MACHINE, CPU_KEY, w!("~MHz")).unwrap_or(0);

    let mut si = SYSTEM_INFO::default();
    unsafe { GetSystemInfo(&mut si) };

    HardwareSection {
        title: "处理器".to_string(),
        summary: cpu.clone(),
        items: vec![
            item("型号", cpu),
            item("逻辑处理器", format!("{} 个", si.dwNumberOfProcessors)),
            item("标识符", identifier),
            item(
                "基础频率",
                if mhz > 0 {
                    format!("{} MHz", mhz)
                } else {
                    "—".to_string()
                },
            ),
        ],
    }
}

fn memory_section() -> HardwareSection {
    let mut status = MEMORYSTATUSEX::default();
    status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) }.is_ok();

    let (total_gb, used_percent) = if ok {
        let total = status.ullTotalPhys as f64 / 1024.0 / 1024.0 / 1024.0;
        (total.round() as u64, status.dwMemoryLoad)
    } else {
        (0, 0)
    };

    let used_gb = (total_gb as f64 * used_percent as f64 / 100.0).round() as u64;

    HardwareSection {
        title: "内存".to_string(),
        summary: format!("{} GB", total_gb),
        items: vec![
            item("总容量", format!("{} GB", total_gb)),
            item("已用", format!("{} GB（{}%）", used_gb, used_percent)),
            item("可用", format!("{} GB", total_gb.saturating_sub(used_gb))),
        ],
    }
}

fn motherboard_section() -> HardwareSection {
    let manufacturer = reg(BIOS_KEY, w!("BaseBoardManufacturer"));
    let product = reg(BIOS_KEY, w!("BaseBoardProduct"));
    let version = reg(BIOS_KEY, w!("BaseBoardVersion"));
    let bios_version = reg(BIOS_KEY, w!("BIOSVersion"));
    let bios_date = reg(BIOS_KEY, w!("BIOSReleaseDate"));

    HardwareSection {
        title: "主板".to_string(),
        summary: format!("{} {}", manufacturer, product).trim().to_string(),
        items: vec![
            item("厂商", manufacturer),
            item("型号", product),
            item("版本", version),
            item("BIOS 版本", bios_version),
            item("BIOS 日期", bios_date),
        ],
    }
}

fn gpu_section() -> HardwareSection {
    let name = reg(GPU_KEY, w!("DriverDesc"));
    let driver_version = reg(GPU_KEY, w!("DriverVersion"));
    let driver_date = reg(GPU_KEY, w!("DriverDate"));

    let vram_bytes = read_reg_qword(
        HKEY_LOCAL_MACHINE,
        GPU_KEY,
        w!("HardwareInformation.qwMemorySize"),
    )
    .or_else(|_| {
        read_reg_dword(HKEY_LOCAL_MACHINE, GPU_KEY, w!("HardwareInformation.MemorySize"))
            .map(|v| v as u64)
    })
    .unwrap_or(0);
    let vram_mb = vram_bytes / 1024 / 1024;

    HardwareSection {
        title: "显卡".to_string(),
        summary: name.clone(),
        items: vec![
            item("名称", name),
            item(
                "显存",
                if vram_mb > 0 {
                    format!("{} MB", vram_mb)
                } else {
                    "—".to_string()
                },
            ),
            item("驱动版本", driver_version),
            item("驱动日期", driver_date),
        ],
    }
}

fn display_section() -> HardwareSection {
    let width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let height = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    let resolution = format!("{} × {}", width, height);

    HardwareSection {
        title: "显示器".to_string(),
        summary: resolution.clone(),
        items: vec![
            item("主屏分辨率", resolution),
            item("像素密度", "—"),
        ],
    }
}

fn storage_section() -> HardwareSection {
    let disks = crate::system::disk::list_disks().unwrap_or_default();
    let total: f64 = disks.iter().map(|disk| disk.total_gb).sum();
    let free: f64 = disks.iter().map(|disk| disk.free_gb).sum();

    let mut items = vec![
        item("卷数量", format!("{} 个", disks.len())),
        item("总容量", format!("{:.1} GB", total)),
        item("可用容量", format!("{:.1} GB", free)),
    ];
    for disk in &disks {
        items.push(item(
            &format!("{} {}", disk.letter, disk.label),
            format!(
                "{:.1} / {:.0} GB · {}",
                disk.free_gb, disk.total_gb, disk.file_system
            ),
        ));
    }

    HardwareSection {
        title: "存储".to_string(),
        summary: format!("{} 个卷 · {:.0} GB", disks.len(), total),
        items,
    }
}

/// 显示开机时长，格式「x 天 y 小时」或「y 小时 z 分」。
fn uptime_text() -> String {
    use windows::Win32::System::SystemInformation::GetTickCount64;

    let ms = unsafe { GetTickCount64() };
    let total_minutes = ms / 1000 / 60;
    let days = total_minutes / 60 / 24;
    let hours = (total_minutes / 60) % 24;
    let minutes = total_minutes % 60;

    if days > 0 {
        format!("{} 天 {} 小时", days, hours)
    } else if hours > 0 {
        format!("{} 小时 {} 分", hours, minutes)
    } else {
        format!("{} 分", minutes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_all_hardware_sections() {
        let sections = get_hardware_info().expect("读取硬件信息失败");
        assert!(sections.len() >= 6, "分类数量不足");
        for section in &sections {
            assert!(!section.title.is_empty(), "分类名为空");
            assert!(!section.items.is_empty(), "{} 无详情项", section.title);
            println!("== {} | {}", section.title, section.summary);
            for entry in &section.items {
                println!("   {}: {}", entry.label, entry.value);
            }
        }

        let cpu = sections.iter().find(|s| s.title == "处理器").unwrap();
        assert!(!cpu.summary.is_empty(), "CPU 名为空");
    }
}

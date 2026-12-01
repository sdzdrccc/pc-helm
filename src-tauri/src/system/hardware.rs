//! 硬件信息：注册表 + WMI 混合采集，按分类返回可展示的键值。纯只读。

use std::collections::HashMap;

use windows::core::w;
use windows::Win32::Graphics::Gdi::{EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS};
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::System::SystemInformation::{
    GetSystemInfo, GlobalMemoryStatusEx, MEMORYSTATUSEX, SYSTEM_INFO,
};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

use crate::models::hardware::{HardwareItem, HardwareSection};
use crate::system::registry::{read_reg_dword, read_reg_qword, read_reg_sz};
use crate::system::wmi;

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

fn pick(row: &HashMap<String, String>, key: &str) -> String {
    row.get(key).cloned().unwrap_or_default()
}

pub fn get_hardware_info() -> Result<Vec<HardwareSection>, String> {
    let cpu_temp = cpu_temperature();
    let memory = memory_modules();
    let disks = physical_disks();
    let nets = network_adapters();
    let sounds = sound_devices();
    let board_serial = base_board_serial();
    let (install_date, boot_time) = os_dates();

    Ok(vec![
        overview_section(&cpu_temp, &memory, &disks, &sounds, &nets),
        gpu_section(),
        memory_section(&memory),
        cpu_section(&cpu_temp),
        motherboard_section(&board_serial, &install_date, &boot_time),
        disk_section(&disks),
        display_section(),
        other_section(&nets, &sounds),
    ])
}

fn overview_section(
    cpu_temp: &Option<u32>,
    memory: &[HashMap<String, String>],
    disks: &[HashMap<String, String>],
    sounds: &[HashMap<String, String>],
    nets: &[HashMap<String, String>],
) -> HardwareSection {
    let manufacturer = reg(BIOS_KEY, w!("SystemManufacturer"));
    let model = reg(BIOS_KEY, w!("SystemProductName"));
    let cpu = reg(CPU_KEY, w!("ProcessorNameString"));
    let board = format!(
        "{} {}",
        reg(BIOS_KEY, w!("BaseBoardManufacturer")),
        reg(BIOS_KEY, w!("BaseBoardProduct"))
    );
    let board = board.trim().to_string();

    let total_gb = total_memory_gb();
    let mem_label = if memory.is_empty() {
        format!("{} GB", total_gb)
    } else {
        let parts: Vec<String> = memory
            .iter()
            .map(|row| pick(row, "PartNumber"))
            .filter(|s| !s.is_empty())
            .collect();
        if parts.is_empty() {
            format!("{} GB", total_gb)
        } else {
            format!("{} GB ({})", total_gb, parts.join(" / "))
        }
    };

    let main_disk = disks
        .first()
        .map(|row| {
            format!(
                "{} GB ({})",
                bytes_to_gb(&pick(row, "Size")),
                pick(row, "Model")
            )
        })
        .unwrap_or_else(|| "—".to_string());

    let gpu = reg(GPU_KEY, w!("DriverDesc"));
    let (width, height) = screen_size();
    let sound = sounds
        .first()
        .map(|row| pick(row, "Name"))
        .unwrap_or_else(|| "—".to_string());
    let net = nets
        .first()
        .map(|row| pick(row, "Name"))
        .unwrap_or_else(|| "—".to_string());

    HardwareSection {
        title: "电脑概览".to_string(),
        summary: format!("{} {}", manufacturer, model).trim().to_string(),
        items: vec![
            item("电脑型号", format!("{} {}", manufacturer, model)),
            item("设备名称", std::env::var("COMPUTERNAME").unwrap_or_default()),
            item("CPU", cpu),
            item(
                "CPU 温度",
                cpu_temp
                    .map(|t| format!("{} °C", t))
                    .unwrap_or_else(|| "—".to_string()),
            ),
            item("主板", board),
            item("内存", mem_label),
            item("主硬盘", main_disk),
            item("显卡", gpu),
            item("显示器", format!("{} × {}", width, height)),
            item("声卡", sound),
            item("网卡", net),
        ],
    }
}

fn gpu_section() -> HardwareSection {
    let name = reg(GPU_KEY, w!("DriverDesc"));
    let vendor = vendor_of(&name);
    let driver_version = reg(GPU_KEY, w!("DriverVersion"));
    let driver_date = reg(GPU_KEY, w!("DriverDate"));

    let vram_bytes = read_reg_qword(
        HKEY_LOCAL_MACHINE,
        GPU_KEY,
        w!("HardwareInformation.qwMemorySize"),
    )
    .or_else(|_| {
        read_reg_dword(
            HKEY_LOCAL_MACHINE,
            GPU_KEY,
            w!("HardwareInformation.MemorySize"),
        )
        .map(|v| v as u64)
    })
    .unwrap_or(0);

    HardwareSection {
        title: "显卡".to_string(),
        summary: name.clone(),
        items: vec![
            item("显卡名称", name.clone()),
            item("厂商", vendor.clone()),
            item("芯片制造商", vendor),
            item(
                "大小",
                if vram_bytes > 0 {
                    format!("{} MB", vram_bytes / 1024 / 1024)
                } else {
                    "—".to_string()
                },
            ),
            item("内核名称", name),
            item("驱动版本", driver_version),
            item("驱动日期", driver_date),
        ],
    }
}

fn memory_section(modules: &[HashMap<String, String>]) -> HardwareSection {
    let total_gb = total_memory_gb();
    let mut items = vec![item("总容量", format!("{} GB", total_gb))];

    if modules.is_empty() {
        items.push(item("说明", "未读取到内存条信息"));
    } else {
        for (index, row) in modules.iter().enumerate() {
            let capacity = pick(row, "Capacity");
            let size = if capacity.is_empty() {
                "—".to_string()
            } else {
                format!("{} GB", bytes_to_gb(&capacity))
            };
            items.push(item(&format!("内存{} 名称", index + 1), pick(row, "PartNumber")));
            items.push(item("厂商", pick(row, "Manufacturer")));
            items.push(item("大小", size));
            items.push(item("频率", format!("{} MHz", pick(row, "Speed"))));
            items.push(item("插槽", pick(row, "DeviceLocator")));
            items.push(item("数据宽度", pick(row, "DataWidth")));
        }
    }

    HardwareSection {
        title: "内存".to_string(),
        summary: format!("{} GB · {} 条", total_gb, modules.len()),
        items,
    }
}

fn cpu_section(cpu_temp: &Option<u32>) -> HardwareSection {
    let cpu = reg(CPU_KEY, w!("ProcessorNameString"));
    let identifier = reg(CPU_KEY, w!("Identifier"));
    let mhz = read_reg_dword(HKEY_LOCAL_MACHINE, CPU_KEY, w!("~MHz")).unwrap_or(0);

    let mut si = SYSTEM_INFO::default();
    unsafe { GetSystemInfo(&mut si) };

    let rows = wmi::query(
        "SELECT NumberOfCores, L2CacheSize, L3CacheSize, ProcessorId FROM Win32_Processor",
        &["NumberOfCores", "L2CacheSize", "L3CacheSize", "ProcessorId"],
    )
    .unwrap_or_default();
    let row = rows.first();

    HardwareSection {
        title: "处理器".to_string(),
        summary: cpu.clone(),
        items: vec![
            item("CPU 名称", cpu),
            item(
                "CPU 温度",
                cpu_temp
                    .map(|t| format!("{} °C", t))
                    .unwrap_or_else(|| "—".to_string()),
            ),
            item(
                "核心数",
                row.map(|r| pick(r, "NumberOfCores"))
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "—".to_string()),
            ),
            item(
                "默认频率",
                if mhz > 0 {
                    format!("{} MHz", mhz)
                } else {
                    "—".to_string()
                },
            ),
            item(
                "二级缓存",
                row.map(|r| format!("{} KB", pick(r, "L2CacheSize")))
                    .unwrap_or_else(|| "—".to_string()),
            ),
            item(
                "三级缓存",
                row.map(|r| format!("{} KB", pick(r, "L3CacheSize")))
                    .unwrap_or_else(|| "—".to_string()),
            ),
            item(
                "CPU 序列号",
                row.map(|r| pick(r, "ProcessorId"))
                    .unwrap_or_else(|| "—".to_string()),
            ),
            item("逻辑处理器", format!("{} 个", si.dwNumberOfProcessors)),
            item("标识符", identifier),
        ],
    }
}

fn motherboard_section(serial: &str, install: &str, boot: &str) -> HardwareSection {
    let manufacturer = reg(BIOS_KEY, w!("BaseBoardManufacturer"));
    let product = reg(BIOS_KEY, w!("BaseBoardProduct"));
    let version = reg(BIOS_KEY, w!("BaseBoardVersion"));
    let bios_vendor = reg(BIOS_KEY, w!("BIOSVendor"));
    let bios_version = reg(BIOS_KEY, w!("BIOSVersion"));
    let bios_date = reg(BIOS_KEY, w!("BIOSReleaseDate"));
    let system_model = reg(BIOS_KEY, w!("SystemProductName"));
    let system_vendor = reg(BIOS_KEY, w!("SystemManufacturer"));

    HardwareSection {
        title: "主板".to_string(),
        summary: format!("{} {}", manufacturer, product).trim().to_string(),
        items: vec![
            item("主板名称", format!("{} {}", manufacturer, product)),
            item("主板厂商", manufacturer),
            item("主板序列号", serial),
            item("BIOS 厂商", bios_vendor),
            item("BIOS 版本", bios_version),
            item("BIOS 发布日期", bios_date),
            item("电脑型号", system_model),
            item("电脑厂商", system_vendor),
            item("系统安装日期", install),
            item("最近启动时间", boot),
            item("主板版本", version),
        ],
    }
}

fn disk_section(disks: &[HashMap<String, String>]) -> HardwareSection {
    let mut items = Vec::new();

    if disks.is_empty() {
        items.push(item("说明", "未读取到物理硬盘"));
    } else {
        for (index, row) in disks.iter().enumerate() {
            items.push(item(&format!("硬盘{} 名称", index + 1), pick(row, "Model")));
            items.push(item("厂商", pick(row, "Manufacturer")));
            items.push(item("大小", format!("{} GB", bytes_to_gb(&pick(row, "Size")))));
            items.push(item(
                "主硬盘",
                if index == 0 { "是" } else { "否" },
            ));
            items.push(item("序列号", pick(row, "SerialNumber")));
        }
    }

    HardwareSection {
        title: "硬盘".to_string(),
        summary: format!("{} 块物理硬盘", disks.len()),
        items,
    }
}

fn display_section() -> HardwareSection {
    let (width, height) = screen_size();
    let refresh = screen_refresh_rate();

    HardwareSection {
        title: "显示器".to_string(),
        summary: format!("{} × {}", width, height),
        items: vec![
            item("当前分辨率", format!("{} × {}", width, height)),
            item(
                "刷新频率",
                if refresh > 0 {
                    format!("{} Hz", refresh)
                } else {
                    "—".to_string()
                },
            ),
            item("颜色位数", "32 位真彩色"),
        ],
    }
}

fn other_section(
    nets: &[HashMap<String, String>],
    sounds: &[HashMap<String, String>],
) -> HardwareSection {
    let mut items = Vec::new();

    for (index, row) in nets.iter().enumerate() {
        items.push(item(&format!("网卡{} 名称", index + 1), pick(row, "Name")));
        items.push(item("厂商", pick(row, "Manufacturer")));
        items.push(item("Mac 地址", pick(row, "MACAddress")));
    }

    for (index, row) in sounds.iter().enumerate() {
        items.push(item(&format!("声卡{} 名称", index + 1), pick(row, "Name")));
        items.push(item("厂商", pick(row, "Manufacturer")));
    }

    if items.is_empty() {
        items.push(item("说明", "未读取到网卡或声卡"));
    }

    HardwareSection {
        title: "其他".to_string(),
        summary: format!("{} 网卡 · {} 声卡", nets.len(), sounds.len()),
        items,
    }
}

// ---------- 数据采集 ----------

fn cpu_temperature() -> Option<u32> {
    // 需要管理员权限，普通权限下可能查不到。
    let rows = wmi::query_ns(
        "ROOT\\WMI",
        "SELECT CurrentTemperature FROM MSAcpi_ThermalZoneTemperature",
        &["CurrentTemperature"],
    )
    .ok()?;

    let raw: f64 = rows.first()?.get("CurrentTemperature")?.parse().ok()?;
    // WMI 返回开尔文 × 10。
    let celsius = raw / 10.0 - 273.15;
    if !(0.0..=150.0).contains(&celsius) {
        return None;
    }
    Some(celsius.round() as u32)
}

fn memory_modules() -> Vec<HashMap<String, String>> {
    wmi::query(
        "SELECT Capacity, Speed, Manufacturer, PartNumber, DeviceLocator, DataWidth FROM Win32_PhysicalMemory",
        &[
            "Capacity",
            "Speed",
            "Manufacturer",
            "PartNumber",
            "DeviceLocator",
            "DataWidth",
        ],
    )
    .unwrap_or_default()
}

fn physical_disks() -> Vec<HashMap<String, String>> {
    wmi::query(
        "SELECT Model, Size, SerialNumber, Manufacturer FROM Win32_DiskDrive",
        &["Model", "Size", "SerialNumber", "Manufacturer"],
    )
    .unwrap_or_default()
}

fn network_adapters() -> Vec<HashMap<String, String>> {
    wmi::query(
        "SELECT Name, MACAddress, Manufacturer FROM Win32_NetworkAdapter WHERE PhysicalAdapter = True AND MACAddress IS NOT NULL",
        &["Name", "MACAddress", "Manufacturer"],
    )
    .unwrap_or_default()
}

fn sound_devices() -> Vec<HashMap<String, String>> {
    wmi::query(
        "SELECT Name, Manufacturer FROM Win32_SoundDevice",
        &["Name", "Manufacturer"],
    )
    .unwrap_or_default()
}

fn base_board_serial() -> String {
    wmi::query("SELECT SerialNumber FROM Win32_BaseBoard", &["SerialNumber"])
        .ok()
        .and_then(|rows| rows.first().map(|row| pick(row, "SerialNumber")))
        .unwrap_or_else(|| "—".to_string())
}

fn os_dates() -> (String, String) {
    let rows = wmi::query(
        "SELECT InstallDate, LastBootUpTime FROM Win32_OperatingSystem",
        &["InstallDate", "LastBootUpTime"],
    )
    .unwrap_or_default();

    match rows.first() {
        Some(row) => (
            format_wmi_date(&pick(row, "InstallDate")),
            format_wmi_date(&pick(row, "LastBootUpTime")),
        ),
        None => ("—".to_string(), "—".to_string()),
    }
}

/// WMI 时间格式 20251127000000.000000+480 → 2025/11/27。
fn format_wmi_date(raw: &str) -> String {
    if raw.len() < 8 {
        return "—".to_string();
    }
    let year = &raw[0..4];
    let month: u32 = raw[4..6].parse().unwrap_or(0);
    let day: u32 = raw[6..8].parse().unwrap_or(0);
    if month == 0 || day == 0 {
        return "—".to_string();
    }
    format!("{}/{}/{}", year, month, day)
}

fn total_memory_gb() -> u64 {
    let mut status = MEMORYSTATUSEX::default();
    status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) }.is_ok();
    if !ok {
        return 0;
    }
    let bytes = status.ullTotalPhys as f64;
    (bytes / 1024.0 / 1024.0 / 1024.0).round() as u64
}

fn bytes_to_gb(raw: &str) -> u64 {
    raw.parse::<u64>()
        .map(|bytes| (bytes as f64 / 1024.0 / 1024.0 / 1024.0).round() as u64)
        .unwrap_or(0)
}

fn screen_size() -> (i32, i32) {
    unsafe {
        (
            GetSystemMetrics(SM_CXSCREEN),
            GetSystemMetrics(SM_CYSCREEN),
        )
    }
}

fn screen_refresh_rate() -> u32 {
    let mut mode = DEVMODEW::default();
    mode.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
    let ok = unsafe { EnumDisplaySettingsW(None, ENUM_CURRENT_SETTINGS, &mut mode) };
    if ok.as_bool() {
        mode.dmDisplayFrequency
    } else {
        0
    }
}

fn vendor_of(name: &str) -> String {
    let lower = name.to_lowercase();
    if lower.contains("nvidia") {
        "英伟达".to_string()
    } else if lower.contains("amd") || lower.contains("radeon") {
        "AMD".to_string()
    } else if lower.contains("intel") {
        "英特尔".to_string()
    } else {
        "—".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn reads_all_hardware_sections() {
        let start = Instant::now();
        let sections = get_hardware_info().expect("读取硬件信息失败");
        println!("采集耗时：{:?}", start.elapsed());

        assert!(sections.len() >= 7, "分类数量不足");
        for section in &sections {
            assert!(!section.title.is_empty(), "分类名为空");
            assert!(!section.items.is_empty(), "{} 无详情项", section.title);
            println!("== {} | {}", section.title, section.summary);
            for entry in &section.items {
                println!("   {}: {}", entry.label, entry.value);
            }
        }
    }
}

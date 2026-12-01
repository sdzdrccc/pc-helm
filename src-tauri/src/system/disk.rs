//! 磁盘概览：枚举盘符、读取容量与卷信息。纯只读。

use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
};
use windows::Win32::System::WindowsProgramming::{
    DRIVE_CDROM, DRIVE_FIXED, DRIVE_RAMDISK, DRIVE_REMOTE, DRIVE_REMOVABLE,
};

use crate::models::DiskInfo;

const GB: f64 = 1024.0 * 1024.0 * 1024.0;

pub fn list_disks() -> Result<Vec<DiskInfo>, String> {
    let mask = unsafe { GetLogicalDrives() };
    if mask == 0 {
        return Err("无法枚举磁盘".to_string());
    }

    let mut disks = Vec::new();
    for index in 0..26u32 {
        if mask & (1 << index) == 0 {
            continue;
        }
        let letter = char::from(b'A' + index as u8);
        let root = format!("{}:\\", letter);
        let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();

        let kind = drive_kind(unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) });
        let (total, free) = disk_space(&wide);
        if total == 0 {
            // 光驱无介质等情况，跳过容量为 0 的盘。
            if kind == "光驱" {
                continue;
            }
        }

        let (label, file_system) = volume_info(&wide);
        let used_percent = if total > 0 {
            (((total - free) as f64 / total as f64) * 100.0).round() as u8
        } else {
            0
        };

        disks.push(DiskInfo {
            letter: format!("{}:", letter),
            label,
            file_system,
            kind,
            total_gb: round1(total as f64 / GB),
            free_gb: round1(free as f64 / GB),
            used_percent,
        });
    }

    disks.sort_by(|a, b| a.letter.cmp(&b.letter));
    Ok(disks)
}

fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn drive_kind(code: u32) -> String {
    if code == DRIVE_FIXED {
        "固定磁盘".to_string()
    } else if code == DRIVE_REMOVABLE {
        "可移动磁盘".to_string()
    } else if code == DRIVE_REMOTE {
        "网络驱动器".to_string()
    } else if code == DRIVE_CDROM {
        "光驱".to_string()
    } else if code == DRIVE_RAMDISK {
        "内存盘".to_string()
    } else {
        "未知".to_string()
    }
}

fn disk_space(wide: &[u16]) -> (u64, u64) {
    let mut free_to_caller = 0u64;
    let mut total = 0u64;
    let mut total_free = 0u64;
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            PCWSTR(wide.as_ptr()),
            Some(&mut free_to_caller),
            Some(&mut total),
            Some(&mut total_free),
        )
    };
    if ok.is_err() {
        return (0, 0);
    }
    (total, total_free)
}

fn volume_info(wide: &[u16]) -> (String, String) {
    let mut label = [0u16; 128];
    let mut fs = [0u16; 32];
    let mut serial = 0u32;
    let mut max_len = 0u32;
    let mut flags = 0u32;

    let ok = unsafe {
        GetVolumeInformationW(
            PCWSTR(wide.as_ptr()),
            Some(&mut label[..]),
            Some(&mut serial),
            Some(&mut max_len),
            Some(&mut flags),
            Some(&mut fs[..]),
        )
    };

    if ok.is_err() {
        return (String::new(), String::new());
    }

    (to_string(&label), to_string(&fs))
}

fn to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_real_disks() {
        let disks = list_disks().expect("枚举磁盘失败");
        assert!(!disks.is_empty(), "没有读到任何磁盘");
        for disk in &disks {
            println!(
                "{} | {} | {} | {} | 总 {:.1}GB / 可用 {:.1}GB | 已用 {}%",
                disk.letter,
                disk.label,
                disk.kind,
                disk.file_system,
                disk.total_gb,
                disk.free_gb,
                disk.used_percent
            );
        }
    }
}

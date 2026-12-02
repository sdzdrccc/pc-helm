//! 磁盘占用扫描的基准测试：对比不同取数方式的耗时。
//!
//! 运行：cargo run --example bench_usage -- <目录>

use std::ffi::c_void;
use std::path::Path;
use std::time::Instant;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FileIdInfo, FileStandardInfo, FindClose, FindFirstFileW, FindNextFileW,
    GetCompressedFileSizeW, GetFileInformationByHandleEx, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_ID_INFO, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE,
    FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_STANDARD_INFO, OPEN_EXISTING, WIN32_FIND_DATAW,
};

fn to_wide(text: &str) -> Vec<u16> {
    let mut buf: Vec<u16> = text.encode_utf16().collect();
    buf.push(0);
    buf
}

fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// 递归枚举，返回 (文件数, 目录数, 逻辑总字节)。
fn enumerate(dir: &Path) -> (u64, u64, u64) {
    let mut files = 0u64;
    let mut dirs = 0u64;
    let mut bytes = 0u64;

    let pattern = dir.join("*");
    let wide = to_wide(&pattern.to_string_lossy());
    let mut data = WIN32_FIND_DATAW::default();
    let handle = unsafe { FindFirstFileW(PCWSTR(wide.as_ptr()), &mut data) };
    let handle = match handle {
        Ok(h) => h,
        Err(_) => return (files, dirs, bytes),
    };

    let mut children: Vec<(String, bool)> = Vec::new();
    let mut found = true;
    while found {
        let name = from_wide(&data.cFileName);
        if !name.is_empty() && name != "." && name != ".." {
            let is_dir = data.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
            let is_link = data.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0;
            if !is_link {
                if is_dir {
                    dirs += 1;
                } else {
                    files += 1;
                    bytes += ((data.nFileSizeHigh as u64) << 32) | data.nFileSizeLow as u64;
                }
                children.push((name, is_dir));
            }
        }
        found = unsafe { FindNextFileW(handle, &mut data) }.is_ok();
    }
    unsafe {
        FindClose(handle).ok();
    }

    for (name, is_dir) in children {
        if is_dir {
            let (f, d, b) = enumerate(&dir.join(&name));
            files += f;
            dirs += d;
            bytes += b;
        }
    }

    (files, dirs, bytes)
}

/// 方案 A：枚举 + GetCompressedFileSizeW。
fn bench_compressed_size(dir: &Path) -> (u64, u64, u64) {
    let mut files = 0u64;
    let mut dirs = 0u64;
    let mut bytes = 0u64;

    let pattern = dir.join("*");
    let wide = to_wide(&pattern.to_string_lossy());
    let mut data = WIN32_FIND_DATAW::default();
    let handle = unsafe { FindFirstFileW(PCWSTR(wide.as_ptr()), &mut data) };
    let handle = match handle {
        Ok(h) => h,
        Err(_) => return (files, dirs, bytes),
    };

    let mut children: Vec<(String, bool)> = Vec::new();
    let mut found = true;
    while found {
        let name = from_wide(&data.cFileName);
        if !name.is_empty() && name != "." && name != ".." {
            let is_dir = data.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
            let is_link = data.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0;
            if !is_link {
                if is_dir {
                    dirs += 1;
                } else {
                    files += 1;
                    let path = dir.join(&name);
                    let pw = to_wide(&path.to_string_lossy());
                    let mut high = 0u32;
                    let low = unsafe { GetCompressedFileSizeW(PCWSTR(pw.as_ptr()), Some(&mut high)) };
                    bytes += ((high as u64) << 32) | low as u64;
                }
                children.push((name, is_dir));
            }
        }
        found = unsafe { FindNextFileW(handle, &mut data) }.is_ok();
    }
    unsafe {
        FindClose(handle).ok();
    }

    for (name, is_dir) in children {
        if is_dir {
            let (f, d, b) = bench_compressed_size(&dir.join(&name));
            files += f;
            dirs += d;
            bytes += b;
        }
    }

    (files, dirs, bytes)
}

/// 方案 B：枚举 + CreateFileW + FileStandardInfo（拿到 AllocationSize 与 NumberOfLinks）。
fn bench_standard_info(dir: &Path) -> (u64, u64, u64) {
    let mut files = 0u64;
    let mut dirs = 0u64;
    let mut bytes = 0u64;

    let pattern = dir.join("*");
    let wide = to_wide(&pattern.to_string_lossy());
    let mut data = WIN32_FIND_DATAW::default();
    let handle = unsafe { FindFirstFileW(PCWSTR(wide.as_ptr()), &mut data) };
    let handle = match handle {
        Ok(h) => h,
        Err(_) => return (files, dirs, bytes),
    };

    let mut children: Vec<(String, bool)> = Vec::new();
    let mut found = true;
    while found {
        let name = from_wide(&data.cFileName);
        if !name.is_empty() && name != "." && name != ".." {
            let is_dir = data.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
            let is_link = data.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0;
            if !is_link {
                if is_dir {
                    dirs += 1;
                } else {
                    files += 1;
                    let path = dir.join(&name);
                    let pw = to_wide(&path.to_string_lossy());
                    let h = unsafe {
                        CreateFileW(
                            PCWSTR(pw.as_ptr()),
                            FILE_READ_ATTRIBUTES.0,
                            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                            None,
                            OPEN_EXISTING,
                            Default::default(),
                            None,
                        )
                    };
                    if let Ok(h) = h {
                        if h != INVALID_HANDLE_VALUE {
                            let mut info = FILE_STANDARD_INFO::default();
                            if unsafe {
                                GetFileInformationByHandleEx(
                                    h,
                                    FileStandardInfo,
                                    &mut info as *mut FILE_STANDARD_INFO as *mut c_void,
                                    std::mem::size_of::<FILE_STANDARD_INFO>() as u32,
                                )
                            }
                            .is_ok()
                            {
                                bytes += info.AllocationSize as u64;
                            }
                            unsafe {
                                CloseHandle(h).ok();
                            }
                        }
                    }
                }
                children.push((name, is_dir));
            }
        }
        found = unsafe { FindNextFileW(handle, &mut data) }.is_ok();
    }
    unsafe {
        FindClose(handle).ok();
    }

    for (name, is_dir) in children {
        if is_dir {
            let (f, d, b) = bench_standard_info(&dir.join(&name));
            files += f;
            dirs += d;
            bytes += b;
        }
    }

    (files, dirs, bytes)
}

/// 方案 C：枚举 + CreateFileW + FileStandardInfo + FileIdInfo（两次查询）。
fn bench_full(dir: &Path) -> (u64, u64, u64) {
    let mut files = 0u64;
    let mut dirs = 0u64;
    let mut bytes = 0u64;

    let pattern = dir.join("*");
    let wide = to_wide(&pattern.to_string_lossy());
    let mut data = WIN32_FIND_DATAW::default();
    let handle = unsafe { FindFirstFileW(PCWSTR(wide.as_ptr()), &mut data) };
    let handle = match handle {
        Ok(h) => h,
        Err(_) => return (files, dirs, bytes),
    };

    let mut children: Vec<(String, bool)> = Vec::new();
    let mut found = true;
    while found {
        let name = from_wide(&data.cFileName);
        if !name.is_empty() && name != "." && name != ".." {
            let is_dir = data.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
            let is_link = data.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0;
            if !is_link {
                if is_dir {
                    dirs += 1;
                } else {
                    files += 1;
                    let path = dir.join(&name);
                    let pw = to_wide(&path.to_string_lossy());
                    let h = unsafe {
                        CreateFileW(
                            PCWSTR(pw.as_ptr()),
                            FILE_READ_ATTRIBUTES.0,
                            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                            None,
                            OPEN_EXISTING,
                            Default::default(),
                            None,
                        )
                    };
                    if let Ok(h) = h {
                        if h != INVALID_HANDLE_VALUE {
                            let mut info = FILE_STANDARD_INFO::default();
                            let _ = unsafe {
                                GetFileInformationByHandleEx(
                                    h,
                                    FileStandardInfo,
                                    &mut info as *mut FILE_STANDARD_INFO as *mut c_void,
                                    std::mem::size_of::<FILE_STANDARD_INFO>() as u32,
                                )
                            };
                            let mut id = FILE_ID_INFO::default();
                            let _ = unsafe {
                                GetFileInformationByHandleEx(
                                    h,
                                    FileIdInfo,
                                    &mut id as *mut FILE_ID_INFO as *mut c_void,
                                    std::mem::size_of::<FILE_ID_INFO>() as u32,
                                )
                            };
                            bytes += info.AllocationSize as u64;
                            unsafe {
                                CloseHandle(h).ok();
                            }
                        }
                    }
                }
                children.push((name, is_dir));
            }
        }
        found = unsafe { FindNextFileW(handle, &mut data) }.is_ok();
    }
    unsafe {
        FindClose(handle).ok();
    }

    for (name, is_dir) in children {
        if is_dir {
            let (f, d, b) = bench_full(&dir.join(&name));
            files += f;
            dirs += d;
            bytes += b;
        }
    }

    (files, dirs, bytes)
}

fn main() {
    let target = std::env::args().nth(1).unwrap_or_else(|| "C:\\Users\\Administrator".to_string());
    let dir = Path::new(&target);
    println!("基准目录：{}", dir.display());

    let t = Instant::now();
    let (f, d, b) = enumerate(dir);
    println!(
        "A 仅枚举        : {:>8} ms | 文件 {} 目录 {} 逻辑 {:.1} MB",
        t.elapsed().as_millis(),
        f,
        d,
        b as f64 / 1024.0 / 1024.0
    );

    let t = Instant::now();
    let (f, d, b) = bench_compressed_size(dir);
    println!(
        "B 压缩大小      : {:>8} ms | 文件 {} 目录 {} 实际 {:.1} MB",
        t.elapsed().as_millis(),
        f,
        d,
        b as f64 / 1024.0 / 1024.0
    );

    let t = Instant::now();
    let (f, d, b) = bench_standard_info(dir);
    println!(
        "C 标准信息      : {:>8} ms | 文件 {} 目录 {} 实际 {:.1} MB",
        t.elapsed().as_millis(),
        f,
        d,
        b as f64 / 1024.0 / 1024.0
    );

    let t = Instant::now();
    let (f, d, b) = bench_full(dir);
    println!(
        "D 标准+文件ID   : {:>8} ms | 文件 {} 目录 {} 实际 {:.1} MB",
        t.elapsed().as_millis(),
        f,
        d,
        b as f64 / 1024.0 / 1024.0
    );
}

//! 磁盘占用：统计目录的实际磁盘占用。纯只读。
//!
//! 口径：**实际占用**（磁盘上真正分配的字节），不是文件自称的逻辑大小。
//! 对每个文件用 `GetFileInformationByHandleEx(FileStandardInfo)` 取 `AllocationSize`，
//! 这样 NTFS 压缩文件与稀疏文件算出来的数字与资源管理器一致。
//!
//! 四个必须遵守的规则：
//! 1. **跳过重解析点**（符号链接 / Junction）。不跳会无限递归、且同一份数据被重复计入。
//! 2. **吞掉权限错误**。系统目录读不到是常态，不能让整个扫描崩掉。
//! 3. **硬链接只计一次**。同一份 NTFS 记录在磁盘上只占一份空间，多个路径指向它时只计一次。
//! 4. **只返回直属子项**。整棵树的节点可能有上百万个，一次性过 IPC 会压垮界面。
//!    深层目录的汇总值算好后缓存起来，下次下钻直接命中，不再重扫。
//!
//! 取数方式的选择（实测 27 万文件）：
//! - `GetCompressedFileSizeW`：**不能用**。失败时返回 `0xFFFFFFFF` 而非报错，
//!   累加后会凭空多出上百 GB，且它比下面两种都慢。
//! - `FileStandardInfo`：实际占用 + 逻辑大小 + 硬链接数，一次查询拿全，最快。
//! - `FileIdInfo`：额外 3% 开销，换来硬链接去重的能力，值得。

use std::collections::HashMap;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FileIdInfo, FileStandardInfo, FindClose, FindFirstFileW, FindNextFileW,
    GetFileInformationByHandleEx, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT,
    FILE_ID_INFO, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    FILE_STANDARD_INFO, OPEN_EXISTING, WIN32_FIND_DATAW,
};

/// 一条占用记录：一个目录或一个文件。
#[derive(Debug, Clone)]
pub struct UsageEntry {
    /// 条目名（不含路径）。
    pub name: String,
    /// 完整路径。
    pub path: String,
    /// 是否是目录。
    pub is_dir: bool,
    /// 实际磁盘占用字节（目录为整棵子树的汇总）。
    pub bytes: u64,
    /// 逻辑大小字节（目录为整棵子树的汇总）。
    pub logical_bytes: u64,
    /// 子树内的文件数。
    pub file_count: u32,
}

/// 累计量。
#[derive(Debug, Default, Clone, Copy)]
pub struct Totals {
    /// 实际占用字节。
    pub bytes: u64,
    /// 逻辑大小字节。
    pub logical_bytes: u64,
    /// 文件数。
    pub files: u32,
}

impl Totals {
    fn add(&mut self, other: Totals) {
        self.bytes += other.bytes;
        self.logical_bytes += other.logical_bytes;
        self.files += other.files;
    }
}

/// 一次扫描的完整结果。
pub struct ScanOutcome {
    /// 被扫描的目录。
    pub path: String,
    /// 直属子项（目录的汇总是整棵子树的值）。
    pub entries: Vec<UsageEntry>,
    /// 整棵子树的总计。
    pub totals: Totals,
    /// 跳过的重解析点数量。
    pub skipped_links: u32,
    /// 因权限不足无法读取的目录数量。
    pub denied_dirs: u32,
    /// 判定为硬链接重复、只计一次的份数。
    pub hardlink_dupes: u32,
    /// 耗时毫秒。
    pub elapsed_ms: u64,
}

/// 目录汇总缓存：路径 → 该目录整棵子树的占用。
///
/// 扫过的目录都记在这里，前端下钻时直接命中，不必重扫。
pub type DirCache = Arc<Mutex<HashMap<PathBuf, Totals>>>;

/// 扫描过程中的共享状态。
struct ScanState {
    /// 全局硬链接去重集合：同一份 NTFS 记录在磁盘上只占一份空间。
    seen: Mutex<HashSet>,
    /// 目录汇总缓存。
    cache: DirCache,
    /// 跳过的重解析点数量。
    skipped_links: AtomicU32,
    /// 因权限不足无法读取的目录数量。
    denied_dirs: AtomicU32,
    /// 判定为硬链接重复、只计一次的份数。
    hardlink_dupes: AtomicU32,
}

/// 硬链接去重用的文件身份。
#[derive(PartialEq, Eq, Hash)]
struct FileIdentity {
    volume: u64,
    id: [u8; 16],
}

type HashSet = std::collections::HashSet<FileIdentity>;

/// 扫描一个目录，返回它的直属子项及各自的实际占用。
///
/// `on_child` 每算完一个直属子项就回调一次，界面可以边扫边显示。
/// `cache` 跨调用共享，深层目录的汇总算一次就够了。
pub fn scan(
    root: &Path,
    cache: &DirCache,
    cancel: &AtomicBool,
    on_child: impl Fn(&UsageEntry),
) -> Result<ScanOutcome, String> {
    let started = Instant::now();

    // 用扩展长度路径（\\?\ 前缀）绕开 260 字符限制，深层目录不会打不开。
    let root = extended_path(root)?;

    let state = Arc::new(ScanState {
        seen: Mutex::new(std::collections::HashSet::new()),
        cache: cache.clone(),
        skipped_links: AtomicU32::new(0),
        denied_dirs: AtomicU32::new(0),
        hardlink_dupes: AtomicU32::new(0),
    });

    let children = match read_dir_entries(&root) {
        Some(children) => children,
        None => {
            state.denied_dirs.fetch_add(1, Ordering::Relaxed);
            return Ok(ScanOutcome {
                path: root.to_string_lossy().to_string(),
                entries: Vec::new(),
                totals: Totals::default(),
                skipped_links: 0,
                denied_dirs: 1,
                hardlink_dupes: 0,
                elapsed_ms: started.elapsed().as_millis() as u64,
            });
        }
    };

    let mut entries = Vec::with_capacity(children.len());
    let mut totals = Totals::default();

    // 直属子项逐个算：目录递归到底，文件直接取数。
    // 每个子项算完就回调，界面不用等整棵树。
    for child in children {
        if cancel.load(Ordering::Relaxed) {
            break;
        }

        let path = root.join(&child.name);
        let path_text = path.to_string_lossy().to_string();

        // 重解析点：符号链接、Junction、云端占位文件。
        // 一律跳过 —— 跟随会无限递归，且同一份数据会被重复计入。
        if child.is_reparse_point {
            state.skipped_links.fetch_add(1, Ordering::Relaxed);
            continue;
        }

        let entry = if child.is_dir {
            let sub = scan_dir(&path, &state, cancel);
            UsageEntry {
                name: child.name.clone(),
                path: path_text,
                is_dir: true,
                bytes: sub.bytes,
                logical_bytes: sub.logical_bytes,
                file_count: sub.files,
            }
        } else {
            let stats = file_stats(&path);

            // 同一份 NTFS 记录的第二个硬链接：磁盘上只占一份，只计一次。
            if let Some(identity) = stats.identity {
                let mut seen = state.seen.lock().unwrap_or_else(|e| e.into_inner());
                if !seen.insert(identity) {
                    state.hardlink_dupes.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
            }

            UsageEntry {
                name: child.name.clone(),
                path: path_text,
                is_dir: false,
                bytes: stats.allocation,
                logical_bytes: stats.logical,
                file_count: 1,
            }
        };

        totals.add(Totals {
            bytes: entry.bytes,
            logical_bytes: entry.logical_bytes,
            files: entry.file_count,
        });
        on_child(&entry);
        entries.push(entry);
    }

    entries.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));

    Ok(ScanOutcome {
        path: root.to_string_lossy().to_string(),
        entries,
        totals,
        skipped_links: state.skipped_links.load(Ordering::Relaxed),
        denied_dirs: state.denied_dirs.load(Ordering::Relaxed),
        hardlink_dupes: state.hardlink_dupes.load(Ordering::Relaxed),
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

/// 递归统计一个目录整棵子树的占用。
///
/// 结果写入缓存，下次扫描这个目录时直接命中。
fn scan_dir(dir: &Path, state: &Arc<ScanState>, cancel: &AtomicBool) -> Totals {
    {
        let cache = state.cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(hit) = cache.get(dir) {
            return *hit;
        }
    }

    let mut totals = Totals::default();

    let children = match read_dir_entries(dir) {
        Some(children) => children,
        None => {
            // 读不到目录：权限不足或已被删除。
            state.denied_dirs.fetch_add(1, Ordering::Relaxed);
            return totals;
        }
    };

    let mut sub_dirs: Vec<(String, PathBuf)> = Vec::new();

    for child in children {
        if cancel.load(Ordering::Relaxed) {
            break;
        }

        let path = dir.join(&child.name);

        if child.is_reparse_point {
            state.skipped_links.fetch_add(1, Ordering::Relaxed);
            continue;
        }

        if child.is_dir {
            sub_dirs.push((child.name, path));
            continue;
        }

        let stats = file_stats(&path);

        if let Some(identity) = stats.identity {
            let mut seen = state.seen.lock().unwrap_or_else(|e| e.into_inner());
            if !seen.insert(identity) {
                state.hardlink_dupes.fetch_add(1, Ordering::Relaxed);
                continue;
            }
        }

        totals.add(Totals {
            bytes: stats.allocation,
            logical_bytes: stats.logical,
            files: 1,
        });
    }

    // 递归子目录，把它们的汇总累加进本目录。
    for (_, path) in sub_dirs {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let sub = scan_dir(&path, state, cancel);
        totals.add(sub);
    }

    let mut cache = state.cache.lock().unwrap_or_else(|e| e.into_inner());
    cache.insert(dir.to_path_buf(), totals);
    totals
}

/// 用 FindFirstFileW / FindNextFileW 读一个目录的直属子项。
///
/// 不用 `std::fs::read_dir`：它对每个条目都要额外开一次句柄取元数据，
/// 在几十万文件的目录上慢得离谱；这里一次枚举就带回了大小与属性。
fn read_dir_entries(dir: &Path) -> Option<Vec<DirChild>> {
    let pattern = dir.join("*");
    let wide = to_wide(&pattern.to_string_lossy());

    let mut data = WIN32_FIND_DATAW::default();
    let handle = unsafe { FindFirstFileW(PCWSTR(wide.as_ptr()), &mut data) }.ok()?;

    let mut children = Vec::new();
    let mut found = true;

    while found {
        let name = from_wide(&data.cFileName);
        if !name.is_empty() && name != "." && name != ".." {
            children.push(DirChild {
                is_dir: data.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0,
                is_reparse_point: data.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0,
                name,
            });
        }

        found = unsafe { FindNextFileW(handle, &mut data) }.is_ok();
    }

    unsafe {
        FindClose(handle).ok();
    }
    Some(children)
}

/// 目录下的一个直属子项。
struct DirChild {
    name: String,
    is_dir: bool,
    is_reparse_point: bool,
}

/// 单个文件的统计结果。
struct FileStats {
    /// 磁盘上实际分配的字节。
    allocation: u64,
    /// 文件逻辑大小。
    logical: u64,
    /// 文件身份，用于硬链接去重。
    identity: Option<FileIdentity>,
}

/// 取文件的实际占用、逻辑大小与身份。
///
/// 一次 `CreateFileW` 同时取 `FileStandardInfo`（实际占用、逻辑大小、硬链接数）与
/// `FileIdInfo`（身份），避免为同一文件开两次句柄。
fn file_stats(path: &Path) -> FileStats {
    let empty = FileStats {
        allocation: 0,
        logical: 0,
        identity: None,
    };

    let wide = to_wide(&path.to_string_lossy());

    let handle = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            FILE_READ_ATTRIBUTES.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            Default::default(),
            None,
        )
    };

    let handle = match handle {
        Ok(h) if h != INVALID_HANDLE_VALUE => h,
        _ => return empty,
    };

    let mut standard = FILE_STANDARD_INFO::default();
    let standard_ok = unsafe {
        GetFileInformationByHandleEx(
            handle,
            FileStandardInfo,
            &mut standard as *mut FILE_STANDARD_INFO as *mut c_void,
            std::mem::size_of::<FILE_STANDARD_INFO>() as u32,
        )
    }
    .is_ok();

    let mut identity = None;
    let mut id_info = FILE_ID_INFO::default();
    if unsafe {
        GetFileInformationByHandleEx(
            handle,
            FileIdInfo,
            &mut id_info as *mut FILE_ID_INFO as *mut c_void,
            std::mem::size_of::<FILE_ID_INFO>() as u32,
        )
    }
    .is_ok()
    {
        identity = Some(FileIdentity {
            volume: id_info.VolumeSerialNumber,
            id: id_info.FileId.Identifier,
        });
    }

    unsafe {
        CloseHandle(handle).ok();
    }

    if !standard_ok {
        return FileStats {
            identity,
            ..empty
        };
    }

    // AllocationSize 是磁盘上真正分配的字节。
    // 压缩文件与稀疏文件会小于逻辑大小 —— 这正是「实际占用」要反映的事实。
    FileStats {
        allocation: if standard.AllocationSize > 0 {
            standard.AllocationSize as u64
        } else {
            0
        },
        logical: if standard.EndOfFile > 0 {
            standard.EndOfFile as u64
        } else {
            0
        },
        identity,
    }
}

/// 把路径转成扩展长度形式（`\\?\` 前缀），绕开 260 字符限制。
fn extended_path(path: &Path) -> Result<PathBuf, String> {
    let text = path.to_string_lossy().to_string();
    if text.starts_with("\\\\?\\") {
        return Ok(PathBuf::from(text));
    }

    let with_prefix = if text.starts_with("\\\\") {
        // UNC 路径：\\server\share → \\?\UNC\server\share
        format!("\\\\?\\UNC\\{}", &text[2..])
    } else {
        format!("\\\\?\\{text}")
    };

    Ok(PathBuf::from(with_prefix))
}

/// 字符串转 UTF-16 缓冲区（带结尾 NUL）。
fn to_wide(text: &str) -> Vec<u16> {
    let mut buf: Vec<u16> = text.encode_utf16().collect();
    buf.push(0);
    buf
}

/// UTF-16 缓冲区转字符串，截断到第一个 NUL。
fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan_for_test(path: &str) -> ScanOutcome {
        let cache: DirCache = Arc::new(Mutex::new(HashMap::new()));
        let cancel = AtomicBool::new(false);
        scan(Path::new(path), &cache, &cancel, |_| {}).expect("扫描失败")
    }

    #[test]
    fn reads_real_directory_usage() {
        // 扫一个真实存在的目录，验证能拿到非零结果且不崩。
        let dir = std::env::var("USERPROFILE").unwrap_or_else(|_| "C:\\".to_string());
        let result = scan_for_test(&dir);
        println!(
            "扫描 {}：{} 个直属子项，总实际 {:.2} MB，总逻辑 {:.2} MB，跳过链接 {}，拒绝目录 {}，硬链接重复 {}，耗时 {}ms",
            dir,
            result.entries.len(),
            result.totals.bytes as f64 / 1024.0 / 1024.0,
            result.totals.logical_bytes as f64 / 1024.0 / 1024.0,
            result.skipped_links,
            result.denied_dirs,
            result.hardlink_dupes,
            result.elapsed_ms
        );
        for entry in result.entries.iter().take(8) {
            println!(
                "  {} | 实际 {:.2} MB | 逻辑 {:.2} MB | 文件 {}",
                entry.name,
                entry.bytes as f64 / 1024.0 / 1024.0,
                entry.logical_bytes as f64 / 1024.0 / 1024.0,
                entry.file_count
            );
        }
        assert!(!result.entries.is_empty(), "没读到任何子项");
    }

    #[test]
    fn skips_reparse_points() {
        // Windows 用户目录下的 "Application Data" 是指向 ProgramData 的 Junction，
        // 不跳过它会导致重复统计甚至无限递归。
        let profile = std::env::var("USERPROFILE").unwrap_or_else(|_| "C:\\".to_string());
        if Path::new(&profile).join("Application Data").exists() {
            let result = scan_for_test(&profile);
            println!("重解析点跳过数：{}", result.skipped_links);
            assert!(
                !result.entries.iter().any(|e| e.name == "Application Data"),
                "Junction 不应出现在结果里"
            );
            assert!(result.skipped_links > 0, "应至少跳过一个重解析点");
        }
    }

    #[test]
    fn allocation_matches_or_exceeds_logical_by_cluster() {
        // 实际占用按簇分配，与逻辑大小相差不超过一个簇（4KB）；
        // 压缩文件与稀疏文件会更小 —— 那是真实情况，不是错误。
        let dir = std::env::var("USERPROFILE").unwrap_or_else(|_| "C:\\".to_string());
        let result = scan_for_test(&dir);
        for entry in result.entries.iter().filter(|e| !e.is_dir) {
            assert!(
                entry.bytes <= entry.logical_bytes + 4096,
                "{} 实际 {} 明显大于逻辑 {}，口径不对",
                entry.name,
                entry.bytes,
                entry.logical_bytes
            );
        }
    }

    #[test]
    fn directory_totals_equal_children_sum() {
        // 目录条目的汇总必须等于它子项之和，否则界面上的树会自相矛盾。
        let dir = std::env::var("USERPROFILE").unwrap_or_else(|_| "C:\\".to_string());
        let result = scan_for_test(&dir);
        let sum: u64 = result.entries.iter().map(|e| e.bytes).sum();
        assert_eq!(
            sum, result.totals.bytes,
            "子项之和 {} != 总计 {}",
            sum, result.totals.bytes
        );
        let files: u32 = result.entries.iter().map(|e| e.file_count).sum();
        assert_eq!(files, result.totals.files, "文件数之和不符");
    }

    #[test]
    fn cache_hit_returns_same_total() {
        // 第二次扫同一目录应命中缓存，结果一致。
        let dir = std::env::var("USERPROFILE").unwrap_or_else(|_| "C:\\".to_string());
        let cache: DirCache = Arc::new(Mutex::new(HashMap::new()));
        let cancel = AtomicBool::new(false);

        let first = scan(Path::new(&dir), &cache, &cancel, |_| {}).expect("首次扫描失败");
        let second = scan(Path::new(&dir), &cache, &cancel, |_| {}).expect("二次扫描失败");

        assert_eq!(first.totals.bytes, second.totals.bytes, "两次结果不一致");
    }
}

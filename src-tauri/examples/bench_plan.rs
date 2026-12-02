//! 目录递归统计基准：单线程 vs 并行。
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Instant;

const ATTR_REPARSE: u32 = 0x400;

fn walk_serial(dir: &Path, depth: u32, out: &mut (u64, u32)) {
    if depth > 32 {
        return;
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let meta = match entry.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        if meta.file_attributes() & ATTR_REPARSE != 0 {
            continue;
        }
        if meta.is_dir() {
            walk_serial(&entry.path(), depth + 1, out);
        } else {
            out.0 += meta.len();
            out.1 += 1;
        }
    }
}

/// 并行版：顶层子目录分发给多个线程。
fn walk_parallel(root: &Path, workers: usize) -> (u64, u32) {
    let subs: Vec<PathBuf> = match std::fs::read_dir(root) {
        Ok(entries) => entries
            .flatten()
            .filter(|e| e.path().is_dir())
            .map(|e| e.path())
            .collect(),
        Err(_) => return (0, 0),
    };

    let bytes = AtomicU64::new(0);
    let files = AtomicU32::new(0);
    let index = AtomicU64::new(0);

    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let i = index.fetch_add(1, Ordering::Relaxed) as usize;
                if i >= subs.len() {
                    break;
                }
                let mut local = (0u64, 0u32);
                walk_serial(&subs[i], 0, &mut local);
                bytes.fetch_add(local.0, Ordering::Relaxed);
                files.fetch_add(local.1, Ordering::Relaxed);
            });
        }
    });

    (bytes.load(Ordering::Relaxed), files.load(Ordering::Relaxed))
}

fn report(label: &str, out: (u64, u32), secs: f64) {
    println!(
        "{:<12} 文件 {:>9} | {:>8.2} GB | {:>7.2}s",
        label,
        out.1,
        out.0 as f64 / 1024.0 / 1024.0 / 1024.0,
        secs
    );
}

fn main() {
    let target = std::env::args()
        .nth(1)
        .unwrap_or_else(|| r"C:\Users".to_string());
    let dir = Path::new(&target);
    let cores = std::thread::available_parallelism()
        .map(usize::from)
        .unwrap_or(4);
    println!("目录：{} | CPU 核数：{}", target, cores);

    let t = Instant::now();
    let mut serial = (0u64, 0u32);
    walk_serial(dir, 0, &mut serial);
    report("单线程", serial, t.elapsed().as_secs_f64());

    for workers in [cores, cores * 2] {
        let t = Instant::now();
        let out = walk_parallel(dir, workers);
        report(&format!("{workers} 线程"), out, t.elapsed().as_secs_f64());
    }
}

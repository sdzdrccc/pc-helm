use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use tauri::ipc::Channel;

use crate::models::{UsageNode, UsageProgress, UsageScan};
use crate::system::usage;

/// 全局扫描状态：目录汇总缓存 + 取消标志。
///
/// 缓存让下钻时不必重扫：第一次扫过的目录，汇总值直接命中。
#[derive(Default)]
pub struct ScanState {
    /// 目录路径 → 整棵子树的占用汇总。
    cache: usage::DirCache,
    /// 当前扫描的取消标志。
    cancel: Mutex<Option<Arc<AtomicBool>>>,
}

impl ScanState {
    /// 开始一次扫描，登记取消标志。
    fn begin(&self) -> Arc<AtomicBool> {
        let flag = Arc::new(AtomicBool::new(false));
        let mut guard = self.cancel.lock().unwrap_or_else(|e| e.into_inner());
        *guard = Some(flag.clone());
        flag
    }

    /// 结束一次扫描，注销取消标志。
    fn end(&self) {
        let mut guard = self.cancel.lock().unwrap_or_else(|e| e.into_inner());
        *guard = None;
    }

    /// 取消当前扫描。
    fn cancel(&self) {
        let guard = self.cancel.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(flag) = guard.as_ref() {
            flag.store(true, Ordering::Relaxed);
        }
    }
}

/// 扫描一个目录，返回其直属子项的实际占用。
///
/// 扫描可能耗时数十秒（大目录），因此：
/// - 放在后台线程跑，不阻塞界面；
/// - 通过 `progress` 通道逐个回传已算完的子项；
/// - 支持取消。
#[tauri::command]
pub async fn scan_usage(
    state: tauri::State<'_, ScanState>,
    path: String,
    progress: Channel<UsageProgress>,
) -> Result<UsageScan, String> {
    let cancel = state.begin();
    // 缓存是全局共享的：深层目录的汇总算一次，之后下钻直接命中。
    let cache = state.cache.clone();

    let handle = tauri::async_runtime::spawn_blocking(move || {
        run_scan(&path, &cache, &cancel, &progress)
    });

    let outcome = match handle.await {
        Ok(result) => result,
        Err(err) => Err(format!("扫描任务失败：{err}")),
    };

    state.end();
    outcome
}

/// 实际扫描逻辑。抽出来便于直接测试。
fn run_scan(
    path: &str,
    cache: &usage::DirCache,
    cancel: &AtomicBool,
    progress: &Channel<UsageProgress>,
) -> Result<UsageScan, String> {
    let root = PathBuf::from(path);
    usage::scan(&root, cache, cancel, |entry| {
        let _ = progress.send(UsageProgress {
            path: entry.path.clone(),
            bytes: entry.bytes,
            logical_bytes: entry.logical_bytes,
            file_count: entry.file_count,
            is_dir: entry.is_dir,
        });
    })
    .map(|scan| UsageScan {
        path: scan.path,
        entries: scan.entries.iter().map(to_model).collect(),
        total_bytes: scan.totals.bytes,
        total_logical_bytes: scan.totals.logical_bytes,
        total_files: scan.totals.files,
        elapsed_ms: scan.elapsed_ms,
        skipped_links: scan.skipped_links,
        denied_dirs: scan.denied_dirs,
        hardlink_dupes: scan.hardlink_dupes,
    })
}

/// 取消进行中的扫描。
#[tauri::command]
pub fn cancel_usage_scan(state: tauri::State<'_, ScanState>) {
    state.cancel();
}

/// 把内部扫描节点转成前端模型。
fn to_model(entry: &usage::UsageEntry) -> UsageNode {
    UsageNode {
        name: entry.name.clone(),
        path: entry.path.clone(),
        is_dir: entry.is_dir,
        bytes: entry.bytes,
        logical_bytes: entry.logical_bytes,
        file_count: entry.file_count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::atomic::AtomicBool;
    use tauri::ipc::InvokeResponseBody;

    /// 建一个记录所有消息的通道。
    fn recording_channel() -> (Channel<UsageProgress>, Arc<Mutex<Vec<UsageProgress>>>) {
        let received: Arc<Mutex<Vec<UsageProgress>>> = Arc::new(Mutex::new(Vec::new()));
        let sink = received.clone();
        let channel = Channel::new(move |message: InvokeResponseBody| {
            if let InvokeResponseBody::Json(text) = message {
                if let Ok(progress) = serde_json::from_str::<UsageProgress>(&text) {
                    sink.lock().unwrap_or_else(|e| e.into_inner()).push(progress);
                }
            }
            Ok(())
        });
        (channel, received)
    }

    #[test]
    fn scan_returns_entries_and_totals() {
        let dir = std::env::var("USERPROFILE").unwrap_or_else(|_| "C:\\".to_string());
        let cache: usage::DirCache = Arc::new(Mutex::new(HashMap::new()));
        let cancel = AtomicBool::new(false);
        let (channel, _received) = recording_channel();

        let result = run_scan(&dir, &cache, &cancel, &channel).expect("扫描失败");

        assert!(!result.entries.is_empty(), "没读到任何条目");
        assert!(result.total_bytes > 0, "总占用应为正数");

        // 条目按占用降序。
        for pair in result.entries.windows(2) {
            assert!(
                pair[0].bytes >= pair[1].bytes,
                "条目未按占用降序：{} < {}",
                pair[0].name,
                pair[1].name
            );
        }

        // 子项之和等于总计。
        let sum: u64 = result.entries.iter().map(|e| e.bytes).sum();
        assert_eq!(sum, result.total_bytes, "子项之和与总计不符");

        println!(
            "command 扫描 {}：{} 项，总 {:.2} MB，耗时 {}ms",
            result.path,
            result.entries.len(),
            result.total_bytes as f64 / 1024.0 / 1024.0,
            result.elapsed_ms
        );
    }

    #[test]
    fn progress_channel_reports_each_entry() {
        let dir = std::env::var("USERPROFILE").unwrap_or_else(|_| "C:\\".to_string());
        let cache: usage::DirCache = Arc::new(Mutex::new(HashMap::new()));
        let cancel = AtomicBool::new(false);
        let (channel, received) = recording_channel();

        let result = run_scan(&dir, &cache, &cancel, &channel).expect("扫描失败");

        let messages = received.lock().unwrap_or_else(|e| e.into_inner()).clone();
        assert_eq!(
            messages.len(),
            result.entries.len(),
            "进度消息数应与条目数一致"
        );

        // 每条消息的路径都应在结果里。
        for message in &messages {
            assert!(
                result.entries.iter().any(|e| e.path == message.path),
                "进度消息指向了不在结果里的路径：{}",
                message.path
            );
        }
    }

    #[test]
    fn cancel_stops_scan_early() {
        // 取消标志置位后，扫描应提前停止，条目数少于完整扫描。
        let dir = std::env::var("USERPROFILE").unwrap_or_else(|_| "C:\\".to_string());
        let cache: usage::DirCache = Arc::new(Mutex::new(HashMap::new()));
        let cancel = AtomicBool::new(true); // 一开始就取消
        let (channel, _received) = recording_channel();

        let result = run_scan(&dir, &cache, &cancel, &channel).expect("取消后不应报错");

        assert!(
            result.entries.is_empty(),
            "已取消的扫描不应返回条目，实际返回 {} 项",
            result.entries.len()
        );
    }

    #[test]
    fn scan_result_serializes_to_json() {
        // 前端拿到的是 JSON，必须能正确序列化（camelCase 字段名）。
        let dir = std::env::var("USERPROFILE").unwrap_or_else(|_| "C:\\".to_string());
        let cache: usage::DirCache = Arc::new(Mutex::new(HashMap::new()));
        let cancel = AtomicBool::new(false);
        let (channel, _received) = recording_channel();

        let result = run_scan(&dir, &cache, &cancel, &channel).expect("扫描失败");
        let json = serde_json::to_string(&result).expect("序列化失败");

        assert!(json.contains("totalBytes"), "缺少 totalBytes 字段");
        assert!(json.contains("logicalBytes"), "缺少 logicalBytes 字段");
        assert!(json.contains("fileCount"), "缺少 fileCount 字段");
        assert!(json.contains("skippedLinks"), "缺少 skippedLinks 字段");
        assert!(!json.contains("total_bytes"), "字段名未转成 camelCase");
    }
}

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // 提权辅助进程：同一个 exe，带参数时只执行特权操作然后退出，
    // 绝不初始化界面。必须在 Tauri 启动前拦截，否则会弹出窗口。
    #[cfg(windows)]
    if let Some(code) = pc_helm_lib::system::helper::run_if_helper() {
        std::process::exit(code);
    }

    // 顺带清理上次残留的请求/响应文件。
    pc_helm_lib::system::helper::sweep_stale();

    pc_helm_lib::system::debug_log::log(&format!(
        "主界面启动：管理员={}，参数={:?}",
        pc_helm_lib::system::elevation::is_elevated(),
        std::env::args().collect::<Vec<_>>()
    ));

    pc_helm_lib::run();
}

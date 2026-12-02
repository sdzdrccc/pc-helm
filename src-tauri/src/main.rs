#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // 以管理员运行：读全盘、写受保护注册表键、操作 Defender 都需要它。
    // 用户拒绝时降级为普通权限，受限功能会给出明确提示而不是静默失败。
    #[cfg(windows)]
    {
        // 启动即记录权限状态，权限问题最难在用户机器上复现。
        pc_helm_lib::system::debug_log::log(&format!(
            "启动：管理员={}，参数={:?}",
            pc_helm_lib::system::elevation::is_elevated(),
            std::env::args().collect::<Vec<_>>()
        ));

        // 调试时可用 PC_HELM_NO_ELEVATE=1 跳过自提权，避免 dev 模式反复重启。
        let skip = std::env::var("PC_HELM_NO_ELEVATE").is_ok_and(|v| v == "1");
        if !skip
            && !pc_helm_lib::system::elevation::is_elevated()
            && pc_helm_lib::system::elevation::relaunch_elevated()
        {
            // 提权实例已接手，当前进程退出，避免出现两个窗口。
            return;
        }
    }

    pc_helm_lib::run();
}

pub mod commands;
pub mod models;
pub mod safety;
pub mod system;

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::startup::list_startup_entries,
            commands::device::get_device_info,
            commands::hardware::get_hardware_info,
            commands::disk::list_disks,
            commands::apps::list_preinstalled_apps
        ])
        .run(tauri::generate_context!())
        .expect("PC Helm 启动失败");
}

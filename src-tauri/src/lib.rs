pub mod commands;
pub mod models;
pub mod safety;
pub mod system;

pub fn run() {
    tauri::Builder::default()
        .manage(commands::usage::ScanState::default())
        .manage(commands::plan::PlanControl::default())
        .invoke_handler(tauri::generate_handler![
            commands::startup::list_startup_entries,
            commands::device::get_device_info,
            commands::hardware::get_hardware_info,
            commands::disk::list_disks,
            commands::apps::list_preinstalled_apps,
            commands::usage::scan_usage,
            commands::usage::cancel_usage_scan,
            commands::plan::get_spec,
            commands::plan::save_spec,
            commands::plan::reset_spec,
            commands::plan::set_override,
            commands::plan::scan_plan,
            commands::plan::cancel_plan_scan,
            commands::plan::open_directory,
            commands::plan::open_url,
            commands::optimize::check_system_optimize,
            commands::optimize::open_settings_page,
            commands::optimize::get_update_pause,
            commands::optimize::pause_update_one_year,
            commands::optimize::resume_update,
            commands::optimize::get_defender_status,
            commands::optimize::set_defender_realtime,
            commands::optimize::list_tweaks,
            commands::optimize::set_tweak,
            commands::optimize::restart_explorer,
            commands::optimize::is_elevated,
            commands::settings::get_settings,
            commands::settings::save_settings,
            commands::settings::ignore_path,
            commands::settings::unignore_path
        ])
        .run(tauri::generate_context!())
        .expect("PC Helm 启动失败");
}

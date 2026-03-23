#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod types;
mod ui;
mod video;
mod window_win;

fn configure_gstreamer_plugin_path() {
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            let plugin_path = exe_dir.join("lib").join("gstreamer-1.0");
            unsafe {
                std::env::set_var("GST_PLUGIN_PATH", plugin_path);
                std::env::set_var("GST_PLUGIN_SYSTEM_PATH", "");
            }
        }
    }
}

fn main() {
    configure_gstreamer_plugin_path();
    ui::run_app();
}

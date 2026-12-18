mod commands;
pub mod core;
pub mod error;
pub mod model;
mod state;
mod tray;

use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        // [MUST] single-instance 必须第一个注册
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent, // 只在 macOS 生效，Windows 忽略
            None,
        ))
        .setup(|app| {
            let handle = app.handle().clone();
            let log_dir = core::logging::init(&handle)?;
            let config_dir = app.path().app_config_dir()?;

            // 读不到 / 损坏 / 版本过新 → 原文件已改名保存，以默认配置启动；提示随 get_config 返回
            let loaded = core::config::load(&config_dir);
            core::logging::cleanup_old_logs(&log_dir.join("runs"), loaded.config.settings.log_retention_days);
            core::config::sync_autostart(&handle, loaded.config.settings.auto_start);

            // 热键重建：注册失败不阻断启动，结果经 get_config().hotkeyErrors 返回
            let hotkey_errors = core::hotkey::rebuild_hotkeys(&handle, &loaded.config);

            // 托盘创建失败只记日志，不阻断启动
            let tray = tray::build(&handle, &loaded.config)
                .map_err(|e| tracing::warn!("tray init failed: {e}"))
                .ok();
            let tray_ok = tray.is_some();

            app.manage(state::AppState::new(
                loaded.config.clone(),
                loaded.reset_notice.clone(),
                hotkey_errors,
                config_dir,
                log_dir,
            ));

            tray::apply_startup_visibility(app, tray_ok)?;
            if let Some(t) = tray {
                app.manage(t); // [MUST] 持有 TrayIcon，否则被 drop 后图标消失
            }
            Ok(())
        })
        .on_window_event(tray::on_window_event)
        .invoke_handler(tauri::generate_handler![
            commands::workspace_cmd::get_config,
            commands::settings_cmd::get_settings,
            commands::settings_cmd::update_settings,
            commands::workspace_cmd::list_workspaces,
            commands::workspace_cmd::save_workspace,
            commands::workspace_cmd::delete_workspace,
            commands::workspace_cmd::duplicate_workspace,
            commands::workspace_cmd::add_action,
            commands::workspace_cmd::update_action,
            commands::workspace_cmd::delete_action,
            commands::workspace_cmd::reorder_actions,
            commands::workspace_cmd::set_action_enabled,
            commands::workspace_cmd::validate_workspace,
            commands::detect_cmd::detect_action_state,
            commands::run_cmd::run_workspace,
            commands::run_cmd::cancel_run,
            commands::run_cmd::get_active_runs,
            commands::picker_cmd::pick_executable,
            commands::picker_cmd::pick_folder,
            commands::picker_cmd::pick_save_file,
            commands::picker_cmd::pick_import_file,
            commands::picker_cmd::open_config_dir,
            commands::picker_cmd::open_log_dir,
            commands::transfer_cmd::export_config,
            commands::transfer_cmd::preview_import,
            commands::transfer_cmd::import_config,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
pub mod app;
pub mod error;
pub mod modules;
mod state;

use tauri::Manager;
use tauri_plugin_window_state::StateFlags;
use app::commands as app_commands;
use app::config as app_config;
use modules::launcher::{self as launcher, config as launcher_config, hotkey as launcher_hotkey};
use modules::paste::{self as paste, config as paste_config};
use modules::picker::{self as picker, config as picker_config};
use modules::workbench::commands as wb_commands;
use modules::workbench::{config as wb_config, hotkey as wb_hotkey, logging as wb_logging};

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
        .plugin(
            tauri_plugin_window_state::Builder::default()
                // 只恢复主窗口尺寸/位置；可见性由启动设置控制，辅助窗口完全不跟踪
                .with_state_flags(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED)
                .with_denylist(&["palette", "paste", "picker"])
                .build(),
        )
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent, // 只在 macOS 生效，Windows 忽略
            None,
        ))
        .setup(|app| {
            let handle = app.handle().clone();
            let log_dir = wb_logging::init(&handle)?;
            let config_dir = app.path().app_config_dir()?;

            // 1. 加载应用配置（含旧版单文件配置的一次性拆分迁移）
            //    读不到 / 损坏 / 版本过新 → 原文件已改名保存，以默认配置启动；提示随 get_app_state 返回
            let app_loaded = app_config::load(&config_dir);

            // 2. 加载工作台模块配置 modules/workbench.json（独立损坏恢复，不影响应用配置）
            let wb_loaded = wb_config::load(&config_dir);

            // 3. 加载快捷启动器模块配置 modules/launcher.json
            let launcher_loaded = launcher_config::load(&config_dir);

            // 4. 加载高级粘贴模块配置 modules/paste.json 与已保存的中转站记录 modules/paste_saved.json
            let paste_loaded = paste_config::load(&config_dir);
            let paste_saved_loaded = paste_config::load_saved(&config_dir);
            paste_config::purge_legacy_ai_key();

            // 5. 加载颜色选取器模块配置 modules/picker.json
            let picker_loaded = picker_config::load(&config_dir);

            wb_logging::cleanup_old_logs(
                &wb_logging::runs_dir(&log_dir),
                app_loaded.config.settings.log_retention_days,
            );
            app_config::sync_autostart(&handle, app_loaded.config.settings.auto_start);

            // 托盘创建失败只记日志，不阻断启动
            let tray = app::tray::build(&handle, &wb_loaded.config)
                .map_err(|e| tracing::warn!("tray init failed: {e}"))
                .ok();
            let tray_ok = tray.is_some();

            let wb_config_snapshot = wb_loaded.config.clone();
            let launcher_config_snapshot = launcher_loaded.config.clone();
            app.manage(state::AppState::new(
                app_loaded.config,
                wb_loaded.config,
                app_loaded.reset_notice,
                wb_loaded.reset_notice,
                Vec::new(),
                config_dir,
                log_dir,
            ));
            app.manage(launcher::LauncherState::new(
                launcher_loaded.config,
                launcher_loaded.reset_notice,
            ));
            let paste_reset_notice = paste_loaded.reset_notice.or(paste_saved_loaded.reset_notice);
            app.manage(paste::PasteState::new(
                paste_loaded.config,
                paste_reset_notice,
                paste_saved_loaded.config.items,
            ));
            app.manage(picker::PickerState::new(
                picker_loaded.config,
                picker_loaded.reset_notice,
            ));
            launcher::actions_set_workbench_actions(&handle, &wb_config_snapshot);
            if let Some(ls) = handle.try_state::<launcher::LauncherState>() {
                ls.set_module_actions("paste", launcher::actions::paste_actions());
                ls.set_module_actions("picker", launcher::actions::picker_actions());
            }

            // 热键注册中心同步：注册失败不阻断启动，结果经 get_app_state().hotkeyErrors 与 app://hotkey-errors 返回
            wb_hotkey::sync_hotkeys(&handle, &wb_config_snapshot);
            launcher_hotkey::sync_hotkeys(&handle, &launcher_config_snapshot);

            // 创建快捷启动器 / 高级粘贴浮动窗口（隐藏，由 Rust 侧持有）
            if let Err(e) = app::window::create_palette_window(&handle) {
                tracing::warn!("create palette window failed: {e}");
            }
            if let Err(e) = app::window::create_paste_window(&handle) {
                tracing::warn!("create paste window failed: {e}");
            }
            if let Err(e) = app::window::create_picker_window(&handle) {
                tracing::warn!("create picker window failed: {e}");
            }
            // 后台构建应用 / 文件索引与剪贴板监听（不阻塞启动）
            launcher::index::spawn_build(handle.clone());
            paste::monitor::spawn(handle.clone());

            app::tray::apply_startup_visibility(app, tray_ok)?;
            if let Some(t) = tray {
                app.manage(t); // [MUST] 持有 TrayIcon，否则被 drop 后图标消失
            }
            Ok(())
        })
        .on_window_event(app::tray::on_window_event)
        .invoke_handler(tauri::generate_handler![
            // 应用级命令
            app_commands::app_cmd::get_app_state,
            app_commands::app_cmd::update_app_settings,
            app_commands::app_cmd::set_last_module,
            app_commands::picker_cmd::pick_executable,
            app_commands::picker_cmd::pick_folder,
            app_commands::picker_cmd::pick_save_file,
            app_commands::picker_cmd::pick_import_file,
            app_commands::picker_cmd::open_config_dir,
            app_commands::picker_cmd::open_log_dir,
            app_commands::transfer_cmd::export_config,
            app_commands::transfer_cmd::preview_import,
            app_commands::transfer_cmd::import_config,
            // 工作台模块命令
            wb_commands::apps_cmd::list_installed_apps,
            wb_commands::apps_cmd::list_active_desktop_apps,
            wb_commands::apps_cmd::get_app_icon,
            wb_commands::workspace_cmd::get_workbench_config,
            wb_commands::config_cmd::get_workbench_settings,
            wb_commands::config_cmd::update_workbench_settings,
            wb_commands::workspace_cmd::list_workspaces,
            wb_commands::workspace_cmd::save_workspace,
            wb_commands::workspace_cmd::delete_workspace,
            wb_commands::workspace_cmd::duplicate_workspace,
            wb_commands::workspace_cmd::add_action,
            wb_commands::workspace_cmd::update_action,
            wb_commands::workspace_cmd::delete_action,
            wb_commands::workspace_cmd::reorder_actions,
            wb_commands::workspace_cmd::set_action_enabled,
            wb_commands::workspace_cmd::validate_workspace,
            wb_commands::detect_cmd::detect_action_state,
            wb_commands::run_cmd::run_workspace,
            wb_commands::run_cmd::cancel_run,
            wb_commands::run_cmd::get_active_runs,
            // 快捷启动器模块命令
            launcher::commands::get_launcher_config,
            launcher::commands::update_launcher_settings,
            launcher::commands::launcher_toggle,
            launcher::commands::launcher_show,
            launcher::commands::launcher_hide,
            launcher::commands::launcher_query,
            launcher::commands::launcher_execute,
            launcher::commands::launcher_index_status,
            launcher::commands::launcher_rebuild_index,
            // 高级粘贴模块命令
            paste::commands::get_paste_config,
            paste::commands::update_paste_settings,
            paste::commands::paste_open_chooser,
            paste::commands::paste_cancel,
            paste::commands::paste_history_list,
            paste::commands::paste_history_detail,
            paste::commands::paste_history_set_saved,
            paste::commands::paste_history_delete,
            paste::commands::paste_history_clear_unsaved,
            paste::commands::paste_history_copy,
            paste::commands::paste_history_apply,
            // 颜色选取器模块命令
            picker::commands::get_picker_config,
            picker::commands::update_picker_settings,
            picker::commands::picker_start,
            picker::commands::picker_cancel,
            picker::commands::picker_snapshot_meta,
            picker::commands::picker_snapshot_png,
            picker::commands::picker_pick,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

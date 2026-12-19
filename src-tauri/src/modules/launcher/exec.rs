use crate::error::ApiError;
use crate::modules::launcher::actions::ActionTarget;
use crate::modules::launcher::calc;
use crate::modules::launcher::clipboard;
use crate::modules::launcher::model::SearchResult;
use crate::modules::launcher::state::LauncherState;
use crate::modules::workbench::launcher::{shell_execute, LaunchError};
use std::path::Path;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_opener::OpenerExt;

fn close_process_handle(raw: isize) {
    if raw != 0 {
        unsafe {
            use windows::Win32::Foundation::{CloseHandle, HANDLE};
            let _ = CloseHandle(HANDLE(raw as *mut std::ffi::c_void));
        }
    }
}

fn launch_app(_app: &AppHandle, path: &str, args: &Option<Vec<String>>) -> Result<(), ApiError> {
    if path.trim().is_empty() || !Path::new(path).exists() {
        return Err(ApiError::new("LAUNCHER_LAUNCH_FAILED", "目标路径不存在"));
    }
    let args_vec = args.clone().unwrap_or_default();
    let working_dir = Path::new(path)
        .parent()
        .map(|p| p.to_string_lossy().to_string());
    let res = shell_execute(path, &args_vec, working_dir.as_deref(), 1);
    match res {
        Ok((_pid, handle)) => {
            close_process_handle(handle);
            Ok(())
        }
        Err(LaunchError::PermissionDenied(msg)) => Err(ApiError::new("LAUNCHER_PERMISSION_DENIED", msg)),
        Err(LaunchError::LaunchFailed(msg)) => Err(ApiError::new("LAUNCHER_LAUNCH_FAILED", msg)),
    }
}

fn open_dir(app: &AppHandle, dir: Result<std::path::PathBuf, tauri::Error>) -> Result<(), ApiError> {
    let dir = dir.map_err(|e| ApiError::with_source("LAUNCHER_LAUNCH_FAILED", "无法定位目录", e))?;
    app.opener()
        .open_path(dir.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| ApiError::with_source("LAUNCHER_LAUNCH_FAILED", "无法打开目录", e))
}

fn run_builtin(app: &AppHandle, action_id: &str) -> Result<(), ApiError> {
    match action_id {
        "open-settings" => {
            crate::app::tray::show_main(app);
            let _ = app.emit("app://open-settings", ());
            Ok(())
        }
        "open-config-dir" => open_dir(app, app.path().app_config_dir()),
        "open-log-dir" => open_dir(app, app.path().app_log_dir()),
        "rebuild-index" => {
            crate::modules::launcher::index::spawn_build(app.clone());
            Ok(())
        }
        "hide-to-tray" => {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.hide();
            }
            Ok(())
        }
        "quit" => {
            app.exit(0);
            Ok(())
        }
        other => Err(ApiError::new("INVALID_ARGUMENT", format!("未知命令：{other}"))),
    }
}

pub fn execute_result(app: &AppHandle, result: &SearchResult) -> Result<(), ApiError> {
    match result {
        SearchResult::App { path, args, .. } => launch_app(app, path, args),
        SearchResult::File { path, .. } => {
            if !Path::new(path).exists() {
                return Err(ApiError::new("LAUNCHER_LAUNCH_FAILED", "文件或目录不存在"));
            }
            app.opener()
                .open_path(path.clone(), None::<&str>)
                .map_err(|e| ApiError::with_source("LAUNCHER_LAUNCH_FAILED", "无法打开目标", e))
        }
        SearchResult::Web { url, .. } | SearchResult::Url { url, .. } => {
            let lower = url.to_ascii_lowercase();
            if !lower.starts_with("http://") && !lower.starts_with("https://") {
                return Err(ApiError::new("INVALID_ARGUMENT", "只允许打开 http(s) 链接"));
            }
            app.opener()
                .open_url(url.clone(), None::<&str>)
                .map_err(|e| ApiError::with_source("LAUNCHER_LAUNCH_FAILED", "无法打开网址", e))
        }
        SearchResult::Calc { expression, .. } => {
            let value = calc::eval(expression)
                .map_err(|e| ApiError::new("INVALID_ARGUMENT", format!("表达式无效：{e}")))?;
            clipboard::write_text(&value)
                .map_err(|e| ApiError::new("LAUNCHER_LAUNCH_FAILED", format!("复制结果失败：{e}")))?;
            Ok(())
        }
        SearchResult::Command { action_id, .. } => run_builtin(app, action_id),
        SearchResult::ModuleAction { module, action_id, .. } => {
            let Some(state) = app.try_state::<LauncherState>() else {
                return Err(ApiError::new("LAUNCHER_LAUNCH_FAILED", "启动器状态不可用"));
            };
            let Some(action) = state.action_target(module, action_id) else {
                return Err(ApiError::new("LAUNCHER_LAUNCH_FAILED", "动作已失效或模块配置已变更"));
            };
            match action.target {
                ActionTarget::WorkbenchRunWorkspace(ws_id) => {
                    crate::modules::workbench::commands::run_cmd::run_workspace_with_app(app.clone(), ws_id)
                        .map(|_| ())
                }
                ActionTarget::PasteOpen => crate::modules::paste::commands::open_chooser_inner(app),
                ActionTarget::PickerStart => crate::modules::picker::commands::trigger_inner(app),
            }
        }
    }
}

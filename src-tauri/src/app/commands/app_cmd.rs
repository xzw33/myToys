use super::update_app_config;
use crate::app::config;
use crate::app::model::{AppSettings, AppStateResult};
use crate::error::ApiError;
use crate::modules::workbench::logging;
use crate::state::AppState;
use tauri::{AppHandle, State};

/// 启动时一次取齐：应用配置 + 应用配置重置提示 + 热键错误
#[tauri::command]
pub fn get_app_state(state: State<'_, AppState>) -> Result<AppStateResult, ApiError> {
    let config = state.lock_app_config().clone();
    let reset_notice = state
        .startup
        .app_reset_notice
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    let hotkey_errors = state
        .startup
        .hotkey_errors
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    Ok(AppStateResult { config, reset_notice, hotkey_errors })
}

#[tauri::command]
pub fn update_app_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    mut settings: AppSettings,
) -> Result<AppSettings, ApiError> {
    settings.log_retention_days = settings.log_retention_days.clamp(1, 365);
    if !matches!(settings.theme.as_str(), "light" | "dark" | "auto") {
        settings.theme = "auto".to_string();
    }

    let (auto_start_changed, retention_changed, saved) = update_app_config(&state, |cfg| {
        let old = cfg.settings.clone();
        cfg.settings = settings.clone();
        Ok((
            old.auto_start != settings.auto_start,
            old.log_retention_days != settings.log_retention_days,
            settings.clone(),
        ))
    })?;

    if auto_start_changed {
        config::sync_autostart(&app, saved.auto_start);
    }
    if retention_changed {
        logging::cleanup_old_logs(&state.runs_dir(), saved.log_retention_days);
    }
    Ok(saved)
}

/// 记住上次打开的模块；空串按 None 处理
#[tauri::command]
pub fn set_last_module(state: State<'_, AppState>, module_id: String) -> Result<(), ApiError> {
    let normalized = if module_id.trim().is_empty() {
        None
    } else {
        Some(module_id.trim().to_string())
    };
    update_app_config(&state, |cfg| {
        cfg.last_module = normalized.clone();
        Ok(())
    })
}

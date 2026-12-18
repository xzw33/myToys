use super::update_config;
use crate::core::{config, logging};
use crate::error::ApiError;
use crate::model::AppSettings;
use crate::state::AppState;
use tauri::{AppHandle, State};

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, ApiError> {
    Ok(state.lock_config().settings.clone())
}

#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    mut settings: AppSettings,
) -> Result<AppSettings, ApiError> {
    // 合法性兜底
    settings.log_retention_days = settings.log_retention_days.clamp(1, 365);
    if !matches!(settings.theme.as_str(), "light" | "dark" | "auto") {
        settings.theme = "auto".to_string();
    }

    let (auto_start_changed, retention_changed, saved) = update_config(&state, |cfg| {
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

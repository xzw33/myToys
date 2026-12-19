use crate::app::commands::update_workbench_config;
use crate::error::ApiError;
use crate::modules::workbench::model::WorkbenchSettings;
use crate::state::AppState;
use tauri::State;

#[tauri::command]
pub fn get_workbench_settings(state: State<'_, AppState>) -> Result<WorkbenchSettings, ApiError> {
    Ok(state.lock_workbench().settings.clone())
}

#[tauri::command]
pub fn update_workbench_settings(
    state: State<'_, AppState>,
    settings: WorkbenchSettings,
) -> Result<WorkbenchSettings, ApiError> {
    update_workbench_config(&state, |cfg| {
        cfg.settings = settings.clone();
        Ok(settings)
    })
}

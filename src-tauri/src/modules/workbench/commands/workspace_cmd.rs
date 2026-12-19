use crate::app::commands::{normalize_opt_string, refresh_integrations, update_workbench_config};
use crate::modules::workbench::runner::now_ms;
use crate::modules::workbench::validate;
use crate::error::ApiError;
use crate::modules::workbench::model::*;
use crate::state::AppState;
use tauri::{AppHandle, State};

fn find_workspace<'a>(config: &'a mut WorkbenchConfig, id: &str) -> Result<&'a mut Workspace, ApiError> {
    config
        .workspaces
        .iter_mut()
        .find(|w| w.id == id)
        .ok_or_else(|| ApiError::new("WORKSPACE_NOT_FOUND", "工作区已被删除"))
}

#[tauri::command]
pub fn get_workbench_config(state: State<'_, AppState>) -> Result<GetConfigResult, ApiError> {
    let config = state.lock_workbench().clone();
    let reset_notice = state
        .startup
        .workbench_reset_notice
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    Ok(GetConfigResult { config, reset_notice })
}

#[tauri::command]
pub fn list_workspaces(state: State<'_, AppState>) -> Result<Vec<Workspace>, ApiError> {
    Ok(state.lock_workbench().workspaces.clone())
}

#[tauri::command]
pub fn save_workspace(
    app: AppHandle,
    state: State<'_, AppState>,
    mut workspace: Workspace,
) -> Result<Workspace, ApiError> {
    if workspace.id.trim().is_empty() {
        return Err(ApiError::new("INVALID_ARGUMENT", "工作区 id 不能为空"));
    }
    let name = workspace.name.trim().to_string();
    if name.is_empty() {
        return Err(ApiError::new("INVALID_ARGUMENT", "工作区名称不能为空"));
    }
    workspace.name = name;
    workspace.hotkey = normalize_opt_string(workspace.hotkey.take());
    let now = now_ms();
    let mut hotkey_changed = false;
    let mut tray_changed = false;

    let saved = update_workbench_config(&state, |cfg| {
        if let Some(existing) = cfg.workspaces.iter_mut().find(|w| w.id == workspace.id) {
            // 更新时只取 name / icon / color / hotkey，已有 actions 保持不变
            let old_hotkey = existing.hotkey.clone();
            let old_name = existing.name.clone();
            existing.name = workspace.name.clone();
            existing.icon = workspace.icon.clone();
            existing.color = workspace.color.clone();
            existing.hotkey = workspace.hotkey.clone();
            existing.updated_at = now;
            hotkey_changed = old_hotkey != existing.hotkey;
            tray_changed = old_name != existing.name;
            Ok(existing.clone())
        } else {
            let mut ws = workspace.clone();
            ws.created_at = now;
            ws.updated_at = now;
            hotkey_changed = ws.hotkey.is_some();
            tray_changed = true;
            cfg.workspaces.push(ws.clone());
            Ok(ws)
        }
    })?;

    refresh_integrations(&app, &state, hotkey_changed, tray_changed);
    Ok(saved)
}

#[tauri::command]
pub fn delete_workspace(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<(), ApiError> {
    update_workbench_config(&state, |cfg| {
        let pos = cfg
            .workspaces
            .iter()
            .position(|w| w.id == id)
            .ok_or_else(|| ApiError::new("WORKSPACE_NOT_FOUND", "工作区已被删除"))?;
        cfg.workspaces.remove(pos);
        if cfg.settings.last_workspace_id.as_deref() == Some(id.as_str()) {
            cfg.settings.last_workspace_id = None;
        }
        Ok(())
    })?;
    refresh_integrations(&app, &state, true, true);
    Ok(())
}

#[tauri::command]
pub fn duplicate_workspace(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<Workspace, ApiError> {
    let now = now_ms();
    let created = update_workbench_config(&state, |cfg| crate::modules::workbench::ops::duplicate_workspace(cfg, &id, now))?;
    refresh_integrations(&app, &state, false, true);
    Ok(created)
}

#[tauri::command]
pub fn add_action(
    state: State<'_, AppState>,
    workspace_id: String,
    action: WorkspaceAction,
    index: Option<usize>,
) -> Result<Workspace, ApiError> {
    if action.id.trim().is_empty() {
        return Err(ApiError::new("INVALID_ARGUMENT", "动作 id 不能为空"));
    }
    update_workbench_config(&state, |cfg| {
        if cfg
            .workspaces
            .iter()
            .flat_map(|w| w.actions.iter())
            .any(|a| a.id == action.id)
        {
            return Err(ApiError::new("INVALID_ARGUMENT", "动作 id 已存在"));
        }
        let now = now_ms();
        let ws = find_workspace(cfg, &workspace_id)?;
        match index {
            Some(i) => {
                let pos = i.min(ws.actions.len());
                ws.actions.insert(pos, action.clone());
            }
            None => ws.actions.push(action.clone()),
        }
        ws.updated_at = now;
        Ok(ws.clone())
    })
}

#[tauri::command]
pub fn update_action(
    state: State<'_, AppState>,
    workspace_id: String,
    action: WorkspaceAction,
) -> Result<Workspace, ApiError> {
    update_workbench_config(&state, |cfg| {
        let now = now_ms();
        let ws = find_workspace(cfg, &workspace_id)?;
        let pos = ws
            .actions
            .iter()
            .position(|a| a.id == action.id)
            .ok_or_else(|| ApiError::new("ACTION_NOT_FOUND", "动作不存在"))?;
        ws.actions[pos] = action.clone();
        ws.updated_at = now;
        Ok(ws.clone())
    })
}

#[tauri::command]
pub fn delete_action(
    state: State<'_, AppState>,
    workspace_id: String,
    action_id: String,
) -> Result<Workspace, ApiError> {
    update_workbench_config(&state, |cfg| {
        let now = now_ms();
        let ws = find_workspace(cfg, &workspace_id)?;
        let pos = ws
            .actions
            .iter()
            .position(|a| a.id == action_id)
            .ok_or_else(|| ApiError::new("ACTION_NOT_FOUND", "动作不存在"))?;
        ws.actions.remove(pos);
        ws.updated_at = now;
        Ok(ws.clone())
    })
}

#[tauri::command]
pub fn reorder_actions(
    state: State<'_, AppState>,
    workspace_id: String,
    ordered_ids: Vec<String>,
) -> Result<Workspace, ApiError> {
    update_workbench_config(&state, |cfg| {
        let now = now_ms();
        let ws = find_workspace(cfg, &workspace_id)?;
        crate::modules::workbench::ops::reorder_actions(ws, &ordered_ids)?;
        ws.updated_at = now;
        Ok(ws.clone())
    })
}

#[tauri::command]
pub fn set_action_enabled(
    state: State<'_, AppState>,
    workspace_id: String,
    action_id: String,
    enabled: bool,
) -> Result<Workspace, ApiError> {
    update_workbench_config(&state, |cfg| {
        let now = now_ms();
        let ws = find_workspace(cfg, &workspace_id)?;
        let action = ws
            .actions
            .iter_mut()
            .find(|a| a.id == action_id)
            .ok_or_else(|| ApiError::new("ACTION_NOT_FOUND", "动作不存在"))?;
        action.enabled = enabled;
        ws.updated_at = now;
        Ok(ws.clone())
    })
}

#[tauri::command]
pub fn validate_workspace(
    state: State<'_, AppState>,
    workspace_id: String,
) -> Result<Vec<ActionValidation>, ApiError> {
    let cfg = state.lock_workbench();
    let ws = cfg
        .workspaces
        .iter()
        .find(|w| w.id == workspace_id)
        .ok_or_else(|| ApiError::new("WORKSPACE_NOT_FOUND", "工作区已被删除"))?;
    Ok(validate::validate_workspace(ws))
}
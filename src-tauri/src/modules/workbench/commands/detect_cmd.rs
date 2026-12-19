use crate::modules::workbench::{detector, focus, paths};
use crate::error::ApiError;
use crate::modules::workbench::model::*;
use crate::state::AppState;
use tauri::State;

#[tauri::command]
pub async fn detect_action_state(
    state: State<'_, AppState>,
    workspace_id: String,
    action_id: String,
) -> Result<DetectResult, ApiError> {
    let action = {
        let cfg = state.lock_workbench();
        let ws = cfg
            .workspaces
            .iter()
            .find(|w| w.id == workspace_id)
            .ok_or_else(|| ApiError::new("WORKSPACE_NOT_FOUND", "工作区已被删除"))?;
        ws.actions
            .iter()
            .find(|a| a.id == action_id)
            .cloned()
            .ok_or_else(|| ApiError::new("ACTION_NOT_FOUND", "动作不存在"))?
    };

    if action.action_type != "app" {
        return Ok(DetectResult::NotApplicable { reason: "该类型不做进程检测".into() });
    }

    let raw_exe = action.exe_path.as_deref().unwrap_or("").trim().to_string();
    let exe = paths::expand_env(&raw_exe);
    if exe.is_empty() || !paths::exists(&exe) {
        return Ok(DetectResult::Invalid {
            code: "EXE_NOT_FOUND".into(),
            message: "可执行文件不存在，请重新选择".into(),
        });
    }

    let mut candidates: Vec<String> = Vec::new();
    if let Some(pn) = action.process_name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        candidates.push(pn.to_string());
    }
    if let Some(stem) = paths::file_stem(&exe) {
        if !candidates.iter().any(|c| c.eq_ignore_ascii_case(&stem)) {
            candidates.push(stem);
        }
    }
    let exe2 = exe.clone();
    let found = tokio::task::spawn_blocking(move || {
        let info = detector::find_process(&candidates, Some(&exe2));
        let window = info.as_ref().and_then(|i| focus::find_main_window(i.pid));
        (info, window)
    })
    .await
    .map_err(|e| ApiError::with_source("INVALID_ARGUMENT", "进程检测失败", e))?;

    match found {
        (None, _) => Ok(DetectResult::NotRunning),
        (Some(info), window) => Ok(DetectResult::Running {
            pid: info.pid,
            window_title: window.as_ref().map(|w| w.title.clone()),
            has_window: window.is_some(),
        }),
    }
}

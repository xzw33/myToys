use crate::modules::workbench::executor::AppExecutor;
use crate::modules::workbench::ids;
use crate::modules::workbench::logging::{self, ActionLogLine, RunLogLine};
use crate::modules::workbench::runner::{self, now_ms, Executor, RunEmitter, RunParams};
use crate::error::ApiError;
use crate::modules::workbench::model::*;
use crate::state::{AppState, RunHandle};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager};

struct TauriEmitter {
    app: AppHandle,
    runs_dir: PathBuf,
    workspace_id: String,
    workspace_name: String,
    run_id: String,
}

impl RunEmitter for TauriEmitter {
    fn started(&self, accepted: &RunAccepted) {
        let _ = self.app.emit("workbench://run/started", accepted);
    }

    fn action(&self, action: &WorkspaceAction, _index: usize, payload: &RunActionPayload) {
        let _ = self.app.emit("workbench://run/action", payload);

        if let Some(state) = self.app.try_state::<AppState>() {
            let active = state.lock_active();
            if let Some(handle) = active.as_ref() {
                if handle.run_id == self.run_id {
                    handle.upsert_status(&payload.action_id, &payload.status, payload.message.clone());
                }
            }
        }

        let terminal = matches!(
            payload.status.as_str(),
            "success" | "focused" | "skipped" | "failed" | "cancelled"
        );
        if terminal {
            let line = ActionLogLine {
                ts: now_ms(),
                run_id: self.run_id.clone(),
                workspace_id: self.workspace_id.clone(),
                action_id: payload.action_id.clone(),
                action_name: action.name.clone(),
                action_type: action.action_type.clone(),
                status: payload.status.clone(),
                reason: payload.reason.clone(),
                elapsed_ms: payload.elapsed_ms,
                pid: payload.pid,
                message: payload.message.clone(),
            };
            logging::append_action(&self.runs_dir, &line);
        }
    }

    fn finished(&self, summary: &RunSummary) {
        let _ = self.app.emit("workbench://run/finished", summary);
        let line = RunLogLine {
            ts: now_ms(),
            run_id: summary.run_id.clone(),
            workspace_id: summary.workspace_id.clone(),
            kind: "run".into(),
            status: "finished".into(),
            total: summary.total,
            succeeded: summary.succeeded,
            failed: summary.failed,
            skipped: summary.skipped,
            cancelled: summary.cancelled,
            is_cancelled: summary.is_cancelled,
            duration_ms: (summary.finished_at - summary.started_at).max(0) as u64,
        };
        logging::append_run(&self.runs_dir, &line);

        if let Some(state) = self.app.try_state::<AppState>() {
            let mut active = state.lock_active();
            if active.as_ref().map(|h| h.run_id == self.run_id).unwrap_or(false) {
                *active = None;
            }
        }
        crate::app::tray::notify_run_finished(&self.app, &self.workspace_name, summary.succeeded, summary.failed);
    }
}

/// 发起一次运行：立即返回 RunAccepted，执行过程在后台任务中进行
pub fn run_workspace_with_app(app: AppHandle, workspace_id: String) -> Result<RunAccepted, ApiError> {
    let state = app.state::<AppState>();
    let (workspace, continue_on_error) = {
        let cfg = state.lock_workbench();
        let ws = cfg
            .workspaces
            .iter()
            .find(|w| w.id == workspace_id)
            .cloned()
            .ok_or_else(|| ApiError::new("WORKSPACE_NOT_FOUND", "工作区已被删除"))?;
        (ws, cfg.settings.continue_on_error)
    };

    let run_id = ids::new_run_id();
    let started_at = now_ms();
    let total = workspace.actions.len() as u32;
    let cancelled = Arc::new(AtomicBool::new(false));

    {
        let mut active = state.lock_active();
        if active.is_some() {
            return Err(ApiError::new("RUN_IN_PROGRESS", "已有工作区正在执行中"));
        }
        *active = Some(RunHandle {
            run_id: run_id.clone(),
            workspace_id: workspace_id.clone(),
            cancelled: cancelled.clone(),
            started_at,
            total,
            statuses: Mutex::new(Vec::new()),
        });
    }

    let accepted = RunAccepted {
        run_id: run_id.clone(),
        workspace_id: workspace_id.clone(),
        total,
        started_at,
    };

    let runs_dir = state.runs_dir();
    let emitter: Arc<dyn RunEmitter> = Arc::new(TauriEmitter {
        app: app.clone(),
        runs_dir,
        workspace_id: workspace_id.clone(),
        workspace_name: workspace.name.clone(),
        run_id: run_id.clone(),
    });
    let executor: Arc<dyn Executor> = Arc::new(AppExecutor::new(app.clone()));
    let params = RunParams {
        run_id,
        workspace_id,
        workspace_name: workspace.name.clone(),
        actions: workspace.actions,
        continue_on_error,
        cancelled,
        started_at,
    };
    tauri::async_runtime::spawn(async move {
        runner::run_sequence(params, executor, emitter, Some(app.clone())).await;
    });

    Ok(accepted)
}

#[tauri::command]
pub fn run_workspace(app: AppHandle, workspace_id: String) -> Result<RunAccepted, ApiError> {
    run_workspace_with_app(app, workspace_id)
}

#[tauri::command]
pub fn cancel_run(app: AppHandle, run_id: String) -> Result<(), ApiError> {
    let state = app.state::<AppState>();
    let active = state.lock_active();
    match active.as_ref() {
        Some(handle) if handle.run_id == run_id => {
            handle.cancelled.store(true, Ordering::SeqCst);
            Ok(())
        }
        _ => Err(ApiError::new("RUN_NOT_FOUND", "运行不存在或已结束")),
    }
}

#[tauri::command]
pub fn get_active_runs(app: AppHandle) -> Result<Vec<RunSnapshot>, ApiError> {
    let state = app.state::<AppState>();
    let active = state.lock_active();
    Ok(active.as_ref().map(|h| vec![h.snapshot()]).unwrap_or_default())
}

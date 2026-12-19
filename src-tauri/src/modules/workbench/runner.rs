use crate::modules::workbench::validate;
use crate::modules::workbench::model::{
    RunAccepted, RunActionPayload, RunSummary, WorkspaceAction,
};
use async_trait::async_trait;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::mpsc;

pub const OBSERVE_TIMEOUT: Duration = Duration::from_millis(1500);
const TICK: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Success,
    Focused,
    Skipped,
    Failed,
    Cancelled,
}

impl Status {
    pub fn as_str(&self) -> &'static str {
        match self {
            Status::Success => "success",
            Status::Focused => "focused",
            Status::Skipped => "skipped",
            Status::Failed => "failed",
            Status::Cancelled => "cancelled",
        }
    }
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn elapsed_ms(started: Instant) -> u64 {
    started.elapsed().as_millis() as u64
}

pub type ObserveFuture = Pin<Box<dyn Future<Output = Option<ActionOutcome>> + Send>>;

/// 单个动作执行结果
pub struct ActionOutcome {
    pub status: Status,
    pub reason: Option<String>,
    pub message: Option<String>,
    pub pid: Option<u32>,
    pub elapsed_ms: u64,
    /// 早退观察：若进程在 1.5s 内异常退出，返回 Some(failed outcome)
    pub observation: Option<ObserveFuture>,
}

impl ActionOutcome {
    pub fn success(pid: Option<u32>, message: Option<String>, elapsed_ms: u64) -> Self {
        Self { status: Status::Success, reason: None, message, pid, elapsed_ms, observation: None }
    }
    pub fn focused(pid: u32, message: Option<String>, elapsed_ms: u64) -> Self {
        Self { status: Status::Focused, reason: None, message, pid: Some(pid), elapsed_ms, observation: None }
    }
    pub fn failed(message: impl Into<String>, elapsed_ms: u64) -> Self {
        Self { status: Status::Failed, reason: None, message: Some(message.into()), pid: None, elapsed_ms, observation: None }
    }
    pub fn skipped(reason: &str, message: Option<String>) -> Self {
        Self { status: Status::Skipped, reason: Some(reason.to_string()), message, pid: None, elapsed_ms: 0, observation: None }
    }
    pub fn cancelled(elapsed_ms: u64) -> Self {
        Self { status: Status::Cancelled, reason: Some("userCancel".into()), message: None, pid: None, elapsed_ms, observation: None }
    }
}

#[derive(Clone)]
pub struct ExecContext {
    pub run_id: String,
    pub workspace_id: String,
    pub app: Option<tauri::AppHandle>,
}

#[async_trait]
pub trait Executor: Send + Sync {
    async fn execute(&self, action: &WorkspaceAction, cancel: Arc<AtomicBool>, ctx: ExecContext) -> ActionOutcome;
}

pub trait RunEmitter: Send + Sync {
    fn started(&self, accepted: &RunAccepted);
    fn action(&self, action: &WorkspaceAction, index: usize, payload: &RunActionPayload);
    fn finished(&self, summary: &RunSummary);
}

pub struct RunParams {
    pub run_id: String,
    pub workspace_id: String,
    pub workspace_name: String,
    pub actions: Vec<WorkspaceAction>,
    pub continue_on_error: bool,
    pub cancelled: Arc<AtomicBool>,
    pub started_at: i64,
}

#[allow(clippy::too_many_arguments)]
fn make_payload(
    run_id: &str,
    index: usize,
    action: &WorkspaceAction,
    status: &str,
    reason: Option<&str>,
    message: Option<String>,
    pid: Option<u32>,
    elapsed_ms: u64,
) -> RunActionPayload {
    RunActionPayload {
        run_id: run_id.to_string(),
        action_id: action.id.clone(),
        action_name: action.name.clone(),
        action_type: action.action_type.clone(),
        index,
        status: status.to_string(),
        reason: reason.map(|s| s.to_string()),
        message,
        pid,
        elapsed_ms,
    }
}

fn is_terminal(status: &str) -> bool {
    matches!(status, "success" | "focused" | "skipped" | "failed" | "cancelled")
}

struct LateCtx<'a> {
    emitter: &'a Arc<dyn RunEmitter>,
    actions: &'a [WorkspaceAction],
    run_id: &'a str,
    terminal: &'a mut Vec<Option<RunActionPayload>>,
}

impl LateCtx<'_> {
    fn drain(&mut self, rx: &mut mpsc::UnboundedReceiver<(usize, Option<ActionOutcome>)>, pending: &mut usize) {
        while let Ok((index, result)) = rx.try_recv() {
            *pending = pending.saturating_sub(1);
            if let Some(late) = result {
                self.apply(index, late);
            }
        }
    }

    fn apply(&mut self, index: usize, late: ActionOutcome) {
        if index >= self.actions.len() {
            return;
        }
        let action = &self.actions[index];
        let payload = make_payload(
            self.run_id,
            index,
            action,
            late.status.as_str(),
            late.reason.as_deref(),
            late.message.clone(),
            late.pid,
            late.elapsed_ms,
        );
        self.terminal[index] = Some(payload.clone());
        self.emitter.action(action, index, &payload);
    }
}

/// 顺序执行状态机。不直接依赖 Win32，便于用 MockExecutor 单测。
#[allow(clippy::needless_range_loop)]
pub async fn run_sequence(
    params: RunParams,
    executor: Arc<dyn Executor>,
    emitter: Arc<dyn RunEmitter>,
    app: Option<tauri::AppHandle>,
) {
    let RunParams { run_id, workspace_id, workspace_name: _, actions, continue_on_error, cancelled, started_at } = params;
    let total = actions.len() as u32;
    let accepted = RunAccepted {
        run_id: run_id.clone(),
        workspace_id: workspace_id.clone(),
        total,
        started_at,
    };
    emitter.started(&accepted);

    let ctx = ExecContext { run_id: run_id.clone(), workspace_id, app };
    let mut terminal: Vec<Option<RunActionPayload>> = vec![None; actions.len()];
    let mut is_cancelled = false;

    let (late_tx, mut late_rx) = mpsc::unbounded_channel::<(usize, Option<ActionOutcome>)>();
    let mut pending_obs: usize = 0;

    let mut late_ctx = LateCtx { emitter: &emitter, actions: &actions, run_id: &run_id, terminal: &mut terminal };

    let mut index = 0;
    'run: while index < actions.len() {
        // 取消检查
        if cancelled.load(Ordering::SeqCst) {
            is_cancelled = true;
            for j in index..actions.len() {
                let p = make_payload(&run_id, j, &actions[j], "cancelled", Some("userCancel"), None, None, 0);
                late_ctx.terminal[j] = Some(p.clone());
                emitter.action(&actions[j], j, &p);
            }
            break 'run;
        }

        let action = &actions[index];

        // 禁用项：不等待，直接跳过
        if !action.enabled {
            let p = make_payload(&run_id, index, action, "skipped", Some("disabled"), None, None, 0);
            late_ctx.terminal[index] = Some(p.clone());
            emitter.action(action, index, &p);
            index += 1;
            continue;
        }

        // 未知类型
        if !validate::is_valid_type(&action.action_type) {
            let p = make_payload(
                &run_id,
                index,
                action,
                "skipped",
                Some("unknownType"),
                Some("未知类型，已跳过".to_string()),
                None,
                0,
            );
            late_ctx.terminal[index] = Some(p.clone());
            emitter.action(action, index, &p);
            index += 1;
            continue;
        }

        // waiting + 分段延迟
        let p = make_payload(&run_id, index, action, "waiting", None, None, None, 0);
        emitter.action(action, index, &p);

        let mut cancelled_in_delay = false;
        let delay_end = Instant::now() + Duration::from_millis(action.delay_before_ms);
        loop {
            late_ctx.drain(&mut late_rx, &mut pending_obs);
            if cancelled.load(Ordering::SeqCst) {
                cancelled_in_delay = true;
                break;
            }
            let now = Instant::now();
            if now >= delay_end {
                break;
            }
            let step = (delay_end - now).min(TICK);
            tokio::time::sleep(step).await;
        }
        if cancelled_in_delay {
            is_cancelled = true;
            for j in index..actions.len() {
                let p = make_payload(&run_id, j, &actions[j], "cancelled", Some("userCancel"), None, None, 0);
                late_ctx.terminal[j] = Some(p.clone());
                emitter.action(&actions[j], j, &p);
            }
            break 'run;
        }

        // running
        let p = make_payload(&run_id, index, action, "running", None, None, None, 0);
        emitter.action(action, index, &p);

        let started = Instant::now();
        let outcome = executor.execute(action, cancelled.clone(), ctx.clone()).await;
        let elapsed = if outcome.elapsed_ms > 0 { outcome.elapsed_ms } else { elapsed_ms(started) };
        let p = make_payload(
            &run_id,
            index,
            action,
            outcome.status.as_str(),
            outcome.reason.as_deref(),
            outcome.message.clone(),
            outcome.pid,
            elapsed,
        );
        late_ctx.terminal[index] = Some(p.clone());
        emitter.action(action, index, &p);

        if outcome.status == Status::Cancelled {
            is_cancelled = true;
            for j in (index + 1)..actions.len() {
                let p = make_payload(&run_id, j, &actions[j], "cancelled", Some("userCancel"), None, None, 0);
                late_ctx.terminal[j] = Some(p.clone());
                emitter.action(&actions[j], j, &p);
            }
            break 'run;
        }

        if outcome.status == Status::Success {
            if let Some(observation) = outcome.observation {
                pending_obs += 1;
                let tx = late_tx.clone();
                tokio::spawn(async move {
                    let result = tokio::time::timeout(OBSERVE_TIMEOUT, observation)
                        .await
                        .unwrap_or_default();
                    let _ = tx.send((index, result));
                });
            }
        }

        late_ctx.drain(&mut late_rx, &mut pending_obs);

        if outcome.status == Status::Failed && !continue_on_error {
            for j in (index + 1)..actions.len() {
                let p = make_payload(&run_id, j, &actions[j], "skipped", Some("afterError"), None, None, 0);
                late_ctx.terminal[j] = Some(p.clone());
                emitter.action(&actions[j], j, &p);
            }
            break 'run;
        }

        index += 1;
    }

    // 等待未决的早退观察结束（最多 1.5s）
    if pending_obs > 0 {
        let deadline = Instant::now() + OBSERVE_TIMEOUT;
        while pending_obs > 0 {
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            match tokio::time::timeout(deadline - now, late_rx.recv()).await {
                Ok(Some((idx, result))) => {
                    pending_obs = pending_obs.saturating_sub(1);
                    if let Some(late) = result {
                        late_ctx.apply(idx, late);
                    }
                }
                _ => break,
            }
        }
    }

    // 汇总计数：total = succeeded + failed + skipped + cancelled
    let mut succeeded = 0u32;
    let mut failed = 0u32;
    let mut skipped = 0u32;
    let mut cancelled_count = 0u32;
    for (i, _) in actions.iter().enumerate() {
        let status = late_ctx.terminal[i].as_ref().map(|p| p.status.as_str()).unwrap_or("skipped");
        if !is_terminal(status) {
            skipped += 1;
        } else {
            match status {
                "success" | "focused" => succeeded += 1,
                "failed" => failed += 1,
                "skipped" => skipped += 1,
                "cancelled" => cancelled_count += 1,
                _ => skipped += 1,
            }
        }
    }

    let finished_at = now_ms();
    let summary = RunSummary {
        run_id,
        workspace_id: String::new(),
        started_at,
        finished_at,
        total,
        succeeded,
        failed,
        skipped,
        cancelled: cancelled_count,
        is_cancelled,
    };
    // workspace_id 在 ctx 中被移走前保存过；重新取回
    let summary = RunSummary { workspace_id: ctx.workspace_id.clone(), ..summary };
    emitter.finished(&summary);
}

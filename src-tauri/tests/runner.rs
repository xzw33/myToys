use async_trait::async_trait;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use mytoys_lib::modules::workbench::runner::{
    now_ms, run_sequence, ActionOutcome, ExecContext, Executor, RunEmitter, RunParams,
};
use mytoys_lib::modules::workbench::model::{RunAccepted, RunActionPayload, RunSummary, WorkspaceAction};

#[derive(Clone)]
enum MockBehavior {
    Success,
    Failed,
    Cancelled,
    LateFailure(u64),
}

struct MockExecutor {
    behaviors: HashMap<String, MockBehavior>,
    executed: Arc<Mutex<Vec<String>>>,
}

#[async_trait]
impl Executor for MockExecutor {
    async fn execute(&self, action: &WorkspaceAction, _cancel: Arc<AtomicBool>, _ctx: ExecContext) -> ActionOutcome {
        let id = action.id.clone();
        self.executed.lock().unwrap().push(id.clone());
        match self.behaviors.get(&id).cloned().unwrap_or(MockBehavior::Success) {
            MockBehavior::Success => ActionOutcome::success(Some(100), None, 1),
            MockBehavior::Failed => ActionOutcome::failed("模拟失败", 1),
            MockBehavior::Cancelled => ActionOutcome::cancelled(1),
            MockBehavior::LateFailure(ms) => {
                let obs = Box::pin(async move {
                    tokio::time::sleep(Duration::from_millis(ms)).await;
                    Some(ActionOutcome::failed("进程启动后异常退出，exit code = 3", 0))
                });
                let mut outcome = ActionOutcome::success(Some(42), None, 1);
                outcome.observation = Some(obs);
                outcome
            }
        }
    }
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
enum Ev {
    Started(RunAccepted),
    Action(RunActionPayload),
    Finished(RunSummary),
}

#[derive(Clone, Default)]
struct Collector {
    events: Arc<Mutex<Vec<Ev>>>,
}

impl RunEmitter for Collector {
    fn started(&self, accepted: &RunAccepted) {
        self.events.lock().unwrap().push(Ev::Started(accepted.clone()));
    }
    fn action(&self, _action: &WorkspaceAction, _index: usize, payload: &RunActionPayload) {
        self.events.lock().unwrap().push(Ev::Action(payload.clone()));
    }
    fn finished(&self, summary: &RunSummary) {
        self.events.lock().unwrap().push(Ev::Finished(summary.clone()));
    }
}

impl Collector {
    fn terminal(&self, action_id: &str) -> RunActionPayload {
        let events = self.events.lock().unwrap();
        events
            .iter()
            .rev()
            .find_map(|e| match e {
                Ev::Action(p) if p.action_id == action_id && is_terminal(&p.status) => Some(p.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("action {action_id} 没有终态事件"))
    }

    fn summary(&self) -> RunSummary {
        let events = self.events.lock().unwrap();
        match events.last() {
            Some(Ev::Finished(s)) => s.clone(),
            _ => panic!("最后一个事件不是 Finished"),
        }
    }

    fn actions_for(&self, action_id: &str) -> Vec<RunActionPayload> {
        let events = self.events.lock().unwrap();
        events
            .iter()
            .filter_map(|e| match e {
                Ev::Action(p) if p.action_id == action_id => Some(p.clone()),
                _ => None,
            })
            .collect()
    }

    fn finished_count(&self) -> usize {
        self.events.lock().unwrap().iter().filter(|e| matches!(e, Ev::Finished(_))).count()
    }
}

fn is_terminal(status: &str) -> bool {
    matches!(status, "success" | "focused" | "skipped" | "failed" | "cancelled")
}

fn make_action(id: &str, enabled: bool, delay: u64) -> WorkspaceAction {
    WorkspaceAction {
        id: id.into(),
        name: format!("动作 {id}"),
        action_type: "url".into(),
        enabled,
        note: None,
        exe_path: None,
        args: None,
        working_dir: None,
        run_as_admin: None,
        window_state: None,
        process_name: None,
        target: Some("https://example.com".into()),
        script_content: None,
        script_timeout_ms: None,
        delay_before_ms: delay,
        single_instance: "focus".into(),
        extra: Default::default(),
    }
}

fn assert_counts(summary: &RunSummary) {
    assert_eq!(
        summary.total,
        summary.succeeded + summary.failed + summary.skipped + summary.cancelled,
        "total 必须等于各计数之和: {summary:?}"
    );
}

async fn run_scripted(
    actions: Vec<WorkspaceAction>,
    behaviors: Vec<(&str, MockBehavior)>,
    continue_on_error: bool,
    cancelled: Arc<AtomicBool>,
) -> (Collector, Arc<Mutex<Vec<String>>>) {
    let collector = Collector::default();
    let executed = Arc::new(Mutex::new(Vec::new()));
    let executor = Arc::new(MockExecutor {
        behaviors: behaviors.into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
        executed: executed.clone(),
    });
    let params = RunParams {
        run_id: "r_test".into(),
        workspace_id: "ws_test".into(),
        workspace_name: "测试工作区".into(),
        actions,
        continue_on_error,
        cancelled,
        started_at: now_ms(),
    };
    run_sequence(params, executor, Arc::new(collector.clone()), None).await;
    (collector, executed)
}

#[tokio::test]
async fn runs_in_order_disabled_skipped_without_waiting() {
    let actions = vec![
        make_action("a1", true, 0),
        make_action("a2", false, 60_000),
        make_action("a3", true, 0),
    ];
    let started = Instant::now();
    let (collector, executed) = run_scripted(actions, vec![], true, Arc::new(AtomicBool::new(false))).await;
    assert!(started.elapsed() < Duration::from_secs(2), "禁用项不应占用延迟时间");

    assert_eq!(*executed.lock().unwrap(), vec!["a1", "a3"]);
    assert_eq!(collector.terminal("a1").status, "success");
    let a2 = collector.terminal("a2");
    assert_eq!(a2.status, "skipped");
    assert_eq!(a2.reason.as_deref(), Some("disabled"));
    assert_eq!(collector.terminal("a3").status, "success");

    let summary = collector.summary();
    assert_eq!(summary.workspace_id, "ws_test");
    assert_eq!((summary.total, summary.succeeded, summary.failed, summary.skipped, summary.cancelled), (3, 2, 0, 1, 0));
    assert!(!summary.is_cancelled);
    assert_counts(&summary);
    assert_eq!(collector.finished_count(), 1);

    // 事件顺序：started 在最前
    let events = collector.events.lock().unwrap();
    assert!(matches!(events.first(), Some(Ev::Started(_))));
}

#[tokio::test]
async fn unknown_type_is_skipped() {
    let mut a = make_action("a1", true, 0);
    a.action_type = "mystery".into();
    let actions = vec![a, make_action("a2", true, 0)];
    let (collector, executed) = run_scripted(actions, vec![], true, Arc::new(AtomicBool::new(false))).await;
    assert_eq!(*executed.lock().unwrap(), vec!["a2"]);
    let a1 = collector.terminal("a1");
    assert_eq!(a1.status, "skipped");
    assert_eq!(a1.reason.as_deref(), Some("unknownType"));
    let summary = collector.summary();
    assert_eq!((summary.total, summary.succeeded, summary.skipped), (2, 1, 1));
    assert_counts(&summary);
}

#[tokio::test]
async fn cancel_before_start_cancels_all() {
    let actions = vec![make_action("a1", true, 0), make_action("a2", true, 0)];
    let (collector, executed) = run_scripted(actions, vec![], true, Arc::new(AtomicBool::new(true))).await;
    assert!(executed.lock().unwrap().is_empty());
    for id in ["a1", "a2"] {
        let p = collector.terminal(id);
        assert_eq!(p.status, "cancelled");
        assert_eq!(p.reason.as_deref(), Some("userCancel"));
    }
    let summary = collector.summary();
    assert_eq!((summary.total, summary.succeeded, summary.cancelled), (2, 0, 2));
    assert!(summary.is_cancelled);
    assert_counts(&summary);
}

#[tokio::test]
async fn cancel_during_delay_cancels_current_and_remaining() {
    let actions = vec![make_action("a1", true, 5_000), make_action("a2", true, 0)];
    let cancelled = Arc::new(AtomicBool::new(false));
    let flag = cancelled.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(150)).await;
        flag.store(true, Ordering::SeqCst);
    });
    let started = Instant::now();
    let (collector, executed) = run_scripted(actions, vec![], true, cancelled).await;
    assert!(started.elapsed() < Duration::from_secs(2), "取消应中断延迟等待");
    assert!(executed.lock().unwrap().is_empty());
    for id in ["a1", "a2"] {
        let p = collector.terminal(id);
        assert_eq!(p.status, "cancelled");
        assert_eq!(p.reason.as_deref(), Some("userCancel"));
    }
    let summary = collector.summary();
    assert_eq!((summary.total, summary.cancelled, summary.succeeded), (2, 2, 0));
    assert!(summary.is_cancelled);
    assert_counts(&summary);
}

#[tokio::test]
async fn fail_aborts_remaining_when_continue_on_error_false() {
    let actions = vec![make_action("a1", true, 0), make_action("a2", true, 0), make_action("a3", true, 0)];
    let (collector, executed) =
        run_scripted(actions, vec![("a1", MockBehavior::Failed)], false, Arc::new(AtomicBool::new(false))).await;
    assert_eq!(*executed.lock().unwrap(), vec!["a1"]);
    assert_eq!(collector.terminal("a1").status, "failed");
    for id in ["a2", "a3"] {
        let p = collector.terminal(id);
        assert_eq!(p.status, "skipped");
        assert_eq!(p.reason.as_deref(), Some("afterError"));
    }
    let summary = collector.summary();
    assert_eq!((summary.total, summary.failed, summary.skipped, summary.succeeded), (3, 1, 2, 0));
    assert_counts(&summary);
}

#[tokio::test]
async fn fail_continues_when_continue_on_error_true() {
    let actions = vec![make_action("a1", true, 0), make_action("a2", true, 0)];
    let (collector, executed) =
        run_scripted(actions, vec![("a1", MockBehavior::Failed)], true, Arc::new(AtomicBool::new(false))).await;
    assert_eq!(*executed.lock().unwrap(), vec!["a1", "a2"]);
    assert_eq!(collector.terminal("a2").status, "success");
    let summary = collector.summary();
    assert_eq!((summary.total, summary.failed, summary.succeeded), (2, 1, 1));
    assert_counts(&summary);
}

#[tokio::test]
async fn late_exit_observation_converts_success_to_failure() {
    let actions = vec![make_action("a1", true, 0), make_action("a2", true, 0)];
    let (collector, executed) = run_scripted(
        actions,
        vec![("a1", MockBehavior::LateFailure(200))],
        true,
        Arc::new(AtomicBool::new(false)),
    )
    .await;
    // 早退观察不阻塞后续动作
    assert_eq!(*executed.lock().unwrap(), vec!["a1", "a2"]);
    let a1 = collector.terminal("a1");
    assert_eq!(a1.status, "failed");
    assert!(a1.message.as_deref().unwrap_or("").contains("exit code = 3"));
    // a1 有两条终态：先 success 后被改为 failed
    let a1_terminal_count = collector
        .actions_for("a1")
        .iter()
        .filter(|p| is_terminal(&p.status))
        .count();
    assert_eq!(a1_terminal_count, 2);
    let summary = collector.summary();
    assert_eq!((summary.total, summary.succeeded, summary.failed), (2, 1, 1));
    assert_counts(&summary);
    // finished 一定在迟到的 failed 事件之后
    let events = collector.events.lock().unwrap();
    let last_failed_pos = events
        .iter()
        .rposition(|e| matches!(e, Ev::Action(p) if p.action_id == "a1" && p.status == "failed"))
        .unwrap();
    let finished_pos = events.iter().rposition(|e| matches!(e, Ev::Finished(_))).unwrap();
    assert!(last_failed_pos < finished_pos);
}

#[tokio::test]
async fn executor_cancelled_cancels_remaining() {
    let actions = vec![make_action("a1", true, 0), make_action("a2", true, 0), make_action("a3", true, 0)];
    let (collector, executed) = run_scripted(
        actions,
        vec![("a1", MockBehavior::Cancelled)],
        true,
        Arc::new(AtomicBool::new(false)),
    )
    .await;
    assert_eq!(*executed.lock().unwrap(), vec!["a1"]);
    for id in ["a1", "a2", "a3"] {
        let p = collector.terminal(id);
        assert_eq!(p.status, "cancelled");
        assert_eq!(p.reason.as_deref(), Some("userCancel"));
    }
    let summary = collector.summary();
    assert_eq!((summary.total, summary.cancelled), (3, 3));
    assert!(summary.is_cancelled);
    assert_counts(&summary);
}

#[tokio::test]
async fn running_action_delays_are_respected() {
    let actions = vec![make_action("a1", true, 120), make_action("a2", false, 0)];
    let started = Instant::now();
    let (collector, _) = run_scripted(actions, vec![("a1", MockBehavior::Success)], true, Arc::new(AtomicBool::new(false))).await;
    assert!(started.elapsed() >= Duration::from_millis(110));
    let statuses: Vec<String> = collector.actions_for("a1").iter().map(|p| p.status.clone()).collect();
    assert_eq!(statuses, vec!["waiting", "running", "success"]);
    // 事件 payload 应携带动作名称与类型快照
    let last = collector.actions_for("a1").pop().unwrap();
    assert_eq!(last.action_name, "动作 a1");
    assert_eq!(last.action_type, "url");
    let value = serde_json::to_value(&last).unwrap();
    assert_eq!(value["actionName"], "动作 a1");
    assert_eq!(value["type"], "url");
    assert!(value.get("action_name").is_none());
}

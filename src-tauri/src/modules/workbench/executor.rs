use crate::modules::workbench::{detector, focus, launcher, paths, runner, script, validate};
use crate::modules::workbench::runner::{elapsed_ms, ActionOutcome, ExecContext, Executor, Status, OBSERVE_TIMEOUT};
use crate::modules::workbench::model::WorkspaceAction;
use async_trait::async_trait;
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 真实执行器：按动作类型分派
pub struct AppExecutor {
    app: AppHandle,
}

impl AppExecutor {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

#[async_trait]
impl Executor for AppExecutor {
    async fn execute(&self, action: &WorkspaceAction, cancel: Arc<AtomicBool>, ctx: ExecContext) -> ActionOutcome {
        let started = Instant::now();
        match action.action_type.as_str() {
            "app" => run_app_action(action, started).await,
            "url" => run_url_action(&self.app, action, started),
            "folder" => run_folder_action(&self.app, action, started),
            "script" => script::run_script(action, &ctx.run_id, cancel, started).await,
            other => ActionOutcome::skipped("unknownType", Some(format!("未知类型：{other}"))),
        }
    }
}

async fn run_app_action(action: &WorkspaceAction, started: Instant) -> ActionOutcome {
    let raw_exe = action.exe_path.as_deref().unwrap_or("").trim().to_string();
    if raw_exe.is_empty() {
        return ActionOutcome::failed("可执行文件路径为空", elapsed_ms(started));
    }
    let exe = paths::expand_env(&raw_exe);
    if !paths::exists(&exe) {
        return ActionOutcome::failed(format!("可执行文件不存在：{exe}"), elapsed_ms(started));
    }

    // 工作目录：为空或不存在时回退到目标所在目录
    let mut message: Option<String> = None;
    let mut working_dir = action
        .working_dir
        .as_deref()
        .map(|s| paths::expand_env(s.trim()))
        .filter(|s| !s.is_empty());
    if let Some(wd) = &working_dir {
        if !paths::exists(wd) {
            message = Some(format!("工作目录不存在，已回退到目标所在目录：{wd}"));
            working_dir = None;
        }
    }
    if working_dir.is_none() {
        working_dir = paths::parent_dir(&exe).filter(|p| paths::exists(p));
    }

    // 候选进程名：processName（若填写）与 exe 文件名去扩展名
    let mut candidates: Vec<String> = Vec::new();
    if let Some(pn) = action.process_name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        candidates.push(pn.to_string());
    }
    if let Some(stem) = paths::file_stem(&exe) {
        if !candidates.iter().any(|c| c.eq_ignore_ascii_case(&stem)) {
            candidates.push(stem);
        }
    }

    // 单实例检测（仅 app 类型）；阻塞调用放入 spawn_blocking
    let cands = candidates.clone();
    let exe_for_detect = exe.clone();
    let detected = tokio::task::spawn_blocking(move || detector::find_process(&cands, Some(&exe_for_detect)))
        .await
        .ok()
        .flatten();

    let single = validate::normalize_single_instance(&action.single_instance);
    if let Some(proc_info) = detected {
        if single == "skip" {
            return ActionOutcome::skipped("alreadyRunning", Some("已在运行，按策略跳过".into()));
        }
        if single == "focus" {
            let pid = proc_info.pid;
            let focus_res = tokio::task::spawn_blocking(move || focus::focus_window(pid)).await;
            let focus_msg = match focus_res {
                Ok(Ok(())) => message.clone(),
                Ok(Err(e)) => Some(format!("窗口聚焦失败（{e}）")),
                Err(e) => Some(format!("窗口聚焦失败（{e}）")),
            };
            return ActionOutcome::focused(pid, focus_msg, elapsed_ms(started));
        }
    }

    let args: Vec<String> = action.args.clone().unwrap_or_default();
    let show_state = action.window_state.clone().unwrap_or_else(|| "normal".into());

    if paths::is_command_executable(&exe) {
        // 5a：可执行文件走 tokio::process::Command，参数数组，不拼命令行字符串
        let mut cmd = tokio::process::Command::new(&exe);
        cmd.args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW);
        if let Some(wd) = &working_dir {
            cmd.current_dir(wd);
        }
        match cmd.spawn() {
            Ok(mut child) => {
                let pid = child.id().unwrap_or(0);
                let observation: runner::ObserveFuture = Box::pin(async move {
                    match tokio::time::timeout(OBSERVE_TIMEOUT, child.wait()).await {
                        Ok(Ok(status)) => {
                            if !status.success() {
                                let code = status.code().unwrap_or(-1);
                                Some(ActionOutcome::failed(
                                    format!("进程启动后异常退出，exit code = {code}"),
                                    elapsed_ms(Instant::now()),
                                ))
                            } else {
                                None
                            }
                        }
                        _ => None,
                    }
                });
                // 应用 windowState（后台轮询至多 3s）
                if pid != 0 && (show_state == "minimized" || show_state == "maximized") {
                    let st = show_state.clone();
                    tokio::task::spawn_blocking(move || {
                        focus::wait_and_apply_window_state(pid, &st, Duration::from_secs(3))
                    });
                }
                ActionOutcome {
                    status: Status::Success,
                    reason: None,
                    message,
                    pid: if pid != 0 { Some(pid) } else { None },
                    elapsed_ms: elapsed_ms(started),
                    observation: Some(observation),
                }
            }
            Err(e) => {
                let raw = e.raw_os_error().unwrap_or(0) as u32;
                if raw == 740 {
                    ActionOutcome::failed("该程序需要管理员权限，V1 不支持自动提权", elapsed_ms(started))
                } else if raw == 5 && paths::is_windows_apps(&exe) {
                    ActionOutcome::failed(
                        "无法启动 Store 应用，请改用应用执行别名（如 %LOCALAPPDATA%\\Microsoft\\WindowsApps\\xxx.exe）",
                        elapsed_ms(started),
                    )
                } else {
                    ActionOutcome::failed(format!("进程创建失败：{e}"), elapsed_ms(started))
                }
            }
        }
    } else {
        // 5b：.lnk / .msc / .url 等走 ShellExecuteExW（阻塞调用放入 spawn_blocking）
        let exe2 = exe.clone();
        let args2 = args.clone();
        let wd2 = working_dir.clone();
        let nshow = launcher::nshow_for(&show_state);
        let launch_res = tokio::task::spawn_blocking(move || {
            launcher::shell_execute(&exe2, &args2, wd2.as_deref(), nshow)
        })
        .await;
        match launch_res {
            Ok(Ok((pid, handle_raw))) => {
                let observation: runner::ObserveFuture = if handle_raw != 0 {
                    Box::pin(async move {
                        let res = tokio::task::spawn_blocking(move || {
                            launcher::wait_process_exit(handle_raw, OBSERVE_TIMEOUT.as_millis() as u64)
                        })
                        .await
                        .ok()
                        .flatten();
                        match res {
                            Some(code) if code != 0 => Some(ActionOutcome::failed(
                                format!("进程启动后异常退出，exit code = {code}"),
                                elapsed_ms(Instant::now()),
                            )),
                            _ => None,
                        }
                    })
                } else {
                    Box::pin(async { None })
                };
                ActionOutcome {
                    status: Status::Success,
                    reason: None,
                    message,
                    pid: if pid != 0 { Some(pid) } else { None },
                    elapsed_ms: elapsed_ms(started),
                    observation: Some(observation),
                }
            }
            Ok(Err(launcher::LaunchError::PermissionDenied(msg))) => {
                ActionOutcome::failed(msg, elapsed_ms(started))
            }
            Ok(Err(launcher::LaunchError::LaunchFailed(msg))) => ActionOutcome::failed(msg, elapsed_ms(started)),
            Err(e) => ActionOutcome::failed(format!("启动任务失败：{e}"), elapsed_ms(started)),
        }
    }
}

fn run_url_action(app: &AppHandle, action: &WorkspaceAction, started: Instant) -> ActionOutcome {
    let target = action.target.as_deref().unwrap_or("").trim();
    if target.is_empty() || !validate::is_http_url(target) {
        return ActionOutcome::failed("网址必须以 http:// 或 https:// 开头", elapsed_ms(started));
    }
    match app.opener().open_url(target.to_string(), None::<&str>) {
        Ok(()) => ActionOutcome::success(None, None, elapsed_ms(started)),
        Err(e) => ActionOutcome::failed(format!("打开网址失败：{e}"), elapsed_ms(started)),
    }
}

fn run_folder_action(app: &AppHandle, action: &WorkspaceAction, started: Instant) -> ActionOutcome {
    let raw = action.target.as_deref().unwrap_or("").trim();
    if raw.is_empty() {
        return ActionOutcome::failed("目标路径为空", elapsed_ms(started));
    }
    let expanded = paths::expand_env(raw);
    if !Path::new(&expanded).exists() {
        return ActionOutcome::failed("目标路径不存在，请重新选择", elapsed_ms(started));
    }
    match app.opener().open_path(expanded, None::<&str>) {
        Ok(()) => ActionOutcome::success(None, None, elapsed_ms(started)),
        Err(e) => ActionOutcome::failed(format!("打开目录失败：{e}"), elapsed_ms(started)),
    }
}

use crate::modules::workbench::job::{self, JobHandle};
use crate::modules::workbench::logging::{sanitize, tail_chars};
use crate::modules::workbench::runner::{elapsed_ms, ActionOutcome};
use crate::modules::workbench::model::WorkspaceAction;
use std::ffi::c_void;
use std::fs;
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt};
use windows::Win32::Foundation::HANDLE;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

async fn read_stream<R: AsyncRead + Unpin>(stream: Option<R>) -> String {
    let Some(mut s) = stream else { return String::new() };
    let mut buf = Vec::new();
    let _ = s.read_to_end(&mut buf).await;
    String::from_utf8_lossy(&buf).to_string()
}

/// PowerShell 脚本执行：临时 .ps1（UTF-8 BOM）+ -File + 超时 + Job Object 杀进程树
pub async fn run_script(
    action: &WorkspaceAction,
    run_id: &str,
    cancel: Arc<AtomicBool>,
    started: Instant,
) -> ActionOutcome {
    let content = action.script_content.clone().unwrap_or_default();
    if content.trim().is_empty() {
        return ActionOutcome::failed("脚本内容不能为空", elapsed_ms(started));
    }
    let timeout_ms = action.script_timeout_ms.unwrap_or(60000).max(1);
    let dir = std::env::temp_dir().join("workbench").join("runs");
    if let Err(e) = fs::create_dir_all(&dir) {
        return ActionOutcome::failed(format!("创建临时脚本目录失败：{e}"), elapsed_ms(started));
    }
    let script_path = dir.join(format!("{run_id}-{}.ps1", action.id));
    // 带 BOM：PowerShell 5.1 读取无 BOM UTF-8 会按系统 ANSI 代码页解码，中文乱码
    let header = "$ProgressPreference = 'SilentlyContinue'\r\ntry { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch {}\r\n";
    let mut bytes: Vec<u8> = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(header.as_bytes());
    bytes.extend_from_slice(content.as_bytes());
    if let Err(e) = fs::write(&script_path, &bytes) {
        return ActionOutcome::failed(format!("写入临时脚本失败：{e}"), elapsed_ms(started));
    }
    let outcome = run_script_inner(&script_path, timeout_ms, cancel, started).await;
    let _ = fs::remove_file(&script_path);
    outcome
}

async fn run_script_inner(
    script_path: &Path,
    timeout_ms: u64,
    cancel: Arc<AtomicBool>,
    started: Instant,
) -> ActionOutcome {
    let mut command = tokio::process::Command::new("powershell.exe");
    command
        .arg("-NoProfile")
        .arg("-NonInteractive")
        .arg("-ExecutionPolicy")
        .arg("RemoteSigned")
        .arg("-File")
        .arg(script_path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);

    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(e) => return ActionOutcome::failed(format!("无法启动 powershell.exe：{e}"), elapsed_ms(started)),
    };

    // Job Object：超时 / 取消时终止整棵进程树
    let mut job_handle: Option<JobHandle> = None;
    match JobHandle::create() {
        Ok(job) => {
            let raw = child.raw_handle().map(|h| h as isize).unwrap_or(0);
            if raw != 0 {
                if let Err(e) = job.assign(HANDLE(raw as *mut c_void)) {
                    tracing::warn!("AssignProcessToJobObject failed: {e}");
                }
            }
            job_handle = Some(job);
        }
        Err(e) => tracing::warn!("CreateJobObject failed: {e}"),
    }

    let stdout_task = tokio::spawn(read_stream(child.stdout.take()));
    let stderr_task = tokio::spawn(read_stream(child.stderr.take()));

    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    let mut exit_status: Option<std::process::ExitStatus> = None;
    let mut timed_out = false;

    loop {
        if cancel.load(Ordering::SeqCst) {
            if let Some(j) = &job_handle {
                j.terminate();
            }
            let _ = child.start_kill();
            let _ = tokio::time::timeout(Duration::from_millis(1000), child.wait()).await;
            return ActionOutcome::cancelled(elapsed_ms(started));
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                exit_status = Some(status);
                break;
            }
            Ok(None) => {}
            Err(e) => return ActionOutcome::failed(format!("等待脚本退出失败：{e}"), elapsed_ms(started)),
        }
        let now = Instant::now();
        if now >= deadline {
            timed_out = true;
            break;
        }
        let step = (deadline - now).min(Duration::from_millis(100));
        tokio::time::sleep(step).await;
    }

    if timed_out {
        if let Some(j) = &job_handle {
            j.terminate();
        }
        let _ = child.start_kill();
        let _ = tokio::time::timeout(Duration::from_millis(1000), child.wait()).await;
        return ActionOutcome::failed(format!("脚本执行超时（{timeout_ms}ms）"), elapsed_ms(started));
    }

    let stdout = tokio::time::timeout(Duration::from_millis(500), stdout_task)
        .await
        .ok()
        .and_then(|r| r.ok())
        .unwrap_or_default();
    let stderr = tokio::time::timeout(Duration::from_millis(500), stderr_task)
        .await
        .ok()
        .and_then(|r| r.ok())
        .unwrap_or_default();

    // 正常结束：保留 Job 句柄，让 Start-Process 拉起的常驻进程继续运行；工作台退出时统一结束
    if let Some(j) = job_handle {
        job::keep_alive(j);
    }

    let code = exit_status.and_then(|s| s.code()).unwrap_or(1);
    let stdout_ref = sanitize(&tail_chars(&stdout, 4000));
    let stderr_ref = sanitize(&tail_chars(&stderr, 4000));
    if code == 0 {
        let msg = if stdout_ref.trim().is_empty() { None } else { Some(stdout_ref) };
        ActionOutcome::success(None, msg, elapsed_ms(started))
    } else {
        let detail = if stderr_ref.trim().is_empty() {
            String::new()
        } else {
            format!("：{}", stderr_ref.trim())
        };
        ActionOutcome::failed(format!("exit code = {code}{detail}"), elapsed_ms(started))
    }
}

use crate::modules::paste::state::PasteState;
use crate::modules::paste::{clipboard, history};
use std::sync::atomic::Ordering;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;

pub const HISTORY_CHANGED_EVENT: &str = "paste://history-changed";

pub fn current_sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

/// 本程序主动写入剪贴板后调用，记录当前序列号，让监听线程跳过这次变化
pub fn mark_internal_write(state: &PasteState) {
    state.suppress_seq.store(current_sequence(), Ordering::SeqCst);
}

fn is_internal_write(state: &PasteState, seq: u32) -> bool {
    state.suppress_seq.load(Ordering::SeqCst) == seq
}

/// 后台监听系统剪贴板变化（轮询序列号，开销极低），把复制的文本 / HTML 记录到中转站历史。
/// 未保存条目只保存在内存中，程序退出后自然清理。
pub fn spawn(app: AppHandle) {
    let result = std::thread::Builder::new()
        .name("mytoys-clipboard-monitor".into())
        .spawn(move || {
            // 启动时已有的剪贴板内容不自动收录，只监听之后的复制操作
            let mut last = current_sequence();
            loop {
                std::thread::sleep(Duration::from_millis(350));
                let seq = current_sequence();
                if seq == last {
                    continue;
                }
                last = seq;
                let Some(state) = app.try_state::<PasteState>() else {
                    continue;
                };
                if is_internal_write(&state, seq) {
                    continue;
                }
                let Ok(snapshot) = clipboard::read_clipboard() else {
                    continue;
                };
                if !snapshot.has_text_or_html() || snapshot.too_large {
                    continue;
                }
                let settings = state.snapshot().settings;
                let changed = {
                    let mut guard = state.lock_history();
                    history::add_snapshot(&mut guard, snapshot, &settings, history::now_ms())
                };
                if changed {
                    let _ = app.emit(HISTORY_CHANGED_EVENT, ());
                }
            }
        });
    if let Err(e) = result {
        tracing::warn!("clipboard monitor spawn failed: {e}");
    }
}

use crate::error::ApiError;
use crate::modules::paste::config as paste_config;
use crate::modules::paste::focus_paste::{self, PasteOutcome};
use crate::modules::paste::model::*;
use crate::modules::paste::monitor;
use crate::modules::paste::state::{HistoryEntry, PasteSession, PasteState};
use crate::modules::paste::{clipboard, history, transform};
use tauri::{AppHandle, Emitter, Manager, State};

const MAX_OUTPUT_BYTES: usize = 1024 * 1024;

fn validate_format(format: &str) -> Result<(), ApiError> {
    if matches!(format, "plain" | "markdown" | "json") {
        Ok(())
    } else {
        Err(ApiError::new("INVALID_ARGUMENT", format!("不支持的格式：{format}")))
    }
}

fn record_snapshot(app: &AppHandle, state: &PasteState, snapshot: ClipboardSnapshot) -> bool {
    let settings = state.snapshot().settings;
    let changed = {
        let mut guard = state.lock_history();
        history::add_snapshot(&mut guard, snapshot, &settings, history::now_ms())
    };
    if changed {
        let _ = app.emit(monitor::HISTORY_CHANGED_EVENT, ());
    }
    changed
}

fn notify_history_changed(app: &AppHandle) {
    let _ = app.emit(monitor::HISTORY_CHANGED_EVENT, ());
}

fn persist_saved(app: &AppHandle, state: &PasteState) -> Result<(), ApiError> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| ApiError::with_source("CONFIG_WRITE_FAILED", "配置目录不可用", e))?;
    let items = {
        let guard = state.lock_history();
        history::saved_items_from_history(&guard)
    };
    let file = SavedHistoryFile { version: SAVED_HISTORY_VERSION, items };
    paste_config::save_saved(&dir, &file)?;
    Ok(())
}

fn find_entry(state: &PasteState, id: &str) -> Result<HistoryEntry, ApiError> {
    let guard = state.lock_history();
    guard
        .iter()
        .find(|e| e.id == id)
        .cloned()
        .ok_or_else(|| ApiError::new("PASTE_HISTORY_NOT_FOUND", "该记录不存在或已被删除"))
}

/// 把一条历史记录解析为要写入剪贴板的文本：
/// format 为空时使用原始文本（仅 HTML 时自动提取纯文本）；指定格式时执行对应离线转换。
fn resolve_output(
    snapshot: &ClipboardSnapshot,
    format: Option<&str>,
    settings: &PasteSettings,
) -> Result<String, ApiError> {
    let text = match format {
        Some(fmt) => {
            validate_format(fmt)?;
            let (output, res) = transform::transform_with_output(snapshot, fmt, settings);
            output.ok_or_else(|| {
                ApiError::new(
                    "PASTE_TRANSFORM_FAILED",
                    res.error.unwrap_or_else(|| "转换失败".into()),
                )
            })?
        }
        None => {
            if let Some(text) = snapshot.text.as_ref().filter(|t| !t.is_empty()) {
                text.clone()
            } else {
                let (output, res) = transform::transform_with_output(snapshot, "plain", settings);
                output.ok_or_else(|| {
                    ApiError::new(
                        "PASTE_TRANSFORM_FAILED",
                        res.error.unwrap_or_else(|| "无法从该记录中提取文本".into()),
                    )
                })?
            }
        }
    };
    if text.len() > MAX_OUTPUT_BYTES {
        return Err(ApiError::new(
            "PASTE_CONTENT_TOO_LARGE",
            "结果超过 1 MB，无法写入剪贴板",
        ));
    }
    Ok(text)
}

/// 热键 / 托盘 / 启动器 / 页面按钮触发：打开剪贴板中转站选择器
pub fn open_chooser_inner(app: &AppHandle) -> Result<(), ApiError> {
    let Some(state) = app.try_state::<PasteState>() else {
        return Err(ApiError::new("PASTE_HISTORY_UNAVAILABLE", "高级粘贴状态不可用"));
    };
    let target_hwnd = focus_paste::foreground_window();
    // 打开面板时如果剪贴板刚变化、监听线程还没来得及收录，则补录一次
    if let Ok(snapshot) = clipboard::read_clipboard() {
        if snapshot.has_text_or_html() && !snapshot.too_large {
            record_snapshot(app, &state, snapshot);
        }
    }
    let now = history::now_ms();
    let session_id = format!("paste_{now}");
    {
        let mut guard = state.current_session();
        *guard = Some(PasteSession {
            session_id: session_id.clone(),
            target_hwnd,
            created_at: now,
        });
    }
    crate::app::window::show_paste(app);
    let _ = app.emit("paste://open", serde_json::json!({ "sessionId": session_id }));
    Ok(())
}

/// 取消当前会话：恢复前台窗口、隐藏选择器
pub fn cancel_inner(app: &AppHandle) {
    let target = app.try_state::<PasteState>().and_then(|state| {
        let mut guard = state.current_session();
        guard.take().map(|s| s.target_hwnd)
    });
    crate::app::window::hide_paste(app);
    if let Some(hwnd) = target {
        focus_paste::restore_foreground(hwnd);
    }
}

#[tauri::command]
pub fn get_paste_config(state: State<'_, PasteState>) -> Result<GetPasteConfigResult, ApiError> {
    let config = state.snapshot();
    let reset_notice = state
        .startup_reset_notice
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    Ok(GetPasteConfigResult { config, reset_notice })
}

#[tauri::command]
pub fn update_paste_settings(
    app: AppHandle,
    state: State<'_, PasteState>,
    mut settings: PasteSettings,
) -> Result<PasteSettings, ApiError> {
    if !matches!(settings.json_mode.as_str(), "pretty2" | "pretty4" | "minify") {
        settings.json_mode = "pretty2".into();
    }
    settings.extra.remove("hotkey");
    settings.extra.remove("ai");

    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| ApiError::with_source("CONFIG_WRITE_FAILED", "配置目录不可用", e))?;
    {
        let mut guard = state.lock_config();
        let mut draft = guard.clone();
        draft.settings = settings.clone();
        paste_config::save(&dir, &draft)?;
        *guard = draft;
    }
    Ok(settings)
}

#[tauri::command]
pub fn paste_open_chooser(app: AppHandle) -> Result<(), ApiError> {
    open_chooser_inner(&app)
}

#[tauri::command]
pub fn paste_cancel(app: AppHandle) -> Result<(), ApiError> {
    cancel_inner(&app);
    Ok(())
}

// ---------- 剪贴板中转站历史 ----------

#[tauri::command]
pub fn paste_history_list(state: State<'_, PasteState>) -> Result<Vec<HistoryItem>, ApiError> {
    let guard = state.lock_history();
    Ok(guard.iter().map(history::to_item).collect())
}

#[tauri::command]
pub fn paste_history_detail(
    state: State<'_, PasteState>,
    id: String,
) -> Result<HistoryDetail, ApiError> {
    let entry = find_entry(&state, &id)?;
    Ok(HistoryDetail {
        item: history::to_item(&entry),
        text: entry.snapshot.text.clone(),
        html: entry.snapshot.html.clone(),
    })
}

#[tauri::command]
pub fn paste_history_set_saved(
    app: AppHandle,
    state: State<'_, PasteState>,
    id: String,
    saved: bool,
) -> Result<HistoryItem, ApiError> {
    let now = history::now_ms();
    let (item, prev_saved, prev_saved_at) = {
        let mut guard = state.lock_history();
        let entry = guard
            .iter_mut()
            .find(|e| e.id == id)
            .ok_or_else(|| ApiError::new("PASTE_HISTORY_NOT_FOUND", "该记录不存在或已被删除"))?;
        let prev_saved = entry.saved;
        let prev_saved_at = entry.saved_at;
        entry.saved = saved;
        entry.saved_at = if saved { Some(now) } else { None };
        (history::to_item(entry), prev_saved, prev_saved_at)
    };
    if let Err(e) = persist_saved(&app, &state) {
        let mut guard = state.lock_history();
        if let Some(entry) = guard.iter_mut().find(|e| e.id == id) {
            entry.saved = prev_saved;
            entry.saved_at = prev_saved_at;
        }
        return Err(e);
    }
    notify_history_changed(&app);
    Ok(item)
}

#[tauri::command]
pub fn paste_history_delete(
    app: AppHandle,
    state: State<'_, PasteState>,
    id: String,
) -> Result<(), ApiError> {
    let removed_saved = {
        let mut guard = state.lock_history();
        let Some(pos) = guard.iter().position(|e| e.id == id) else {
            return Ok(());
        };
        guard.remove(pos).saved
    };
    if removed_saved {
        persist_saved(&app, &state)?;
    }
    notify_history_changed(&app);
    Ok(())
}

#[tauri::command]
pub fn paste_history_clear_unsaved(
    app: AppHandle,
    state: State<'_, PasteState>,
) -> Result<u32, ApiError> {
    let removed = {
        let mut guard = state.lock_history();
        let before = guard.len();
        guard.retain(|e| e.saved);
        (before - guard.len()) as u32
    };
    if removed > 0 {
        notify_history_changed(&app);
    }
    Ok(removed)
}

/// 复制某条记录到剪贴板（不关闭面板、不自动粘贴）；format 为 null 时复制原始文本
#[tauri::command]
pub fn paste_history_copy(
    state: State<'_, PasteState>,
    id: String,
    format: Option<String>,
) -> Result<PasteApplyResult, ApiError> {
    let entry = find_entry(&state, &id)?;
    let settings = state.snapshot().settings;
    let text = resolve_output(&entry.snapshot, format.as_deref(), &settings)?;
    clipboard::write_text(&text).map_err(|e| ApiError::new("PASTE_CLIPBOARD_BUSY", e))?;
    monitor::mark_internal_write(&state);
    Ok(PasteApplyResult { copied: true, pasted: false, message: None })
}

/// 选择器中使用：把某条记录写入剪贴板，关闭选择器并按设置自动 Ctrl+V 粘贴回原窗口
#[tauri::command]
pub fn paste_history_apply(
    app: AppHandle,
    state: State<'_, PasteState>,
    id: String,
    format: Option<String>,
) -> Result<PasteApplyResult, ApiError> {
    let target_hwnd = {
        let guard = state.current_session();
        let Some(session) = guard.as_ref() else {
            return Err(ApiError::new("PASTE_NO_SESSION", "当前没有活动的粘贴会话"));
        };
        session.target_hwnd
    };
    let entry = find_entry(&state, &id)?;
    let cfg = state.snapshot();
    let text = resolve_output(&entry.snapshot, format.as_deref(), &cfg.settings)?;
    clipboard::write_text(&text).map_err(|e| ApiError::new("PASTE_CLIPBOARD_BUSY", e))?;
    monitor::mark_internal_write(&state);
    crate::app::window::hide_paste(&app);
    *state.current_session() = None;

    if !cfg.settings.auto_paste {
        return Ok(PasteApplyResult { copied: true, pasted: false, message: None });
    }
    match focus_paste::restore_and_paste(target_hwnd) {
        PasteOutcome::Pasted => Ok(PasteApplyResult { copied: true, pasted: true, message: None }),
        PasteOutcome::CopiedOnly(msg) => {
            Ok(PasteApplyResult { copied: true, pasted: false, message: Some(msg) })
        }
    }
}

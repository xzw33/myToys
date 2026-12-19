use crate::error::ApiError;
use crate::modules::paste::clipboard as shared_clipboard;
use crate::modules::paste::focus_paste;
use crate::modules::picker::capture;
use crate::modules::picker::{color, config as picker_config};
use crate::modules::picker::model::*;
use crate::modules::picker::state::{PickerSession, PickerState};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::ipc::Response;
use tauri::{AppHandle, Manager, State};

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn cancel_inner(app: &AppHandle) {
    let target = app.try_state::<PickerState>().and_then(|state| {
        let mut guard = state.current_session();
        guard.take().map(|s| s.foreground_hwnd)
    });
    crate::app::window::hide_picker(app);
    if let Some(hwnd) = target {
        focus_paste::restore_foreground(hwnd);
    }
}

pub fn start_inner(app: &AppHandle) -> Result<(), ApiError> {
    let Some(state) = app.try_state::<PickerState>() else {
        return Err(ApiError::new("PICKER_CAPTURE_FAILED", "颜色选取器状态不可用"));
    };
    cancel_inner(app);
    let foreground_hwnd = focus_paste::foreground_window();
    let snapshot = capture::capture_virtual_screen()
        .map_err(|e| ApiError::new("PICKER_CAPTURE_FAILED", e))?;
    let png_cache = capture::encode_png(&snapshot)
        .map_err(|e| ApiError::new("PICKER_ENCODE_FAILED", e))?;
    let meta = SnapshotMeta {
        origin_x: snapshot.origin_x,
        origin_y: snapshot.origin_y,
        width: snapshot.width,
        height: snapshot.height,
    };
    {
        let mut guard = state.current_session();
        *guard = Some(PickerSession {
            snapshot,
            foreground_hwnd,
            png_cache,
            started_at: now_ms(),
        });
    }
    if let Err(e) = crate::app::window::show_picker(app, &meta) {
        *state.current_session() = None;
        focus_paste::restore_foreground(foreground_hwnd);
        return Err(ApiError::new("PICKER_CAPTURE_FAILED", e));
    }
    Ok(())
}

pub fn trigger_inner(app: &AppHandle) -> Result<(), ApiError> {
    let active = app
        .try_state::<PickerState>()
        .map(|s| s.current_session().is_some())
        .unwrap_or(false);
    if active {
        cancel_inner(app);
        Ok(())
    } else {
        start_inner(app)
    }
}

#[tauri::command]
pub fn get_picker_config(state: State<'_, PickerState>) -> Result<GetPickerConfigResult, ApiError> {
    let config = state.snapshot();
    let reset_notice = state
        .startup_reset_notice
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    Ok(GetPickerConfigResult { config, reset_notice })
}

#[tauri::command]
pub fn update_picker_settings(
    app: AppHandle,
    state: State<'_, PickerState>,
    mut settings: PickerSettings,
) -> Result<PickerSettings, ApiError> {
    if !matches!(settings.copy_format.as_str(), "hex" | "rgb" | "hsl") {
        settings.copy_format = "hex".into();
    }
    settings.extra.remove("hotkey");
    let cells = settings.magnifier_cells.clamp(5, 21);
    settings.magnifier_cells = if cells % 2 == 0 { (cells - 1).max(5) } else { cells };

    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| ApiError::with_source("CONFIG_WRITE_FAILED", "配置目录不可用", e))?;
    {
        let mut guard = state.lock_config();
        let mut draft = guard.clone();
        draft.settings = settings.clone();
        picker_config::save(&dir, &draft)?;
        *guard = draft;
    }
    Ok(settings)
}

#[tauri::command]
pub fn picker_start(app: AppHandle) -> Result<(), ApiError> {
    start_inner(&app)
}

#[tauri::command]
pub fn picker_cancel(app: AppHandle) -> Result<(), ApiError> {
    cancel_inner(&app);
    Ok(())
}

#[tauri::command]
pub fn picker_snapshot_meta(state: State<'_, PickerState>) -> Result<SnapshotMeta, ApiError> {
    let guard = state.current_session();
    match guard.as_ref() {
        Some(session) => Ok(session.meta()),
        None => Err(ApiError::new("PICKER_NOT_ACTIVE", "当前没有活动的取色会话")),
    }
}

#[tauri::command]
pub fn picker_snapshot_png(state: State<'_, PickerState>) -> Result<Response, ApiError> {
    let guard = state.current_session();
    match guard.as_ref() {
        Some(session) => Ok(Response::new(session.png_cache.clone())),
        None => Err(ApiError::new("PICKER_NOT_ACTIVE", "当前没有活动的取色会话")),
    }
}

#[tauri::command]
pub fn picker_pick(
    app: AppHandle,
    state: State<'_, PickerState>,
    x: i32,
    y: i32,
    format: Option<String>,
) -> Result<PickResult, ApiError> {
    let cfg = state.snapshot();
    let (rgb, foreground_hwnd) = {
        let guard = state.current_session();
        let Some(session) = guard.as_ref() else {
            return Err(ApiError::new("PICKER_NOT_ACTIVE", "当前没有活动的取色会话"));
        };
        let Some(rgb) = session.snapshot.pixel_at(x, y) else {
            return Err(ApiError::new("PICKER_POINT_OUT_OF_BOUNDS", "取色坐标超出快照范围"));
        };
        (rgb, session.foreground_hwnd)
    };
    let fmt = match format.as_deref() {
        Some("hex") | Some("rgb") | Some("hsl") => format.unwrap(),
        _ => cfg.settings.copy_format.clone(),
    };
    let (r, g, b) = rgb;
    let hex = color::rgb_to_hex(r, g, b, cfg.settings.hex_upper_case);
    let hsl = color::rgb_to_hsl(r, g, b);
    let copied_text = color::format_color(r, g, b, &fmt, cfg.settings.hex_upper_case);

    let write_res = shared_clipboard::write_text(&copied_text);
    // 无论复制成功与否都结束会话、隐藏覆盖层并恢复焦点
    crate::app::window::hide_picker(&app);
    *state.current_session() = None;
    focus_paste::restore_foreground(foreground_hwnd);

    if let Err(e) = write_res {
        return Err(ApiError::new("PICKER_CLIPBOARD_BUSY", format!("取色成功但写入剪贴板失败：{e}")));
    }
    crate::app::tray::notify(&app, &format!("颜色选取器：已复制 {}", copied_text));
    Ok(PickResult {
        hex,
        rgb: [r, g, b],
        hsl,
        copied_text,
        format: fmt,
    })
}

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const PALETTE_LABEL: &str = "palette";
pub const PASTE_LABEL: &str = "paste";
pub const PICKER_LABEL: &str = "picker";
const PALETTE_WIDTH: f64 = 620.0;
const PALETTE_HEIGHT: f64 = 420.0;
const PASTE_WIDTH: f64 = 560.0;
const PASTE_HEIGHT: f64 = 620.0;

/// 创建隐藏的快捷启动器浮动窗口（由 Rust 侧持有，前端按 window label 挂载组件）
pub fn create_palette_window(app: &AppHandle) -> tauri::Result<()> {
    if app.get_webview_window(PALETTE_LABEL).is_some() {
        return Ok(());
    }
    WebviewWindowBuilder::new(app, PALETTE_LABEL, WebviewUrl::App("index.html".into()))
        .title("快捷启动器")
        .inner_size(PALETTE_WIDTH, PALETTE_HEIGHT)
        .decorations(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        .visible(false)
        .build()?;
    Ok(())
}

fn position_palette(app: &AppHandle, window: &WebviewWindow) {
    let size: PhysicalSize<u32> = window
        .outer_size()
        .unwrap_or(PhysicalSize::new(PALETTE_WIDTH as u32, PALETTE_HEIGHT as u32));
    let monitor = app
        .cursor_position()
        .ok()
        .and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());
    if let Some(m) = monitor {
        let area = m.size();
        let origin = m.position();
        let max_x = (area.width as i32 - size.width as i32).max(0);
        let max_y = (area.height as i32 - size.height as i32).max(0);
        let x = origin.x + max_x / 2;
        let y = origin.y + ((area.height as f64 * 0.2) as i32).clamp(0, max_y);
        let _ = window.set_position(PhysicalPosition::new(x, y));
    }
}

pub fn show_palette(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(PALETTE_LABEL) {
        position_palette(app, &w);
        let _ = w.show();
        let _ = w.set_focus();
        let _ = app.emit("launcher://shown", serde_json::json!({ "reset": true }));
    }
}

pub fn hide_palette(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(PALETTE_LABEL) {
        let _ = w.hide();
    }
}

pub fn toggle_palette(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(PALETTE_LABEL) {
        let visible = w.is_visible().unwrap_or(false);
        let focused = w.is_focused().unwrap_or(false);
        if visible && focused {
            let _ = w.hide();
        } else if visible {
            let _ = w.set_focus();
            let _ = app.emit("launcher://shown", serde_json::json!({ "reset": false }));
        } else {
            show_palette(app);
        }
    }
}

/// 创建隐藏的高级粘贴选择器窗口
pub fn create_paste_window(app: &AppHandle) -> tauri::Result<()> {
    if app.get_webview_window(PASTE_LABEL).is_some() {
        return Ok(());
    }
    WebviewWindowBuilder::new(app, PASTE_LABEL, WebviewUrl::App("index.html".into()))
        .title("高级粘贴")
        .inner_size(PASTE_WIDTH, PASTE_HEIGHT)
        .decorations(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        .visible(false)
        .build()?;
    Ok(())
}

fn position_near_cursor(app: &AppHandle, window: &WebviewWindow, width: u32, height: u32) {
    let Ok(cursor) = app.cursor_position() else { return };
    let monitor = app
        .monitor_from_point(cursor.x, cursor.y)
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten());
    let Some(m) = monitor else { return };
    let area = m.size();
    let origin = m.position();
    let max_x = (area.width as i32 - width as i32).max(0);
    let max_y = (area.height as i32 - height as i32).max(0);
    let local_x = (cursor.x as i32 - origin.x) + 14;
    let local_y = (cursor.y as i32 - origin.y) + 18;
    let x = origin.x + local_x.clamp(12, max_x);
    let y = origin.y + local_y.clamp(12, max_y);
    let _ = window.set_position(PhysicalPosition::new(x, y));
}

pub fn show_paste(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(PASTE_LABEL) {
        position_near_cursor(app, &w, PASTE_WIDTH as u32, PASTE_HEIGHT as u32);
        let _ = w.show();
        let _ = w.set_focus();
    }
}

pub fn hide_paste(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(PASTE_LABEL) {
        let _ = w.hide();
    }
}

/// 创建隐藏的颜色选取器全屏覆盖层窗口
pub fn create_picker_window(app: &AppHandle) -> tauri::Result<()> {
    if app.get_webview_window(PICKER_LABEL).is_some() {
        return Ok(());
    }
    WebviewWindowBuilder::new(app, PICKER_LABEL, WebviewUrl::App("index.html".into()))
        .title("颜色选取器")
        .inner_size(400.0, 300.0)
        .decorations(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        .visible(false)
        .build()?;
    Ok(())
}

/// 覆盖层显示：定位到虚拟桌面物理边界（可能为负坐标）并通知前端加载快照
pub fn show_picker(app: &AppHandle, meta: &crate::modules::picker::model::SnapshotMeta) -> Result<(), String> {
    let Some(w) = app.get_webview_window(PICKER_LABEL) else {
        return Err("覆盖层窗口未创建".into());
    };
    w.set_position(PhysicalPosition::new(meta.origin_x, meta.origin_y))
        .map_err(|e| format!("设置覆盖层位置失败：{e}"))?;
    w.set_size(PhysicalSize::new(meta.width, meta.height))
        .map_err(|e| format!("设置覆盖层尺寸失败：{e}"))?;
    w.show().map_err(|e| format!("显示覆盖层失败：{e}"))?;
    let _ = w.set_focus();
    let _ = app.emit("picker://open", meta);
    Ok(())
}

pub fn hide_picker(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(PICKER_LABEL) {
        let _ = w.hide();
    }
}

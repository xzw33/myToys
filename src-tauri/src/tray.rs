use crate::model::AppConfig;
use crate::state::AppState;
use tauri::{
    menu::{Menu, MenuBuilder, MenuItemBuilder},
    tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, Window, WindowEvent,
};

/// 创建托盘。调用方必须用 app.manage 持有 TrayIcon，否则 drop 后图标消失。
pub fn build(app: &AppHandle, config: &AppConfig) -> tauri::Result<TrayIcon> {
    let menu = build_menu(app, config)?;
    let tray = TrayIconBuilder::with_id("main")
        .icon(app.default_window_icon().cloned().expect("default window icon"))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => show_main(app),
            "quit" => quit_app(app),
            id if id.starts_with("run:") => {
                if let Some(ws_id) = id.strip_prefix("run:") {
                    let _ = crate::commands::run_cmd::run_workspace_with_app(app.clone(), ws_id.to_string());
                }
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(tray)
}

/// 菜单：显示主界面 / ── / 各工作区运行项（id = "run:{workspaceId}"）/ ── / 退出
fn build_menu(app: &AppHandle, config: &AppConfig) -> tauri::Result<Menu<tauri::Wry>> {
    let show = MenuItemBuilder::with_id("show", "显示主界面").build(app)?;
    let quit = MenuItemBuilder::with_id("quit", "退出").build(app)?;
    let mut menu = MenuBuilder::new(app).item(&show).separator();
    for ws in &config.workspaces {
        let item = MenuItemBuilder::with_id(format!("run:{}", ws.id), format!("运行「{}」", ws.name)).build(app)?;
        menu = menu.item(&item);
    }
    menu.separator().item(&quit).build()
}

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn quit_app(app: &AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        if let Some(run) = state.lock_active().as_ref() {
            run.cancelled
                .store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }
    app.exit(0);
}

pub fn rebuild_menu(tray: &TrayIcon, config: &AppConfig) -> tauri::Result<()> {
    tray.set_menu(Some(build_menu(tray.app_handle(), config)?))
}

pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event {
        let settings = window
            .app_handle()
            .state::<AppState>()
            .lock_config()
            .settings
            .clone();
        let has_tray = window.app_handle().try_state::<TrayIcon>().is_some();
        if settings.close_to_tray && has_tray {
            api.prevent_close();
            let _ = window.hide();
        }
    }
}

pub fn apply_startup_visibility(app: &tauri::App, tray_ok: bool) -> tauri::Result<()> {
    let settings = app.state::<AppState>().lock_config().settings.clone();
    let Some(w) = app.get_webview_window("main") else {
        return Ok(());
    };
    let hidden = settings.start_in_tray && tray_ok;
    if !hidden {
        w.show()?;
    }
    if settings.start_minimized && !hidden {
        w.minimize()?;
    }
    Ok(())
}

/// 运行结束时主窗口隐藏则更新托盘提示（无气泡 API 时的等价提示）
pub fn notify_run_finished(app: &AppHandle, workspace_name: &str, succeeded: u32, failed: u32) {
    let visible = app
        .get_webview_window("main")
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(true);
    if visible {
        return;
    }
    if let Some(tray) = app.try_state::<TrayIcon>() {
        let _ = tray.set_tooltip(Some(format!(
            "「{workspace_name}」运行结束：成功 {succeeded} / 失败 {failed}"
        )));
    }
}

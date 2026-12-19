use crate::modules::workbench::model::WorkbenchConfig;
use crate::state::AppState;
use tauri::{
    menu::{Menu, MenuBuilder, MenuItemBuilder, SubmenuBuilder},
    tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, Window, WindowEvent,
};

/// 模块向托盘贡献的菜单项（id 为模块内 id，外壳拼上 "{module}:" 前缀）
#[derive(Debug, Clone)]
pub struct TrayItem {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayAction {
    Show,
    Settings,
    Quit,
    Run { module: String, workspace_id: String },
    ModuleItem { module: String, item: String },
    Unknown,
}

/// 托盘菜单 id 解析（独立纯函数，便于测试分发逻辑）
pub fn parse_tray_id(id: &str) -> TrayAction {
    match id {
        "show" => TrayAction::Show,
        "settings" => TrayAction::Settings,
        "quit" => TrayAction::Quit,
        other => {
            if let Some((module, item)) = other.split_once(':') {
                if module.is_empty() || item.is_empty() {
                    return TrayAction::Unknown;
                }
                if let Some(ws_id) = item.strip_prefix("run:") {
                    if !ws_id.is_empty() {
                        return TrayAction::Run {
                            module: module.to_string(),
                            workspace_id: ws_id.to_string(),
                        };
                    }
                    return TrayAction::Unknown;
                }
                return TrayAction::ModuleItem {
                    module: module.to_string(),
                    item: item.to_string(),
                };
            }
            TrayAction::Unknown
        }
    }
}

/// 创建托盘。调用方必须用 app.manage 持有 TrayIcon，否则 drop 后图标消失。
pub fn build(app: &AppHandle, config: &WorkbenchConfig) -> tauri::Result<TrayIcon> {
    let menu = build_menu(app, config)?;
    let tray = TrayIconBuilder::with_id("main")
        .icon(app.default_window_icon().cloned().expect("default window icon"))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match parse_tray_id(event.id().as_ref()) {
            TrayAction::Show => show_main(app),
            TrayAction::Settings => {
                show_main(app);
                let _ = app.emit("app://open-settings", ());
            }
            TrayAction::Quit => quit_app(app),
            TrayAction::Run { module, workspace_id } => {
                if module == "workbench" {
                    let _ = crate::modules::workbench::commands::run_cmd::run_workspace_with_app(
                        app.clone(),
                        workspace_id,
                    );
                }
            }
            TrayAction::ModuleItem { module, item } => {
                if module == "launcher" && item == "open" {
                    crate::app::window::show_palette(app);
                } else if module == "paste" && item == "open" {
                    if let Err(e) = crate::modules::paste::commands::open_chooser_inner(app) {
                        notify(app, &e.message);
                    }
                } else if module == "picker" && item == "pick" {
                    if let Err(e) = crate::modules::picker::commands::trigger_inner(app) {
                        notify(app, &e.message);
                    }
                }
            }
            TrayAction::Unknown => {}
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

/// 菜单：显示主界面 / ── / 「工作台」子菜单（各工作区运行项 id = "workbench:run:{workspaceId}"）/ ── / 设置 / ── / 退出
fn build_menu(app: &AppHandle, config: &WorkbenchConfig) -> tauri::Result<Menu<tauri::Wry>> {
    let show = MenuItemBuilder::with_id("show", "显示主界面").build(app)?;
    let settings = MenuItemBuilder::with_id("settings", "设置").build(app)?;
    let quit = MenuItemBuilder::with_id("quit", "退出").build(app)?;

    let mut menu = MenuBuilder::new(app).item(&show).separator();

    let items = crate::modules::workbench::tray::tray_items(config);
    if !items.is_empty() {
        let mut submenu_builder = SubmenuBuilder::with_id(app, "workbench", "工作台");
        for item in items {
            let menu_item =
                MenuItemBuilder::with_id(format!("workbench:{}", item.id), item.label).build(app)?;
            submenu_builder = submenu_builder.item(&menu_item);
        }
        let submenu = submenu_builder.build()?;
        menu = menu.item(&submenu).separator();
    }

    // 快捷启动器与高级粘贴模块贡献的子菜单
    let launcher_item = MenuItemBuilder::with_id("launcher:open", "打开快捷启动器").build(app)?;
    let launcher_submenu =
        SubmenuBuilder::with_id(app, "launcher", "快捷启动器").item(&launcher_item).build()?;
    menu = menu.item(&launcher_submenu).separator();

    let paste_item = MenuItemBuilder::with_id("paste:open", "高级粘贴…").build(app)?;
    let paste_submenu = SubmenuBuilder::with_id(app, "paste", "高级粘贴").item(&paste_item).build()?;
    menu = menu.item(&paste_submenu).separator();

    let picker_item = MenuItemBuilder::with_id("picker:pick", "选取颜色").build(app)?;
    let picker_submenu = SubmenuBuilder::with_id(app, "picker", "颜色选取器").item(&picker_item).build()?;
    menu = menu.item(&picker_submenu).separator();

    menu.item(&settings).separator().item(&quit).build()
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

pub fn rebuild_menu(tray: &TrayIcon, config: &WorkbenchConfig) -> tauri::Result<()> {
    tray.set_menu(Some(build_menu(tray.app_handle(), config)?))
}

pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event {
        let settings = window
            .app_handle()
            .state::<AppState>()
            .lock_app_config()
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
    let settings = app.state::<AppState>().lock_app_config().settings.clone();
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
pub fn notify(app: &AppHandle, message: &str) {
    if let Some(tray) = app.try_state::<TrayIcon>() {
        let _ = tray.set_tooltip(Some(message.to_string()));
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tray_menu_ids() {
        assert_eq!(parse_tray_id("show"), TrayAction::Show);
        assert_eq!(parse_tray_id("settings"), TrayAction::Settings);
        assert_eq!(parse_tray_id("quit"), TrayAction::Quit);
        assert_eq!(
            parse_tray_id("workbench:run:ws_123"),
            TrayAction::Run { module: "workbench".into(), workspace_id: "ws_123".into() }
        );
        assert_eq!(
            parse_tray_id("launcher:open"),
            TrayAction::ModuleItem { module: "launcher".into(), item: "open".into() }
        );
        assert_eq!(parse_tray_id("workbench:run:"), TrayAction::Unknown);
        assert_eq!(parse_tray_id("workbench:other"), TrayAction::ModuleItem { module: "workbench".into(), item: "other".into() });
        assert_eq!(parse_tray_id("unknown"), TrayAction::Unknown);
    }
}

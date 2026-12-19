use crate::app::hotkey::{sync_module, HotkeyDef};
use crate::app::model::HotkeyError;
use crate::app::tray;
use crate::modules::workbench::commands::run_cmd;
use crate::modules::workbench::model::WorkbenchConfig;
use crate::state::AppState;
use tauri::{AppHandle, Emitter, Manager};

/// 收集工作台模块的热键定义（供外壳全局注册中心同步）
pub fn collect_hotkey_defs(config: &WorkbenchConfig) -> Vec<HotkeyDef> {
    config
        .workspaces
        .iter()
        .filter_map(|ws| {
            let hk = ws.hotkey.as_deref()?.trim();
            if hk.is_empty() {
                return None;
            }
            Some(HotkeyDef {
                module: "workbench",
                owner_id: ws.id.clone(),
                owner_name: ws.name.clone(),
                hotkey: hk.to_string(),
            })
        })
        .collect()
}

/// 同步工作台热键到全局注册中心；只影响工作台模块的注册项（差量同步，不触碰其他模块）。
/// 返回全量 HotkeyError（并已通过 app://hotkey-errors 事件广播）。
pub fn sync_hotkeys(app: &AppHandle, config: &WorkbenchConfig) -> Vec<HotkeyError> {
    sync_module(app, "workbench", collect_hotkey_defs(config))
}

/// 热键触发：只 emit 与 spawn，绝不阻塞事件循环线程；默认不弹出主窗口
pub fn on_hotkey_triggered(app: &AppHandle, workspace_id: &str) {
    let _ = app.emit("workbench://hotkey-triggered", serde_json::json!({ "workspaceId": workspace_id }));
    let show = app
        .try_state::<AppState>()
        .map(|s| s.lock_workbench().settings.show_window_on_hotkey)
        .unwrap_or(false);
    if show {
        tray::show_main(app);
    }
    if let Err(e) = run_cmd::run_workspace_with_app(app.clone(), workspace_id.to_string()) {
        // RUN_IN_PROGRESS / WORKSPACE_NOT_FOUND：主窗口可见时由前端提示，隐藏时尝试通过托盘气泡/事件提示
        let _ = app.emit("workbench://run/rejected", &e);
        if let Some(tray_icon) = app.try_state::<tauri::tray::TrayIcon>() {
            let _ = tray_icon.set_tooltip(Some(format!("工作台：{}", e.message)));
        }
    }
}

pub mod app_cmd;
pub mod picker_cmd;
pub mod transfer_cmd;

use crate::app::config as app_config;
use crate::app::model::AppConfig;
use crate::error::ApiError;
use crate::modules::workbench::model::WorkbenchConfig;
use crate::modules::workbench::{config as wb_config, hotkey as wb_hotkey};
use crate::state::AppState;
use tauri::{AppHandle, Manager};

/// 应用配置写入流程：克隆 → 修改克隆 → 落盘 → 成功后替换内存。
pub fn update_app_config<T>(
    state: &AppState,
    f: impl FnOnce(&mut AppConfig) -> Result<T, ApiError>,
) -> Result<T, ApiError> {
    let mut guard = state.lock_app_config();
    let mut draft = guard.clone();
    let out = f(&mut draft)?;
    app_config::save(state.config_dir(), &draft)?;
    *guard = draft;
    Ok(out)
}

/// 工作台模块配置写入流程：克隆 → 修改克隆 → 落盘 → 成功后替换内存。
pub fn update_workbench_config<T>(
    state: &AppState,
    f: impl FnOnce(&mut WorkbenchConfig) -> Result<T, ApiError>,
) -> Result<T, ApiError> {
    let mut guard = state.lock_workbench();
    let mut draft = guard.clone();
    let out = f(&mut draft)?;
    wb_config::save(state.config_dir(), &draft)?;
    *guard = draft;
    Ok(out)
}

/// 配置落盘并释放锁之后，刷新热键 / 托盘菜单等派生状态（基于工作台工作区与热键）
pub fn refresh_integrations(app: &AppHandle, state: &AppState, rebuild_hotkeys: bool, rebuild_tray: bool) {
    let snapshot = state.lock_workbench().clone();
    if rebuild_hotkeys {
        let _errors = wb_hotkey::sync_hotkeys(app, &snapshot);
    }
    if rebuild_tray {
        if let Some(tray) = app.try_state::<tauri::tray::TrayIcon>() {
            if let Err(e) = crate::app::tray::rebuild_menu(&tray, &snapshot) {
                tracing::warn!("rebuild tray menu failed: {e}");
            }
        }
        if let Some(launcher) = app.try_state::<crate::modules::launcher::LauncherState>() {
            let actions = crate::modules::launcher::actions::workbench_actions(&snapshot);
            launcher.set_module_actions("workbench", actions);
        }
    }
}

pub fn normalize_opt_string(v: Option<String>) -> Option<String> {
    v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

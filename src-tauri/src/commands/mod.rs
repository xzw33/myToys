pub mod detect_cmd;
pub mod picker_cmd;
pub mod run_cmd;
pub mod settings_cmd;
pub mod transfer_cmd;
pub mod workspace_cmd;

use crate::core::{config, hotkey};
use crate::error::ApiError;
use crate::model::AppConfig;
use crate::state::AppState;
use tauri::{AppHandle, Manager};

/// 统一写入流程：克隆当前配置 → 修改克隆 → 落盘 → 成功后才替换内存中的配置。
/// 落盘失败时内存与磁盘保持一致，都是旧值。
pub fn update_config<T>(
    state: &AppState,
    f: impl FnOnce(&mut AppConfig) -> Result<T, ApiError>,
) -> Result<T, ApiError> {
    let mut guard = state.lock_config();
    let mut draft = guard.clone();
    let out = f(&mut draft)?;
    config::save(state.config_dir(), &draft)?;
    *guard = draft;
    Ok(out)
}

/// 配置落盘并释放锁之后，刷新热键 / 托盘菜单等派生状态
pub fn refresh_integrations(app: &AppHandle, state: &AppState, rebuild_hotkeys: bool, rebuild_tray: bool) {
    let snapshot = state.lock_config().clone();
    if rebuild_hotkeys {
        let errors = hotkey::rebuild_hotkeys(app, &snapshot);
        *state
            .startup
            .hotkey_errors
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = errors;
    }
    if rebuild_tray {
        if let Some(tray) = app.try_state::<tauri::tray::TrayIcon>() {
            if let Err(e) = crate::tray::rebuild_menu(&tray, &snapshot) {
                tracing::warn!("rebuild tray menu failed: {e}");
            }
        }
    }
}

pub fn normalize_opt_string(v: Option<String>) -> Option<String> {
    v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

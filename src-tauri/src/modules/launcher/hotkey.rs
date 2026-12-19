use crate::app::hotkey::{sync_module, HotkeyDef};
use crate::app::model::HotkeyError;
use crate::modules::launcher::model::LauncherConfig;
use tauri::AppHandle;

pub fn collect_hotkey_defs(config: &LauncherConfig) -> Vec<HotkeyDef> {
    let hk = config.settings.hotkey.trim();
    if hk.is_empty() {
        return Vec::new();
    }
    vec![HotkeyDef {
        module: "launcher",
        owner_id: "global".into(),
        owner_name: "快捷启动器".into(),
        hotkey: hk.to_string(),
    }]
}

pub fn sync_hotkeys(app: &AppHandle, config: &LauncherConfig) -> Vec<HotkeyError> {
    sync_module(app, "launcher", collect_hotkey_defs(config))
}

pub fn on_hotkey_triggered(app: &AppHandle) {
    crate::app::window::toggle_palette(app);
}

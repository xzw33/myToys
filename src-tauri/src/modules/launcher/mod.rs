pub mod actions;
pub mod calc;
pub mod clipboard;
pub mod commands;
pub mod config;
pub mod exec;
pub mod hotkey;
pub mod index;
pub mod matcher;
pub mod model;
pub mod search;
pub mod state;

pub use state::LauncherState;

use tauri::{AppHandle, Manager};

/// 将工作台工作区动作同步给启动器（启动与配置变更时调用）
pub fn actions_set_workbench_actions(app: &AppHandle, config: &crate::modules::workbench::model::WorkbenchConfig) {
    if let Some(state) = app.try_state::<LauncherState>() {
        state.set_module_actions("workbench", actions::workbench_actions(config));
    }
}

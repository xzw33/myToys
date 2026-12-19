use crate::app::hotkey::HotkeyRegistry;
use crate::app::model::{AppConfig, ConfigResetNotice, HotkeyError};
use crate::modules::workbench::model::{ActionStatus, RunSnapshot, WorkbenchConfig};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard};

pub struct RunHandle {
    pub run_id: String,
    pub workspace_id: String,
    pub cancelled: Arc<AtomicBool>,
    pub started_at: i64,
    pub total: u32,
    /// 供 get_active_runs 恢复显示；只保留每个动作的最新状态
    pub statuses: Mutex<Vec<ActionStatus>>,
}

impl RunHandle {
    pub fn upsert_status(&self, action_id: &str, status: &str, message: Option<String>) {
        let mut guard = self.statuses.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(existing) = guard.iter_mut().find(|s| s.action_id == action_id) {
            existing.status = status.to_string();
            existing.message = message;
        } else {
            guard.push(ActionStatus {
                action_id: action_id.to_string(),
                status: status.to_string(),
                message,
            });
        }
    }

    pub fn snapshot(&self) -> RunSnapshot {
        RunSnapshot {
            run_id: self.run_id.clone(),
            workspace_id: self.workspace_id.clone(),
            started_at: self.started_at,
            total: self.total,
            statuses: self.statuses.lock().unwrap_or_else(|e| e.into_inner()).clone(),
        }
    }
}

pub struct StartupInfo {
    pub app_reset_notice: Mutex<Option<ConfigResetNotice>>,
    pub workbench_reset_notice: Mutex<Option<ConfigResetNotice>>,
    pub hotkey_errors: Mutex<Vec<HotkeyError>>,
    pub config_dir: PathBuf,
    pub log_dir: PathBuf,
}

pub struct AppState {
    pub app_config: Mutex<AppConfig>,
    pub workbench_config: Mutex<WorkbenchConfig>,
    pub active_run: Mutex<Option<RunHandle>>,
    pub hotkeys: HotkeyRegistry,
    pub startup: StartupInfo,
}

impl AppState {
    pub fn new(
        app_config: AppConfig,
        workbench_config: WorkbenchConfig,
        app_reset_notice: Option<ConfigResetNotice>,
        workbench_reset_notice: Option<ConfigResetNotice>,
        hotkey_errors: Vec<HotkeyError>,
        config_dir: PathBuf,
        log_dir: PathBuf,
    ) -> Self {
        Self {
            app_config: Mutex::new(app_config),
            workbench_config: Mutex::new(workbench_config),
            active_run: Mutex::new(None),
            hotkeys: HotkeyRegistry::default(),
            startup: StartupInfo {
                app_reset_notice: Mutex::new(app_reset_notice),
                workbench_reset_notice: Mutex::new(workbench_reset_notice),
                hotkey_errors: Mutex::new(hotkey_errors),
                config_dir,
                log_dir,
            },
        }
    }

    pub fn lock_app_config(&self) -> MutexGuard<'_, AppConfig> {
        self.app_config.lock().unwrap_or_else(|e| {
            tracing::warn!("app config mutex poisoned, recovering");
            e.into_inner()
        })
    }

    pub fn lock_workbench(&self) -> MutexGuard<'_, WorkbenchConfig> {
        self.workbench_config.lock().unwrap_or_else(|e| {
            tracing::warn!("workbench config mutex poisoned, recovering");
            e.into_inner()
        })
    }

    pub fn lock_active(&self) -> MutexGuard<'_, Option<RunHandle>> {
        self.active_run.lock().unwrap_or_else(|e| {
            tracing::warn!("active_run mutex poisoned, recovering");
            e.into_inner()
        })
    }

    pub fn config_dir(&self) -> &std::path::Path {
        &self.startup.config_dir
    }

    pub fn log_dir(&self) -> &std::path::Path {
        &self.startup.log_dir
    }

    pub fn runs_dir(&self) -> PathBuf {
        self.startup.log_dir.join("workbench").join("runs")
    }
}

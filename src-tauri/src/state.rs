use crate::model::{ActionStatus, AppConfig, ConfigResetNotice, HotkeyError, RunSnapshot};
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
    pub reset_notice: Mutex<Option<ConfigResetNotice>>,
    pub hotkey_errors: Mutex<Vec<HotkeyError>>,
    pub config_dir: PathBuf,
    pub log_dir: PathBuf,
}

pub struct AppState {
    pub config: Mutex<AppConfig>,
    pub active_run: Mutex<Option<RunHandle>>,
    pub startup: StartupInfo,
}

impl AppState {
    pub fn new(
        config: AppConfig,
        reset_notice: Option<ConfigResetNotice>,
        hotkey_errors: Vec<HotkeyError>,
        config_dir: PathBuf,
        log_dir: PathBuf,
    ) -> Self {
        Self {
            config: Mutex::new(config),
            active_run: Mutex::new(None),
            startup: StartupInfo {
                reset_notice: Mutex::new(reset_notice),
                hotkey_errors: Mutex::new(hotkey_errors),
                config_dir,
                log_dir,
            },
        }
    }

    pub fn lock_config(&self) -> MutexGuard<'_, AppConfig> {
        self.config.lock().unwrap_or_else(|e| {
            tracing::warn!("config mutex poisoned, recovering");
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
        self.startup.log_dir.join("runs")
    }
}

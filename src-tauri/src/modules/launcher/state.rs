use crate::app::model::ConfigResetNotice;
use crate::modules::launcher::actions::PaletteAction;
use crate::modules::launcher::model::{IndexStatus, LauncherConfig};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, RwLock};

#[derive(Debug, Clone)]
pub struct AppEntry {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub path: String,
    pub args: Option<Vec<String>>,
    pub source: AppSource,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppSource {
    StartMenu,
    AppPath,
    Alias,
}

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub path: String,
    pub name_lower: String,
    pub dir_lower: String,
}

pub struct LauncherState {
    pub config: Mutex<LauncherConfig>,
    pub startup_reset_notice: Mutex<Option<ConfigResetNotice>>,
    pub apps: RwLock<Vec<AppEntry>>,
    pub files: RwLock<Vec<FileEntry>>,
    pub recent_files: RwLock<Vec<FileEntry>>,
    pub actions: RwLock<Vec<PaletteAction>>,
    pub apps_ready: AtomicBool,
    pub files_building: AtomicBool,
    pub files_indexed: AtomicU32,
}

impl LauncherState {
    pub fn new(config: LauncherConfig, reset_notice: Option<ConfigResetNotice>) -> Self {
        Self {
            config: Mutex::new(config),
            startup_reset_notice: Mutex::new(reset_notice),
            apps: RwLock::new(Vec::new()),
            files: RwLock::new(Vec::new()),
            recent_files: RwLock::new(Vec::new()),
            actions: RwLock::new(Vec::new()),
            apps_ready: AtomicBool::new(false),
            files_building: AtomicBool::new(false),
            files_indexed: AtomicU32::new(0),
        }
    }

    pub fn lock_config(&self) -> MutexGuard<'_, LauncherConfig> {
        self.config.lock().unwrap_or_else(|e| {
            tracing::warn!("launcher config mutex poisoned, recovering");
            e.into_inner()
        })
    }

    pub fn snapshot(&self) -> LauncherConfig {
        self.lock_config().clone()
    }

    pub fn index_status(&self) -> IndexStatus {
        IndexStatus {
            apps_ready: self.apps_ready.load(Ordering::SeqCst),
            files_building: self.files_building.load(Ordering::SeqCst),
            files_indexed: self.files_indexed.load(Ordering::SeqCst),
        }
    }

    /// 整体替换某模块贡献的动作，不影响其他模块
    pub fn set_module_actions(&self, module: &str, actions: Vec<PaletteAction>) {
        let mut guard = self.actions.write().unwrap_or_else(|e| e.into_inner());
        guard.retain(|a| a.module != module);
        guard.extend(actions);
    }

    pub fn action_target(&self, module: &str, action_id: &str) -> Option<PaletteAction> {
        let guard = self.actions.read().unwrap_or_else(|e| e.into_inner());
        guard
            .iter()
            .find(|a| a.module == module && a.action_id == action_id)
            .cloned()
    }
}

use crate::app::model::ConfigResetNotice;
use crate::modules::picker::capture::Snapshot;
use crate::modules::picker::model::{PickerConfig, SnapshotMeta};
use std::sync::{Mutex, MutexGuard};

pub struct PickerSession {
    pub snapshot: Snapshot,
    pub foreground_hwnd: isize,
    pub png_cache: Vec<u8>,
    pub started_at: i64,
}

impl PickerSession {
    pub fn meta(&self) -> SnapshotMeta {
        SnapshotMeta {
            origin_x: self.snapshot.origin_x,
            origin_y: self.snapshot.origin_y,
            width: self.snapshot.width,
            height: self.snapshot.height,
        }
    }
}

pub struct PickerState {
    pub config: Mutex<PickerConfig>,
    pub startup_reset_notice: Mutex<Option<ConfigResetNotice>>,
    pub session: Mutex<Option<PickerSession>>,
}

impl PickerState {
    pub fn new(config: PickerConfig, reset_notice: Option<ConfigResetNotice>) -> Self {
        Self {
            config: Mutex::new(config),
            startup_reset_notice: Mutex::new(reset_notice),
            session: Mutex::new(None),
        }
    }

    pub fn lock_config(&self) -> MutexGuard<'_, PickerConfig> {
        self.config.lock().unwrap_or_else(|e| {
            tracing::warn!("picker config mutex poisoned, recovering");
            e.into_inner()
        })
    }

    pub fn snapshot(&self) -> PickerConfig {
        self.lock_config().clone()
    }

    pub fn current_session(&self) -> MutexGuard<'_, Option<PickerSession>> {
        self.session.lock().unwrap_or_else(|e| {
            tracing::warn!("picker session mutex poisoned, recovering");
            e.into_inner()
        })
    }
}

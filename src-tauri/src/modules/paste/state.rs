use crate::app::model::ConfigResetNotice;
use crate::modules::paste::history;
use crate::modules::paste::model::{ClipboardSnapshot, PasteConfig, SavedHistoryItem};
use std::sync::atomic::AtomicU32;
use std::sync::{Mutex, MutexGuard};

pub struct PasteSession {
    pub session_id: String,
    pub target_hwnd: isize,
    pub created_at: i64,
}

#[derive(Clone)]
pub struct HistoryEntry {
    pub id: String,
    pub snapshot: ClipboardSnapshot,
    pub preview: String,
    pub preview_truncated: bool,
    pub created_at: i64,
    pub saved: bool,
    pub saved_at: Option<i64>,
    pub hash: u64,
}

pub struct PasteState {
    pub config: Mutex<PasteConfig>,
    pub startup_reset_notice: Mutex<Option<ConfigResetNotice>>,
    pub session: Mutex<Option<PasteSession>>,
    /// 剪贴板历史，按最近使用/复制时间从新到旧排序。
    /// 未保存的条目只存在于内存中，软件退出后自然清理；已保存条目持久化到 modules/paste_saved.json。
    pub history: Mutex<Vec<HistoryEntry>>,
    /// 标记本程序主动写入剪贴板的序列号，避免被剪贴板监听线程重复记录
    pub suppress_seq: AtomicU32,
}

impl PasteState {
    pub fn new(
        config: PasteConfig,
        reset_notice: Option<ConfigResetNotice>,
        saved: Vec<SavedHistoryItem>,
    ) -> Self {
        let entries: Vec<HistoryEntry> = saved
            .into_iter()
            .map(|item| history::entry_from_saved(item, &config.settings))
            .collect();
        Self {
            config: Mutex::new(config),
            startup_reset_notice: Mutex::new(reset_notice),
            session: Mutex::new(None),
            history: Mutex::new(entries),
            suppress_seq: AtomicU32::new(0),
        }
    }

    pub fn lock_config(&self) -> MutexGuard<'_, PasteConfig> {
        self.config.lock().unwrap_or_else(|e| {
            tracing::warn!("paste config mutex poisoned, recovering");
            e.into_inner()
        })
    }

    pub fn snapshot(&self) -> PasteConfig {
        self.lock_config().clone()
    }

    pub fn current_session(&self) -> MutexGuard<'_, Option<PasteSession>> {
        self.session.lock().unwrap_or_else(|e| {
            tracing::warn!("paste session mutex poisoned, recovering");
            e.into_inner()
        })
    }

    pub fn lock_history(&self) -> MutexGuard<'_, Vec<HistoryEntry>> {
        self.history.lock().unwrap_or_else(|e| {
            tracing::warn!("paste history mutex poisoned, recovering");
            e.into_inner()
        })
    }
}

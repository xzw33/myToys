use crate::app::module_store::{self, LoadedModule};
use crate::error::ApiError;
use crate::modules::paste::model::{
    PasteConfig, SavedHistoryFile, PASTE_CONFIG_VERSION, SAVED_HISTORY_VERSION,
};
use std::path::{Path, PathBuf};

pub const MODULE_ID: &str = "paste";
pub const SAVED_HISTORY_MODULE_ID: &str = "paste_saved";

pub fn config_file(dir: &Path) -> PathBuf {
    module_store::module_file(dir, MODULE_ID)
}

pub fn saved_history_file(dir: &Path) -> PathBuf {
    module_store::module_file(dir, SAVED_HISTORY_MODULE_ID)
}

fn validate_config(config: &PasteConfig) -> Result<(), String> {
    if !matches!(config.settings.json_mode.as_str(), "pretty2" | "pretty4" | "minify") {
        return Err("jsonMode 非法".into());
    }
    Ok(())
}

pub fn load(dir: &Path) -> LoadedModule<PasteConfig> {
    let mut loaded = module_store::load_module(dir, MODULE_ID, PASTE_CONFIG_VERSION, validate_config);
    // 旧版本字段（快捷键、AI 辅助）已移除，读取时清理掉并回写，避免继续留在配置文件里
    let removed_hotkey = loaded.config.settings.extra.remove("hotkey").is_some();
    let removed_ai = loaded.config.settings.extra.remove("ai").is_some();
    if removed_hotkey || removed_ai {
        if let Err(e) = save(dir, &loaded.config) {
            tracing::warn!("rewrite cleaned paste config failed: {e}");
        }
    }
    loaded
}

pub fn save(dir: &Path, config: &PasteConfig) -> Result<Option<PathBuf>, ApiError> {
    module_store::save_module(dir, MODULE_ID, config)
}

pub fn load_saved(dir: &Path) -> LoadedModule<SavedHistoryFile> {
    let mut loaded = module_store::load_module(
        dir,
        SAVED_HISTORY_MODULE_ID,
        SAVED_HISTORY_VERSION,
        |_: &SavedHistoryFile| Ok(()),
    );
    // 过滤明显损坏的条目，避免单条坏数据影响整个已保存列表
    loaded.config.items.retain(|item| {
        !item.id.is_empty()
            && item.snapshot.has_text_or_html()
            && !item.snapshot.too_large
    });
    loaded
}

pub fn save_saved(dir: &Path, file: &SavedHistoryFile) -> Result<Option<PathBuf>, ApiError> {
    module_store::save_module(dir, SAVED_HISTORY_MODULE_ID, file)
}

/// AI 辅助功能已移除：启动时清理旧版本可能保存在 Windows 凭据管理器中的 API Key。
/// 不存在时静默忽略。
pub fn purge_legacy_ai_key() {
    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::Security::Credentials::{CredDeleteW, CRED_TYPE_GENERIC};
        let target: Vec<u16> = "mytoys.paste.ai\0".encode_utf16().collect();
        let _ = unsafe { CredDeleteW(PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, 0) };
    }
}

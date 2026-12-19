use crate::app::module_store::{self, LoadedModule};
use crate::error::ApiError;
use crate::modules::picker::model::{PickerConfig, PICKER_CONFIG_VERSION};
use std::path::{Path, PathBuf};

pub const MODULE_ID: &str = "picker";

pub fn config_file(dir: &Path) -> PathBuf {
    module_store::module_file(dir, MODULE_ID)
}

fn validate_config(config: &PickerConfig) -> Result<(), String> {
    if !matches!(config.settings.copy_format.as_str(), "hex" | "rgb" | "hsl") {
        return Err("copyFormat 非法".into());
    }
    Ok(())
}

pub fn load(dir: &Path) -> LoadedModule<PickerConfig> {
    let mut loaded = module_store::load_module(dir, MODULE_ID, PICKER_CONFIG_VERSION, validate_config);
    // 取色快捷键功能已移除，读取旧配置时清理掉 hotkey 字段并回写
    if loaded.config.settings.extra.remove("hotkey").is_some() {
        if let Err(e) = save(dir, &loaded.config) {
            tracing::warn!("rewrite cleaned picker config failed: {e}");
        }
    }
    loaded
}

pub fn save(dir: &Path, config: &PickerConfig) -> Result<Option<PathBuf>, ApiError> {
    module_store::save_module(dir, MODULE_ID, config)
}

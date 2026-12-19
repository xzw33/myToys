use crate::app::module_store::{self, LoadedModule};
use crate::error::ApiError;
use crate::modules::launcher::model::{LauncherConfig, LAUNCHER_CONFIG_VERSION};
use std::path::{Path, PathBuf};

pub const MODULE_ID: &str = "launcher";

pub fn config_file(dir: &Path) -> PathBuf {
    module_store::module_file(dir, MODULE_ID)
}

fn validate_config(config: &LauncherConfig) -> Result<(), String> {
    if config.settings.engines.is_empty() {
        return Err("搜索引擎列表不能为空".into());
    }
    for e in &config.settings.engines {
        if e.id.trim().is_empty() || e.name.trim().is_empty() {
            return Err("搜索引擎 id / 名称不能为空".into());
        }
        if !e.url_template.starts_with("http://") && !e.url_template.starts_with("https://") {
            return Err("搜索引擎 URL 模板必须以 http:// 或 https:// 开头".into());
        }
        if !e.url_template.contains("{query}") {
            return Err("搜索引擎 URL 模板必须包含 {query}".into());
        }
    }
    Ok(())
}

pub fn load(dir: &Path) -> LoadedModule<LauncherConfig> {
    module_store::load_module(dir, MODULE_ID, LAUNCHER_CONFIG_VERSION, validate_config)
}

pub fn save(dir: &Path, config: &LauncherConfig) -> Result<Option<PathBuf>, ApiError> {
    module_store::save_module(dir, MODULE_ID, config)
}

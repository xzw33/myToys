use crate::app::config as app_config;
use crate::app::model::{self, AppConfig, APP_CONFIG_VERSION};
use crate::app::module_store::{self, LoadedModule};
use crate::error::ApiError;
use crate::modules::workbench::model::{WorkbenchConfig, WORKBENCH_CONFIG_VERSION};
use crate::modules::workbench::validate;
use chrono::Local;
use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub const MODULE_ID: &str = "workbench";

/// 工作台模块配置文件：{app_config_dir}/modules/workbench.json
pub fn config_file(dir: &Path) -> PathBuf {
    module_store::module_file(dir, MODULE_ID)
}

pub fn backup_dir(dir: &Path) -> PathBuf {
    module_store::backup_dir(dir)
}

/// 读取工作台模块配置；损坏 / 版本过新只重置工作台，不影响应用配置与其他模块。
pub fn load(dir: &Path) -> LoadedModule<WorkbenchConfig> {
    module_store::load_module(dir, MODULE_ID, WORKBENCH_CONFIG_VERSION, validate::validate_workbench_structure)
}

/// 保存工作台模块配置；写入前自动备份到 backup/workbench-*.json。
pub fn save(dir: &Path, config: &WorkbenchConfig) -> Result<Option<PathBuf>, ApiError> {
    module_store::save_module(dir, MODULE_ID, config)
}

/// 旧版单文件 config.json（顶层含 workspaces）一次性迁移：
/// 1. 原文件备份为 backup/config-legacy-v1-{ts}.json；
/// 2. 通用设置 → AppSettings，工作台专属设置 → WorkbenchSettings；
/// 3. 写出 modules/workbench.json；
/// 4. 写出新的 config.json。
pub fn migrate_legacy(dir: &Path, value: &Value) -> Result<AppConfig, String> {
    let obj = value.as_object().ok_or_else(|| "旧配置不是 JSON 对象".to_string())?;
    let workspaces = obj.get("workspaces").cloned().ok_or_else(|| "旧配置缺少 workspaces".to_string())?;
    if !workspaces.is_array() {
        return Err("旧配置的 workspaces 不是数组".into());
    }
    let old_settings = obj
        .get("settings")
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();

    const APP_KEYS: [&str; 6] = [
        "startMinimized",
        "startInTray",
        "closeToTray",
        "autoStart",
        "theme",
        "logRetentionDays",
    ];

    let mut app_settings_map = Map::new();
    let mut wb_settings_map = Map::new();
    for (k, v) in &old_settings {
        if APP_KEYS.contains(&k.as_str()) {
            app_settings_map.insert(k.clone(), v.clone());
        } else {
            // continueOnError / showWindowOnHotkey / lastWorkspaceId 及未知设置项都归工作台
            wb_settings_map.insert(k.clone(), v.clone());
        }
    }

    let mut wb_map = Map::new();
    wb_map.insert("version".into(), json!(WORKBENCH_CONFIG_VERSION));
    wb_map.insert("settings".into(), Value::Object(wb_settings_map));
    wb_map.insert("workspaces".into(), workspaces);
    // 旧配置顶层的未知字段保留到工作台模块配置（flatten extra）
    for (k, v) in obj {
        if !matches!(k.as_str(), "version" | "workspaces" | "settings") {
            wb_map.insert(k.clone(), v.clone());
        }
    }

    let wb_config: WorkbenchConfig = serde_json::from_value(Value::Object(wb_map))
        .map_err(|e| format!("旧配置转换为工作台配置失败：{e}"))?;
    validate::validate_workbench_structure(&wb_config)?;

    let app_settings: model::AppSettings = serde_json::from_value(Value::Object(app_settings_map))
        .map_err(|e| format!("旧配置转换应用设置失败：{e}"))?;
    let app_config = AppConfig {
        version: APP_CONFIG_VERSION,
        last_module: None,
        settings: app_settings,
        extra: Default::default(),
    };

    // 1. 备份旧版单文件
    let bdir = module_store::backup_dir(dir);
    fs::create_dir_all(&bdir).map_err(|e| format!("创建备份目录失败：{e}"))?;
    let original_file = app_config::config_file(dir);
    let ts = Local::now().format("%Y%m%d-%H%M%S").to_string();
    let mut legacy_backup = bdir.join(format!("config-legacy-v1-{ts}.json"));
    let mut n = 1;
    while legacy_backup.exists() {
        legacy_backup = bdir.join(format!("config-legacy-v1-{ts}-{n}.json"));
        n += 1;
    }
    fs::copy(&original_file, &legacy_backup).map_err(|e| format!("备份旧版配置失败：{e}"))?;

    // 2. 先写出工作台模块配置，再写出新的应用配置
    save(dir, &wb_config).map_err(|e| e.message)?;
    app_config::save(dir, &app_config).map_err(|e| e.message)?;

    Ok(app_config)
}

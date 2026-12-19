use crate::app::model::{AppConfig, APP_CONFIG_VERSION};
use crate::app::module_store::{self, LoadedModule};
use crate::error::ApiError;
use chrono::Local;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Runtime};

/// 开机自启：以配置为准与 autostart 插件的系统状态对齐。失败只记日志，不阻断。
pub fn sync_autostart<R: Runtime>(app: &AppHandle<R>, enabled: bool) {
    use tauri_plugin_autostart::ManagerExt;
    let manager = app.autolaunch();
    let result = if enabled { manager.enable() } else { manager.disable() };
    if let Err(e) = result {
        tracing::warn!("autostart sync failed (enabled={enabled}): {e}");
    }
}

pub fn config_file(dir: &Path) -> PathBuf {
    dir.join("config.json")
}

pub fn backup_dir(dir: &Path) -> PathBuf {
    module_store::backup_dir(dir)
}

fn write_err(e: impl Into<anyhow::Error>) -> ApiError {
    module_store::write_err(e)
}

/// 读取应用配置。若检测到旧版单文件配置（顶层含 workspaces），先拆分迁移；
/// 读取失败 / 损坏 / 版本过新时，原文件改名保存，以默认配置启动。
pub fn load(dir: &Path) -> LoadedModule<AppConfig> {
    let file = config_file(dir);
    if !file.exists() {
        let config = AppConfig::default();
        if let Err(e) = save(dir, &config) {
            tracing::warn!("write default app config failed: {e}");
        }
        return LoadedModule { config, reset_notice: None };
    }

    let text = match fs::read_to_string(&file) {
        Ok(t) => t,
        Err(e) => {
            tracing::warn!("app config read failed: {e}");
            return recover(dir, "readFailed", "corrupt");
        }
    };

    let mut value: Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => {
            tracing::warn!("app config parse failed: {e}");
            return recover(dir, "parseFailed", "corrupt");
        }
    };
    if !value.is_object() {
        return recover(dir, "parseFailed", "corrupt");
    }

    // 旧版单文件配置：顶层存在 workspaces 数组
    if value.get("workspaces").map(|v| v.is_array()).unwrap_or(false) {
        match crate::modules::workbench::config::migrate_legacy(dir, &value) {
            Ok(config) => {
                tracing::info!("legacy single-file config migrated to app + workbench module files");
                return LoadedModule { config, reset_notice: None };
            }
            Err(msg) => {
                tracing::warn!("legacy config migration failed: {msg}");
                return recover(dir, "parseFailed", "corrupt");
            }
        }
    }

    let version = match value.get("version") {
        Some(v) => match v.as_u64() {
            Some(n) => n as u32,
            None => return recover(dir, "parseFailed", "corrupt"),
        },
        None => APP_CONFIG_VERSION,
    };

    if version > APP_CONFIG_VERSION {
        tracing::warn!("app config version {version} newer than supported {APP_CONFIG_VERSION}");
        return recover(dir, "newerVersion", "newer-version");
    }
    if version < APP_CONFIG_VERSION {
        // 应用配置版本迁移表（目前无步骤），仅更新版本号
        value["version"] = serde_json::json!(APP_CONFIG_VERSION);
    }

    let config: AppConfig = match serde_json::from_value(value) {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!("app config deserialize failed: {e}");
            return recover(dir, "parseFailed", "corrupt");
        }
    };

    LoadedModule { config, reset_notice: None }
}

fn recover(dir: &Path, reason: &str, suffix: &str) -> LoadedModule<AppConfig> {
    let file = config_file(dir);
    let ts = Local::now().timestamp_millis();
    let target = dir.join(format!("config.{suffix}.{ts}.json"));
    let backup_path = match fs::rename(&file, &target) {
        Ok(()) => target.to_string_lossy().to_string(),
        Err(e) => {
            tracing::warn!("rename broken app config failed: {e}");
            file.to_string_lossy().to_string()
        }
    };
    let config = AppConfig::default();
    if let Err(e) = save(dir, &config) {
        tracing::warn!("write default app config after reset failed: {e}");
    }
    LoadedModule {
        config,
        reset_notice: Some(crate::app::model::ConfigResetNotice {
            reason: reason.to_string(),
            backup_path,
        }),
    }
}

/// 原子写入应用配置：先写 config.json.tmp，再 rename。
/// 写入前把上一版本备份到 backup/app-{yyyyMMdd-HHmmss}.json，保留最近 10 份。
pub fn save(dir: &Path, config: &AppConfig) -> Result<Option<PathBuf>, ApiError> {
    fs::create_dir_all(dir).map_err(write_err)?;
    let file = config_file(dir);
    let backup = module_store::backup_existing_file(dir, &file, "app", || {
        format!("app-{}", module_store::stamp())
    })?;
    let json = serde_json::to_string_pretty(config)
        .map_err(|e| ApiError::with_source("CONFIG_WRITE_FAILED", "配置序列化失败", e))?;
    let tmp = dir.join("config.json.tmp");
    if let Err(e) = fs::write(&tmp, json.as_bytes()) {
        let _ = fs::remove_file(&tmp);
        return Err(write_err(e));
    }
    if let Err(e) = fs::rename(&tmp, &file) {
        let _ = fs::remove_file(&tmp);
        return Err(write_err(e));
    }
    Ok(backup)
}

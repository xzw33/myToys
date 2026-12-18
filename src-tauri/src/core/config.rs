use crate::core::validate;
use crate::error::ApiError;
use crate::model::{AppConfig, ConfigResetNotice, CONFIG_VERSION};
use chrono::Local;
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

pub struct LoadedConfig {
    pub config: AppConfig,
    pub reset_notice: Option<ConfigResetNotice>,
}

pub fn config_file(dir: &Path) -> PathBuf {
    dir.join("config.json")
}

pub fn backup_dir(dir: &Path) -> PathBuf {
    dir.join("backup")
}

fn stamp() -> String {
    Local::now().format("%Y%m%d-%H%M%S").to_string()
}

fn write_err(e: impl Into<anyhow::Error>) -> ApiError {
    ApiError::with_source("CONFIG_WRITE_FAILED", "配置写入失败", e)
}

/// 读取配置。读取失败 / 损坏 / 版本过新时，原文件改名保存，以默认配置启动。
pub fn load(dir: &Path) -> LoadedConfig {
    let file = config_file(dir);
    if !file.exists() {
        let config = AppConfig::default();
        if let Err(e) = save(dir, &config) {
            tracing::warn!("write default config failed: {e}");
        }
        return LoadedConfig { config, reset_notice: None };
    }

    let text = match fs::read_to_string(&file) {
        Ok(t) => t,
        Err(e) => {
            tracing::warn!("config read failed: {e}");
            return recover(dir, "readFailed", "corrupt");
        }
    };

    let mut value: serde_json::Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => {
            tracing::warn!("config parse failed: {e}");
            return recover(dir, "parseFailed", "corrupt");
        }
    };
    if !value.is_object() {
        return recover(dir, "parseFailed", "corrupt");
    }

    let version = match value.get("version") {
        Some(v) => match v.as_u64() {
            Some(n) => n as u32,
            None => return recover(dir, "parseFailed", "corrupt"),
        },
        None => CONFIG_VERSION,
    };

    if version > CONFIG_VERSION {
        tracing::warn!("config version {version} newer than supported {CONFIG_VERSION}");
        return recover(dir, "newerVersion", "newer-version");
    }

    let mut migrated = false;
    let mut current = version;
    while current < CONFIG_VERSION {
        match migrate_step(&mut value, current) {
            Some(next) => {
                current = next;
                migrated = true;
            }
            None => {
                current = CONFIG_VERSION;
                value["version"] = serde_json::json!(CONFIG_VERSION);
                migrated = true;
            }
        }
    }

    let config: AppConfig = match serde_json::from_value(value) {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!("config deserialize failed: {e}");
            return recover(dir, "parseFailed", "corrupt");
        }
    };

    if let Err(msg) = validate::validate_config_structure(&config) {
        tracing::warn!("config structure invalid: {msg}");
        return recover(dir, "parseFailed", "corrupt");
    }

    if migrated {
        if let Err(e) = save(dir, &config) {
            tracing::warn!("write migrated config failed: {e}");
        }
    }

    LoadedConfig { config, reset_notice: None }
}

/// 版本迁移表。目前 CONFIG_VERSION = 1，没有迁移步骤。
fn migrate_step(_value: &mut serde_json::Value, _from: u32) -> Option<u32> {
    None
}

fn recover(dir: &Path, reason: &str, suffix: &str) -> LoadedConfig {
    let file = config_file(dir);
    let ts = Local::now().timestamp_millis();
    let target = dir.join(format!("config.{suffix}.{ts}.json"));
    let backup_path = match fs::rename(&file, &target) {
        Ok(()) => target.to_string_lossy().to_string(),
        Err(e) => {
            tracing::warn!("rename broken config failed: {e}");
            file.to_string_lossy().to_string()
        }
    };
    let config = AppConfig::default();
    if let Err(e) = save(dir, &config) {
        tracing::warn!("write default config after reset failed: {e}");
    }
    LoadedConfig {
        config,
        reset_notice: Some(ConfigResetNotice { reason: reason.to_string(), backup_path }),
    }
}

/// 原子写入：先写 config.json.tmp，再 rename 覆盖 config.json。
/// 写入前把上一版本备份到 backup/config-{yyyyMMdd-HHmmss}.json，保留最近 10 份。
/// 返回上一版本的备份路径（首次写入时为 None）。
pub fn save(dir: &Path, config: &AppConfig) -> Result<Option<PathBuf>, ApiError> {
    fs::create_dir_all(dir).map_err(write_err)?;
    let backup = backup_existing(dir)?;
    let json = serde_json::to_string_pretty(config)
        .map_err(|e| ApiError::with_source("CONFIG_WRITE_FAILED", "配置序列化失败", e))?;
    let tmp = dir.join("config.json.tmp");
    let file = config_file(dir);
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

/// 把当前 config.json 复制到 backup/，保留最近 10 份
pub fn backup_existing(dir: &Path) -> Result<Option<PathBuf>, ApiError> {
    let file = config_file(dir);
    if !file.exists() {
        return Ok(None);
    }
    let bdir = backup_dir(dir);
    fs::create_dir_all(&bdir).map_err(write_err)?;
    let base = format!("config-{}", stamp());
    let mut candidate = bdir.join(format!("{base}.json"));
    let mut n = 1;
    while candidate.exists() {
        candidate = bdir.join(format!("{base}-{n}.json"));
        n += 1;
    }
    fs::copy(&file, &candidate).map_err(write_err)?;
    prune_backups(&bdir);
    Ok(Some(candidate))
}

pub fn prune_backups(bdir: &Path) {
    let Ok(entries) = fs::read_dir(bdir) else { return };
    let mut names: Vec<(String, u64, PathBuf)> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            if !(name.starts_with("config-") && name.ends_with(".json")) {
                return None;
            }
            let stem = name.trim_start_matches("config-").trim_end_matches(".json");
            // 名称形如 {yyyyMMdd-HHmmss} 或 {yyyyMMdd-HHmmss}-{序号}（同一秒多次备份）
            let (ts, seq) = match stem.rsplit_once('-') {
                Some((head, tail)) if !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit()) && tail.len() <= 3 => {
                    (head.to_string(), tail.parse::<u64>().unwrap_or(0))
                }
                _ => (stem.to_string(), 0),
            };
            Some((ts, seq, e.path()))
        })
        .collect();
    names.sort_by(|a, b| (a.0.as_str(), a.1).cmp(&(b.0.as_str(), b.1)));
    if names.len() > 10 {
        for (_, _, path) in names.iter().take(names.len() - 10) {
            let _ = fs::remove_file(path);
        }
    }
}

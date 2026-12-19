use crate::app::model::ConfigResetNotice;
use crate::error::ApiError;
use chrono::Local;
use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

/// 模块配置加载结果：配置本体 + 该模块独立的损坏/版本重置提示。
pub struct LoadedModule<T> {
    pub config: T,
    pub reset_notice: Option<ConfigResetNotice>,
}

pub fn modules_dir(dir: &Path) -> PathBuf {
    dir.join("modules")
}

pub fn module_file(dir: &Path, module_id: &str) -> PathBuf {
    modules_dir(dir).join(format!("{module_id}.json"))
}

pub fn backup_dir(dir: &Path) -> PathBuf {
    dir.join("backup")
}

pub fn stamp() -> String {
    Local::now().format("%Y%m%d-%H%M%S").to_string()
}

pub fn write_err(e: impl Into<anyhow::Error>) -> ApiError {
    ApiError::with_source("CONFIG_WRITE_FAILED", "配置写入失败", e)
}

fn parse_version(value: &Value, fallback: u32) -> Result<u32, ()> {
    match value.get("version") {
        None => Ok(fallback),
        Some(v) => v.as_u64().map(|n| n as u32).ok_or(()),
    }
}

/// 加载模块配置文件 modules/{module_id}.json：
/// - 不存在：写入默认配置；
/// - 读取/解析/结构校验失败：原文件改名为 modules/{id}.corrupt.{ts}.json，仅重置该模块；
/// - 版本过新：改名为 modules/{id}.newer-version.{ts}.json，仅重置该模块；
/// - 版本较旧：更新版本号（目前无迁移步骤）。
pub fn load_module<T, V>(dir: &Path, module_id: &str, version: u32, validate: V) -> LoadedModule<T>
where
    T: Serialize + DeserializeOwned + Default,
    V: Fn(&T) -> Result<(), String>,
{
    let file = module_file(dir, module_id);
    if !file.exists() {
        let config = T::default();
        if let Err(e) = save_module(dir, module_id, &config) {
            tracing::warn!("write default module config failed ({module_id}): {e}");
        }
        return LoadedModule { config, reset_notice: None };
    }

    let text = match fs::read_to_string(&file) {
        Ok(t) => t,
        Err(e) => {
            tracing::warn!("module config read failed ({module_id}): {e}");
            return recover_module(dir, module_id, "readFailed", "corrupt");
        }
    };
    let mut value: Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => {
            tracing::warn!("module config parse failed ({module_id}): {e}");
            return recover_module(dir, module_id, "parseFailed", "corrupt");
        }
    };
    if !value.is_object() {
        return recover_module(dir, module_id, "parseFailed", "corrupt");
    }

    let file_version = match parse_version(&value, version) {
        Ok(v) => v,
        Err(()) => return recover_module(dir, module_id, "parseFailed", "corrupt"),
    };
    if file_version > version {
        tracing::warn!("module config version {file_version} newer than supported {version} ({module_id})");
        return recover_module(dir, module_id, "newerVersion", "newer-version");
    }
    if file_version < version {
        // 模块版本迁移表：当前所有模块版本为 1，无迁移步骤
        value["version"] = serde_json::json!(version);
    }

    let config: T = match serde_json::from_value(value) {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!("module config deserialize failed ({module_id}): {e}");
            return recover_module(dir, module_id, "parseFailed", "corrupt");
        }
    };
    if let Err(msg) = validate(&config) {
        tracing::warn!("module config structure invalid ({module_id}): {msg}");
        return recover_module(dir, module_id, "parseFailed", "corrupt");
    }

    LoadedModule { config, reset_notice: None }
}

fn recover_module<T>(dir: &Path, module_id: &str, reason: &str, suffix: &str) -> LoadedModule<T>
where
    T: Serialize + DeserializeOwned + Default,
{
    let file = module_file(dir, module_id);
    let ts = Local::now().timestamp_millis();
    let target = modules_dir(dir).join(format!("{module_id}.{suffix}.{ts}.json"));
    let backup_path = match fs::rename(&file, &target) {
        Ok(()) => target.to_string_lossy().to_string(),
        Err(e) => {
            tracing::warn!("rename broken module config failed ({module_id}): {e}");
            file.to_string_lossy().to_string()
        }
    };
    let config = T::default();
    if let Err(e) = save_module(dir, module_id, &config) {
        tracing::warn!("write default module config after reset failed ({module_id}): {e}");
    }
    LoadedModule {
        config,
        reset_notice: Some(ConfigResetNotice { reason: reason.to_string(), backup_path }),
    }
}

/// 原子写入模块配置：先写 modules/{id}.json.tmp，再 rename。
/// 写入前把上一版本备份到 backup/{id}-{stamp}.json，按前缀各自保留最近 10 份。
pub fn save_module<T: Serialize>(dir: &Path, module_id: &str, config: &T) -> Result<Option<PathBuf>, ApiError> {
    let mdir = modules_dir(dir);
    fs::create_dir_all(&mdir).map_err(write_err)?;
    let file = module_file(dir, module_id);
    let backup = backup_existing_file(dir, &file, module_id, || format!("{module_id}-{}", stamp()))?;
    let json = serde_json::to_string_pretty(config)
        .map_err(|e| ApiError::with_source("CONFIG_WRITE_FAILED", "配置序列化失败", e))?;
    let tmp = mdir.join(format!("{module_id}.json.tmp"));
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

/// 把现有文件复制到 backup/{base}.json，并按前缀保留最近 10 份。
pub fn backup_existing_file(
    dir: &Path,
    file: &Path,
    prefix: &str,
    base_name: impl Fn() -> String,
) -> Result<Option<PathBuf>, ApiError> {
    if !file.exists() {
        return Ok(None);
    }
    let bdir = backup_dir(dir);
    fs::create_dir_all(&bdir).map_err(write_err)?;
    let base = base_name();
    let mut candidate = bdir.join(format!("{base}.json"));
    let mut n = 1;
    while candidate.exists() {
        candidate = bdir.join(format!("{base}-{n}.json"));
        n += 1;
    }
    fs::copy(file, &candidate).map_err(write_err)?;
    prune_backups(&bdir, prefix);
    Ok(Some(candidate))
}

/// 只清理以 {prefix}- 开头的备份，保留最新 10 份；不同文件的备份互不影响。
pub fn prune_backups(bdir: &Path, prefix: &str) {
    let Ok(entries) = fs::read_dir(bdir) else { return };
    let head_prefix = format!("{prefix}-");
    let mut names: Vec<(String, u64, PathBuf)> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            if !(name.starts_with(&head_prefix) && name.ends_with(".json")) {
                return None;
            }
            let stem = name.trim_start_matches(&head_prefix).trim_end_matches(".json");
            let (ts, seq) = match stem.rsplit_once('-') {
                Some((head, tail))
                    if !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit()) && tail.len() <= 3 =>
                {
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

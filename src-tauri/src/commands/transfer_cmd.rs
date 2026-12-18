use super::{normalize_opt_string, refresh_integrations};
use crate::core::hotkey::canonicalize_hotkey;
use crate::core::{config, validate};
use crate::error::ApiError;
use crate::model::*;
use crate::state::AppState;
use std::collections::{HashMap, HashSet};
use tauri::{AppHandle, Emitter, State};

fn read_import_config(path: &str) -> Result<AppConfig, ApiError> {
    if path.trim().is_empty() {
        return Err(ApiError::new("INVALID_ARGUMENT", "导入路径为空"));
    }
    let text = std::fs::read_to_string(path)
        .map_err(|e| ApiError::with_source("IMPORT_FAILED", "无法读取导入文件", e))?;
    let mut value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|e| ApiError::with_source("IMPORT_FAILED", "导入文件不是合法的 JSON", e))?;
    if !value.is_object() {
        return Err(ApiError::new("IMPORT_FAILED", "导入文件结构非法"));
    }
    let version = match value.get("version") {
        None => CONFIG_VERSION,
        Some(v) => v
            .as_u64()
            .ok_or_else(|| ApiError::new("IMPORT_FAILED", "导入文件的 version 字段非法"))?
            as u32,
    };
    if version > CONFIG_VERSION {
        return Err(ApiError::new(
            "IMPORT_FAILED",
            format!("配置来自更新版本的工作台（version {version}），当前仅支持 version {CONFIG_VERSION}，请先升级工作台"),
        ));
    }
    if version < CONFIG_VERSION {
        value["version"] = serde_json::json!(CONFIG_VERSION);
    }
    let config: AppConfig = serde_json::from_value(value)
        .map_err(|e| ApiError::with_source("IMPORT_FAILED", "导入文件结构非法", e))?;
    validate::validate_config_structure(&config)
        .map_err(|msg| ApiError::new("IMPORT_FAILED", format!("导入文件校验不通过：{msg}")))?;
    Ok(config)
}

#[tauri::command]
pub fn export_config(state: State<'_, AppState>, path: String) -> Result<(), ApiError> {
    if path.trim().is_empty() {
        return Err(ApiError::new("INVALID_ARGUMENT", "导出路径为空"));
    }
    let snapshot = state.lock_config().clone();
    let json = serde_json::to_string_pretty(&snapshot)
        .map_err(|e| ApiError::with_source("EXPORT_FAILED", "配置序列化失败", e))?;
    std::fs::write(&path, json.as_bytes())
        .map_err(|e| ApiError::with_source("EXPORT_FAILED", "导出文件写入失败", e))?;
    Ok(())
}

#[tauri::command]
pub fn preview_import(path: String) -> Result<ImportPreview, ApiError> {
    let config = read_import_config(&path)?;
    let mut action_count = 0u32;
    let mut invalid_action_count = 0u32;
    let mut workspaces = Vec::new();
    for ws in &config.workspaces {
        let mut script_count = 0u32;
        let mut script_names = Vec::new();
        for a in &ws.actions {
            action_count += 1;
            if a.action_type == "script" {
                script_count += 1;
                script_names.push(a.name.clone());
            }
            if !validate::validate_action(a).ok {
                invalid_action_count += 1;
            }
        }
        workspaces.push(ImportWorkspaceBrief {
            id: ws.id.clone(),
            name: ws.name.clone(),
            action_count: ws.actions.len() as u32,
            script_count,
            script_names,
        });
    }
    Ok(ImportPreview {
        version: config.version,
        workspace_count: config.workspaces.len() as u32,
        action_count,
        invalid_action_count,
        workspaces,
    })
}

#[tauri::command]
pub fn import_config(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
    mode: String,
) -> Result<ImportReport, ApiError> {
    if mode != "replace" && mode != "merge" {
        return Err(ApiError::new("INVALID_ARGUMENT", "mode 必须是 replace 或 merge"));
    }
    let imported = read_import_config(&path)?;
    let current = state.lock_config().clone();

    let (mut new_config, added, updated) = if mode == "replace" {
        let mut cfg = imported.clone();
        cfg.version = CONFIG_VERSION;
        (cfg, imported.workspaces.len() as u32, 0u32)
    } else {
        let mut cfg = current.clone();
        let mut added = 0u32;
        let mut updated = 0u32;
        for ws in &imported.workspaces {
            if let Some(pos) = cfg.workspaces.iter().position(|w| w.id == ws.id) {
                cfg.workspaces[pos] = ws.clone();
                updated += 1;
            } else {
                cfg.workspaces.push(ws.clone());
                added += 1;
            }
        }
        (cfg, added, updated)
    };

    // 导入工作区的 hotkey 与本机已有工作区重复时清空并记录
    let imported_ids: HashSet<String> = imported.workspaces.iter().map(|w| w.id.clone()).collect();
    let mut used: HashMap<String, String> = HashMap::new();
    for ws in &new_config.workspaces {
        if imported_ids.contains(&ws.id) {
            continue;
        }
        if let Some(raw) = normalize_opt_string(ws.hotkey.clone()) {
            let key = canonicalize_hotkey(&raw).unwrap_or_else(|_| raw.clone());
            used.entry(key).or_insert_with(|| ws.id.clone());
        }
    }
    let mut cleared_hotkeys: Vec<String> = Vec::new();
    for ws in new_config.workspaces.iter_mut() {
        if !imported_ids.contains(&ws.id) {
            continue;
        }
        if let Some(raw) = normalize_opt_string(ws.hotkey.clone()) {
            let key = canonicalize_hotkey(&raw).unwrap_or_else(|_| raw.clone());
            match used.entry(key) {
                std::collections::hash_map::Entry::Occupied(_) => {
                    ws.hotkey = None;
                    cleared_hotkeys.push(ws.id.clone());
                }
                std::collections::hash_map::Entry::Vacant(slot) => {
                    slot.insert(ws.id.clone());
                }
            }
        }
    }

    // 落盘并替换内存配置（save 会先把旧配置备份到 backup/）
    let backup_path = {
        let mut guard = state.lock_config();
        let backup = config::save(state.config_dir(), &new_config)?;
        *guard = new_config.clone();
        backup.map(|p| p.to_string_lossy().to_string()).unwrap_or_default()
    };

    // 以配置为准同步开机自启，再重建热键与托盘菜单
    config::sync_autostart(&app, new_config.settings.auto_start);
    refresh_integrations(&app, &state, true, true);
    let _ = app.emit("config://changed", &new_config);

    Ok(ImportReport {
        config: new_config,
        mode,
        backup_path,
        added,
        updated,
        cleared_hotkeys,
    })
}

use super::{normalize_opt_string, refresh_integrations};
use crate::app::hotkey;
use crate::app::model::*;
use crate::error::ApiError;
use crate::modules::workbench::config as wb_config;
use crate::modules::workbench::model::{
    ImportWorkspaceBrief, WorkbenchConfig, WorkbenchImportBrief, WORKBENCH_CONFIG_VERSION,
};
use crate::modules::workbench::validate;
use crate::state::AppState;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use tauri::{AppHandle, Emitter, State};

const WORKBENCH_MODULE: &str = "workbench";

fn module_display_name(module: &str) -> String {
    match module {
        "workbench" => "工作台".to_string(),
        other => other.to_string(),
    }
}

fn now_ms() -> i64 {
    crate::modules::workbench::runner::now_ms()
}

/// scope = "all" | 模块 id；V1 已支持导出的模块只有 workbench。
fn scoped_modules(scope: &str) -> Result<Vec<&'static str>, ApiError> {
    match scope {
        "all" => Ok(vec![WORKBENCH_MODULE]),
        "workbench" => Ok(vec![WORKBENCH_MODULE]),
        other => Err(ApiError::new("MODULE_NOT_FOUND", format!("未知的模块或范围：{other}"))),
    }
}

pub fn build_export_file(scope: &str, workbench: &WorkbenchConfig) -> Result<ExportFile, ApiError> {
    let ids = scoped_modules(scope)?;
    let mut modules: HashMap<String, Value> = HashMap::new();
    if ids.contains(&WORKBENCH_MODULE) {
        modules.insert(
            WORKBENCH_MODULE.to_string(),
            serde_json::to_value(workbench)
                .map_err(|e| ApiError::with_source("EXPORT_FAILED", "工作台配置序列化失败", e))?,
        );
    }
    Ok(ExportFile {
        kind: EXPORT_KIND.to_string(),
        format_version: EXPORT_FORMAT_VERSION,
        exported_at: now_ms(),
        modules,
    })
}

fn check_workbench_value(value: &Value) -> Result<WorkbenchConfig, ApiError> {
    let Some(obj) = value.as_object() else {
        return Err(ApiError::new("IMPORT_FAILED", "工作台模块配置不是对象"));
    };
    let version = obj
        .get("version")
        .map(|v| {
            v.as_u64()
                .ok_or_else(|| ApiError::new("IMPORT_FAILED", "工作台配置的 version 字段非法"))
        })
        .transpose()?
        .unwrap_or(WORKBENCH_CONFIG_VERSION as u64) as u32;
    if version > WORKBENCH_CONFIG_VERSION {
        return Err(ApiError::new(
            "IMPORT_FAILED",
            format!(
                "工作台配置来自更新版本（version {version}），当前仅支持 version {WORKBENCH_CONFIG_VERSION}，请先升级 myToys"
            ),
        ));
    }
    let mut value = value.clone();
    value["version"] = serde_json::json!(WORKBENCH_CONFIG_VERSION);
    let config: WorkbenchConfig = serde_json::from_value(value)
        .map_err(|e| ApiError::with_source("IMPORT_FAILED", "导入文件中的工作台配置结构非法", e))?;
    validate::validate_workbench_structure(&config)
        .map_err(|msg| ApiError::new("IMPORT_FAILED", format!("导入文件校验不通过：{msg}")))?;
    Ok(config)
}

pub fn workbench_brief(config: &WorkbenchConfig) -> WorkbenchImportBrief {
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
    WorkbenchImportBrief {
        workspace_count: config.workspaces.len() as u32,
        action_count,
        invalid_action_count,
        workspaces,
    }
}

pub fn parse_export_text(text: &str) -> Result<ExportFile, ApiError> {
    let value: Value = serde_json::from_str(text)
        .map_err(|e| ApiError::with_source("IMPORT_FAILED", "导入文件不是合法的 JSON", e))?;
    if !value.is_object() {
        return Err(ApiError::new("IMPORT_FAILED", "导入文件结构非法"));
    }
    let file: ExportFile = serde_json::from_value(value)
        .map_err(|e| ApiError::with_source("IMPORT_FAILED", "导入文件不是 myToys 导出格式", e))?;
    if file.kind != EXPORT_KIND {
        return Err(ApiError::new("IMPORT_FAILED", "导入文件不是 myToys 导出文件"));
    }
    if file.format_version > EXPORT_FORMAT_VERSION {
        return Err(ApiError::new(
            "IMPORT_FAILED",
            format!(
                "导出文件来自更新版本的 myToys（formatVersion {}），当前仅支持 formatVersion {}",
                file.format_version, EXPORT_FORMAT_VERSION
            ),
        ));
    }
    Ok(file)
}

/// 解析导入预览：对已知模块执行完整校验（失败返回 IMPORT_FAILED）；未知模块标记 supported=false。
pub fn build_preview(file: &ExportFile) -> Result<ImportPreview, ApiError> {
    let mut modules = Vec::new();
    let mut ids: Vec<&String> = file.modules.keys().collect();
    ids.sort();
    for id in ids {
        let value = &file.modules[id];
        if id == WORKBENCH_MODULE {
            let cfg = check_workbench_value(value)?;
            modules.push(ModuleImportBrief {
                module_id: id.clone(),
                name: module_display_name(id),
                version: cfg.version,
                supported: true,
                summary: serde_json::to_value(workbench_brief(&cfg)).unwrap_or(Value::Null),
            });
        } else {
            let version = value
                .get("version")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32;
            modules.push(ModuleImportBrief {
                module_id: id.clone(),
                name: module_display_name(id),
                version,
                supported: false,
                summary: Value::Null,
            });
        }
    }
    Ok(ImportPreview {
        format_version: file.format_version,
        exported_at: file.exported_at,
        modules,
    })
}

fn read_export_file(path: &str) -> Result<ExportFile, ApiError> {
    if path.trim().is_empty() {
        return Err(ApiError::new("INVALID_ARGUMENT", "导入路径为空"));
    }
    let text = std::fs::read_to_string(path)
        .map_err(|e| ApiError::with_source("IMPORT_FAILED", "无法读取导入文件", e))?;
    parse_export_text(&text)
}

/// 合并 / 替换工作台模块数据（纯函数）
/// - replace：整份替换为导入内容；
/// - merge：按工作区 id 合并（存在则替换，不存在则追加），保留本机 WorkbenchSettings。
pub fn apply_import_workbench(
    current: &WorkbenchConfig,
    imported: &WorkbenchConfig,
    mode: &str,
) -> (WorkbenchConfig, u32, u32) {
    if mode == "replace" {
        let mut cfg = imported.clone();
        cfg.version = WORKBENCH_CONFIG_VERSION;
        (cfg, imported.workspaces.len() as u32, 0)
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
    }
}

#[tauri::command]
pub fn export_config(state: State<'_, AppState>, path: String, scope: String) -> Result<(), ApiError> {
    if path.trim().is_empty() {
        return Err(ApiError::new("INVALID_ARGUMENT", "导出路径为空"));
    }
    let workbench = state.lock_workbench().clone();
    let file = build_export_file(&scope, &workbench)?;
    let json = serde_json::to_string_pretty(&file)
        .map_err(|e| ApiError::with_source("EXPORT_FAILED", "导出配置序列化失败", e))?;
    std::fs::write(&path, json.as_bytes())
        .map_err(|e| ApiError::with_source("EXPORT_FAILED", "导出文件写入失败", e))?;
    Ok(())
}

#[tauri::command]
pub fn preview_import(path: String) -> Result<ImportPreview, ApiError> {
    let file = read_export_file(&path)?;
    build_preview(&file)
}

#[tauri::command]
pub fn import_config(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
    mode: String,
    scope: String,
) -> Result<ImportReport, ApiError> {
    if mode != "replace" && mode != "merge" {
        return Err(ApiError::new("INVALID_ARGUMENT", "mode 必须是 replace 或 merge"));
    }
    let scope_ids = scoped_modules(&scope)?;
    let file = read_export_file(&path)?;
    let preview = build_preview(&file)?;
    let ignored_modules: Vec<String> = preview
        .modules
        .iter()
        .filter(|m| !m.supported)
        .map(|m| m.module_id.clone())
        .collect();

    let mut backups: Vec<String> = Vec::new();
    let mut module_reports: Vec<ModuleImportReport> = Vec::new();

    if scope_ids.contains(&WORKBENCH_MODULE) {
        let Some(raw) = file.modules.get(WORKBENCH_MODULE) else {
            return Err(ApiError::new(
                "IMPORT_FAILED",
                if scope == "workbench" {
                    "导入文件中没有工作台模块"
                } else {
                    "导入文件中不包含任何可导入的模块"
                },
            ));
        };
        let imported = check_workbench_value(raw)?;
        let current = state.lock_workbench().clone();
        let (mut new_config, added, updated) = apply_import_workbench(&current, &imported, &mode);

        // 导入工作区的 hotkey 与本机其他工作区（或跨模块已注册热键）重复时清空并记录
        let imported_ids: HashSet<String> = imported.workspaces.iter().map(|w| w.id.clone()).collect();
        let mut used: HashMap<String, String> = HashMap::new();
        for ws in &new_config.workspaces {
            if imported_ids.contains(&ws.id) {
                continue;
            }
            if let Some(raw_hk) = normalize_opt_string(ws.hotkey.clone()) {
                let key = hotkey::canonicalize_hotkey(&raw_hk).unwrap_or(raw_hk);
                used.entry(key).or_insert_with(|| ws.id.clone());
            }
        }
        let mut cleared_hotkeys: Vec<String> = Vec::new();
        for ws in new_config.workspaces.iter_mut() {
            if !imported_ids.contains(&ws.id) {
                continue;
            }
            if let Some(raw_hk) = normalize_opt_string(ws.hotkey.clone()) {
                let key = hotkey::canonicalize_hotkey(&raw_hk).unwrap_or(raw_hk);
                let local_conflict = used.contains_key(&key);
                let cross_conflict = hotkey::registered_by_other(&app, WORKBENCH_MODULE, &key).is_some();
                if local_conflict || cross_conflict {
                    ws.hotkey = None;
                    cleared_hotkeys.push(ws.id.clone());
                } else {
                    used.insert(key, ws.id.clone());
                }
            }
        }

        // 落盘并替换内存中的工作台配置（不触碰应用配置和系统设置）
        let backup_path = {
            let mut guard = state.lock_workbench();
            let backup = wb_config::save(state.config_dir(), &new_config)?;
            *guard = new_config.clone();
            backup.map(|p| p.to_string_lossy().to_string())
        };
        if let Some(p) = backup_path {
            backups.push(p);
        }
        refresh_integrations(&app, &state, true, true);
        let _ = app.emit("workbench://config-changed", &new_config);
        module_reports.push(ModuleImportReport {
            module_id: WORKBENCH_MODULE.to_string(),
            added,
            updated,
            cleared_hotkeys,
        });
    }

    Ok(ImportReport {
        mode,
        scope,
        backups,
        modules: module_reports,
        ignored_modules,
    })
}

use crate::error::ApiError;
use crate::modules::launcher::model::{
    GetLauncherConfigResult, IndexStatus, LauncherConfig, LauncherSettings, SearchResult,
    WebEngine,
};
use crate::modules::launcher::state::LauncherState;
use crate::modules::launcher::{config as launcher_config, exec, hotkey, index, search};
use crate::modules::launcher::clipboard;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager, State};

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn result_id(result: &SearchResult) -> &str {
    match result {
        SearchResult::App { id, .. }
        | SearchResult::File { id, .. }
        | SearchResult::Command { id, .. }
        | SearchResult::ModuleAction { id, .. }
        | SearchResult::Web { id, .. }
        | SearchResult::Url { id, .. }
        | SearchResult::Calc { id, .. } => id,
    }
}

fn validate_engine(e: &mut WebEngine) -> Result<(), ApiError> {
    e.id = e.id.trim().to_string();
    e.name = e.name.trim().to_string();
    e.url_template = e.url_template.trim().to_string();
    e.keyword = e
        .keyword
        .take()
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty());
    if e.id.is_empty() || e.name.is_empty() {
        return Err(ApiError::new("LAUNCHER_INVALID_ENGINE", "搜索引擎 id 与名称不能为空"));
    }
    let lower = e.url_template.to_ascii_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        return Err(ApiError::new(
            "LAUNCHER_INVALID_ENGINE",
            "搜索引擎 URL 模板必须以 http:// 或 https:// 开头",
        ));
    }
    if !e.url_template.contains("{query}") {
        return Err(ApiError::new("LAUNCHER_INVALID_ENGINE", "搜索引擎 URL 模板必须包含 {query}"));
    }
    Ok(())
}

#[tauri::command]
pub fn get_launcher_config(state: State<'_, LauncherState>) -> Result<GetLauncherConfigResult, ApiError> {
    let config = state.snapshot();
    let reset_notice = state
        .startup_reset_notice
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    Ok(GetLauncherConfigResult { config, reset_notice })
}

#[tauri::command]
pub fn update_launcher_settings(
    app: AppHandle,
    state: State<'_, LauncherState>,
    mut settings: LauncherSettings,
) -> Result<LauncherSettings, ApiError> {
    settings.max_results = settings.max_results.clamp(5, 20);
    settings.hotkey = settings.hotkey.trim().to_string();
    if settings.hotkey.is_empty() {
        return Err(ApiError::new("INVALID_ARGUMENT", "呼出快捷键不能为空"));
    }
    if settings.engines.is_empty() {
        return Err(ApiError::new("LAUNCHER_INVALID_ENGINE", "搜索引擎列表不能为空"));
    }
    for e in settings.engines.iter_mut() {
        validate_engine(e)?;
    }
    if !settings.engines.iter().any(|e| e.id == settings.default_engine_id) {
        settings.default_engine_id = settings.engines[0].id.clone();
    }

    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| ApiError::with_source("CONFIG_WRITE_FAILED", "配置目录不可用", e))?;
    let (old_settings, new_config, saved) = {
        let mut guard = state.lock_config();
        let mut draft: LauncherConfig = guard.clone();
        let old = draft.settings.clone();
        draft.settings = settings.clone();
        launcher_config::save(&dir, &draft)?;
        *guard = draft.clone();
        (old, draft, settings.clone())
    };

    let _ = hotkey::sync_hotkeys(&app, &new_config);
    let index_changed = old_settings.file_search_enabled != saved.file_search_enabled
        || old_settings.file_search_roots != saved.file_search_roots;
    let _ = index_changed;
    index::spawn_build(app.clone());
    Ok(saved)
}

#[tauri::command]
pub fn launcher_toggle(app: AppHandle) -> Result<(), ApiError> {
    crate::app::window::toggle_palette(&app);
    Ok(())
}

#[tauri::command]
pub fn launcher_show(app: AppHandle) -> Result<(), ApiError> {
    crate::app::window::show_palette(&app);
    Ok(())
}

#[tauri::command]
pub fn launcher_hide(app: AppHandle) -> Result<(), ApiError> {
    crate::app::window::hide_palette(&app);
    Ok(())
}

#[tauri::command]
pub fn launcher_query(
    state: State<'_, LauncherState>,
    query: String,
    _request_seq: u64,
) -> Result<Vec<SearchResult>, ApiError> {
    if query.chars().count() > 256 {
        return Err(ApiError::new("LAUNCHER_QUERY_TOO_LONG", "查询内容不能超过 256 个字符"));
    }
    Ok(search::run_query(&state, &query))
}

#[tauri::command]
pub fn launcher_execute(
    app: AppHandle,
    state: State<'_, LauncherState>,
    result: SearchResult,
) -> Result<(), ApiError> {
    exec::execute_result(&app, &result)?;

    // 记录使用统计（失败不影响已完成的执行），并隐藏面板
    let id = result_id(&result).to_string();
    let dir = app.path().app_config_dir().ok();
    let draft = {
        let mut cfg = state.lock_config();
        let now = now_ms();
        let entry = cfg.usage.entry(id).or_default();
        entry.count = entry.count.saturating_add(1);
        entry.last_used_at = now;
        if cfg.usage.len() > 500 {
            let mut items: Vec<(String, i64)> = cfg
                .usage
                .iter()
                .map(|(k, v)| (k.clone(), v.last_used_at))
                .collect();
            items.sort_by_key(|(_, ts)| *ts);
            let remove = cfg.usage.len() - 500;
            for (k, _) in items.into_iter().take(remove) {
                cfg.usage.remove(&k);
            }
        }
        cfg.clone()
    };
    if let Some(dir) = dir {
        if launcher_config::save(&dir, &draft).is_ok() {
            let mut cfg = state.lock_config();
            *cfg = draft;
        }
    }
    crate::app::window::hide_palette(&app);
    Ok(())
}

#[tauri::command]
pub fn launcher_index_status(state: State<'_, LauncherState>) -> Result<IndexStatus, ApiError> {
    Ok(state.index_status())
}

#[tauri::command]
pub fn launcher_rebuild_index(app: AppHandle) -> Result<(), ApiError> {
    index::spawn_build(app);
    Ok(())
}

#[allow(dead_code)]
fn _clipboard_ref() {
    let _ = clipboard::write_text;
}

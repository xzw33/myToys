use crate::modules::workbench::paths;
use crate::modules::workbench::model::{ActionValidation, WorkbenchConfig, Workspace, WorkspaceAction};
use std::collections::HashSet;

pub const VALID_TYPES: [&str; 4] = ["app", "url", "folder", "script"];
pub const VALID_SINGLE_INSTANCE: [&str; 3] = ["focus", "skip", "new"];

pub fn is_valid_type(t: &str) -> bool {
    VALID_TYPES.contains(&t)
}

pub fn is_valid_single_instance(s: &str) -> bool {
    VALID_SINGLE_INSTANCE.contains(&s)
}

/// 非法值当作 focus
pub fn normalize_single_instance(s: &str) -> String {
    if is_valid_single_instance(s) { s.to_string() } else { "focus".to_string() }
}

fn ok(action_id: &str) -> ActionValidation {
    ActionValidation { action_id: action_id.to_string(), ok: true, code: None, message: None }
}

fn fail(action_id: &str, code: &str, message: &str) -> ActionValidation {
    ActionValidation {
        action_id: action_id.to_string(),
        ok: false,
        code: Some(code.to_string()),
        message: Some(message.to_string()),
    }
}

pub fn is_http_url(target: &str) -> bool {
    let lower = target.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

/// 单个动作的静态校验（不启动进程、不访问网络）
pub fn validate_action(action: &WorkspaceAction) -> ActionValidation {
    let id = action.id.as_str();
    if !is_valid_type(&action.action_type) {
        return fail(id, "UNKNOWN_TYPE", "未知类型");
    }
    match action.action_type.as_str() {
        "app" => {
            let exe = action.exe_path.as_deref().unwrap_or("").trim();
            if exe.is_empty() {
                return fail(id, "INVALID_ARGUMENT", "请选择可执行文件");
            }
            let expanded = paths::expand_env(exe);
            if !paths::is_absolute(&expanded) {
                if exe.contains('%') {
                    return fail(id, "EXE_NOT_FOUND", "可执行文件不存在（环境变量无法展开）");
                }
                return fail(id, "INVALID_ARGUMENT", "需要绝对路径");
            }
            if !paths::exists(&expanded) {
                return fail(id, "EXE_NOT_FOUND", "可执行文件不存在，请重新选择");
            }
        }
        "url" => {
            let target = action.target.as_deref().unwrap_or("").trim();
            if target.is_empty() || !is_http_url(target) {
                return fail(id, "INVALID_ARGUMENT", "网址必须以 http:// 或 https:// 开头");
            }
        }
        "folder" => {
            let target = action.target.as_deref().unwrap_or("").trim();
            if target.is_empty() {
                return fail(id, "INVALID_ARGUMENT", "请选择文件夹");
            }
            let expanded = paths::expand_env(target);
            if !paths::exists(&expanded) {
                return fail(id, "TARGET_NOT_FOUND", "目标路径不存在，请重新选择");
            }
        }
        "script" => {
            if action.script_content.as_deref().unwrap_or("").trim().is_empty() {
                return fail(id, "INVALID_ARGUMENT", "脚本内容不能为空");
            }
        }
        _ => unreachable!(),
    }
    if !is_valid_single_instance(&action.single_instance) {
        return fail(id, "INVALID_ARGUMENT", "单实例策略值无效，已按 focus 处理");
    }
    ok(id)
}

pub fn validate_workspace(ws: &Workspace) -> Vec<ActionValidation> {
    ws.actions.iter().map(validate_action).collect()
}

/// 结构校验：id 为空或重复视为结构非法
pub fn validate_workbench_structure(config: &WorkbenchConfig) -> Result<(), String> {
    let mut ws_ids: HashSet<&str> = HashSet::new();
    let mut action_ids: HashSet<&str> = HashSet::new();
    for ws in &config.workspaces {
        if ws.id.trim().is_empty() {
            return Err("工作区 id 为空".into());
        }
        if !ws_ids.insert(ws.id.as_str()) {
            return Err(format!("工作区 id 重复：{}", ws.id));
        }
        for a in &ws.actions {
            if a.id.trim().is_empty() {
                return Err("动作 id 为空".into());
            }
            if !action_ids.insert(a.id.as_str()) {
                return Err(format!("动作 id 重复：{}", a.id));
            }
        }
    }
    Ok(())
}

use crate::modules::workbench::ids;
use crate::error::ApiError;
use crate::modules::workbench::model::{WorkbenchConfig, Workspace, WorkspaceAction};
use std::collections::HashSet;

/// ordered_ids 必须是当前全部动作 id 的一个排列（不多、不少、不重复）
pub fn reorder_actions(ws: &mut Workspace, ordered_ids: &[String]) -> Result<(), ApiError> {
    if ordered_ids.len() != ws.actions.len() {
        return Err(ApiError::new("INVALID_ARGUMENT", "排序列表与当前动作不匹配"));
    }
    let mut seen: HashSet<&str> = HashSet::new();
    for id in ordered_ids {
        if !seen.insert(id.as_str()) {
            return Err(ApiError::new("INVALID_ARGUMENT", "排序列表包含重复 id"));
        }
    }
    let mut reordered: Vec<WorkspaceAction> = Vec::with_capacity(ws.actions.len());
    for id in ordered_ids {
        let Some(action) = ws.actions.iter().find(|a| &a.id == id) else {
            return Err(ApiError::new("INVALID_ARGUMENT", "排序列表包含未知 id"));
        };
        reordered.push(action.clone());
    }
    ws.actions = reordered;
    Ok(())
}

/// 复制工作区：新 id、名称「{原名} 副本」（重名依次追加序号）、hotkey 置空、
/// 所有动作 id 重新生成，插入源工作区之后。
pub fn duplicate_workspace(cfg: &mut WorkbenchConfig, id: &str, now: i64) -> Result<Workspace, ApiError> {
    let pos = cfg
        .workspaces
        .iter()
        .position(|w| w.id == id)
        .ok_or_else(|| ApiError::new("WORKSPACE_NOT_FOUND", "工作区已被删除"))?;
    let src = cfg.workspaces[pos].clone();

    let mut new_id = ids::new_workspace_id();
    while cfg.workspaces.iter().any(|w| w.id == new_id) {
        new_id = ids::new_workspace_id();
    }
    let base_name = format!("{} 副本", src.name);
    let mut candidate_name = base_name.clone();
    let mut n = 2;
    while cfg.workspaces.iter().any(|w| w.name == candidate_name) {
        candidate_name = format!("{base_name} {n}");
        n += 1;
    }

    let mut used: HashSet<String> = cfg
        .workspaces
        .iter()
        .flat_map(|w| w.actions.iter().map(|a| a.id.clone()))
        .collect();
    let mut actions = src.actions.clone();
    for a in actions.iter_mut() {
        let mut aid = ids::new_action_id();
        while used.contains(&aid) {
            aid = ids::new_action_id();
        }
        used.insert(aid.clone());
        a.id = aid;
    }

    let new_ws = Workspace {
        id: new_id,
        name: candidate_name,
        icon: src.icon.clone(),
        color: src.color.clone(),
        hotkey: None,
        actions,
        created_at: now,
        updated_at: now,
        extra: src.extra.clone(),
    };
    cfg.workspaces.insert(pos + 1, new_ws.clone());
    Ok(new_ws)
}

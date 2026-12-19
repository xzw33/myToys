use crate::modules::workbench::model::WorkbenchConfig;

#[derive(Debug, Clone)]
pub enum ActionTarget {
    WorkbenchRunWorkspace(String),
    PasteOpen,
    PickerStart,
}

#[derive(Debug, Clone)]
pub struct PaletteAction {
    pub module: String,
    pub action_id: String,
    pub title: String,
    pub subtitle: String,
    pub keywords: Vec<String>,
    pub target: ActionTarget,
}

/// 工作台贡献给启动器的动作：每个工作区一条「运行工作区」
pub fn workbench_actions(config: &WorkbenchConfig) -> Vec<PaletteAction> {
    config
        .workspaces
        .iter()
        .map(|ws| PaletteAction {
            module: "workbench".into(),
            action_id: format!("run-workspace:{}", ws.id),
            title: format!("运行工作区「{}」", ws.name),
            subtitle: "工作台".into(),
            keywords: vec![ws.name.clone(), "运行".into(), "工作区".into()],
            target: ActionTarget::WorkbenchRunWorkspace(ws.id.clone()),
        })
        .collect()
}

/// 高级粘贴贡献给启动器的动作
pub fn paste_actions() -> Vec<PaletteAction> {
    vec![PaletteAction {
        module: "paste".into(),
        action_id: "open".into(),
        title: "高级粘贴…".into(),
        subtitle: "高级粘贴".into(),
        keywords: vec!["粘贴".into(), "paste".into(), "剪贴板".into(), "markdown".into(), "json".into()],
        target: ActionTarget::PasteOpen,
    }]
}

/// 颜色选取器贡献给启动器的动作
pub fn picker_actions() -> Vec<PaletteAction> {
    vec![PaletteAction {
        module: "picker".into(),
        action_id: "pick".into(),
        title: "选取颜色".into(),
        subtitle: "颜色选取器".into(),
        keywords: vec!["取色".into(), "颜色".into(), "picker".into(), "color".into()],
        target: ActionTarget::PickerStart,
    }]
}

use crate::app::tray::TrayItem;
use crate::modules::workbench::model::WorkbenchConfig;

/// 工作台向应用托盘贡献的菜单项（放在「工作台」子菜单下）
pub fn tray_items(config: &WorkbenchConfig) -> Vec<TrayItem> {
    config
        .workspaces
        .iter()
        .map(|ws| TrayItem {
            id: format!("run:{}", ws.id),
            label: format!("运行「{}」", ws.name),
        })
        .collect()
}

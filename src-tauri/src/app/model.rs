use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

pub type ExtraFields = HashMap<String, Value>;

/// 应用级设置：只包含整个应用共享的项；模块专属设置在各自的模块配置里。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub start_minimized: bool,
    pub start_in_tray: bool,
    pub close_to_tray: bool,
    pub auto_start: bool,
    pub theme: String, // "light" | "dark" | "auto"
    pub log_retention_days: u32,
    pub auto_check_update: bool,
    #[serde(flatten)]
    pub extra: ExtraFields,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            start_minimized: false,
            start_in_tray: false,
            close_to_tray: true,
            auto_start: false,
            theme: "auto".into(),
            log_retention_days: 14,
            auto_check_update: true,
            extra: ExtraFields::default(),
        }
    }
}

pub const APP_CONFIG_VERSION: u32 = 1;

fn default_app_version() -> u32 {
    APP_CONFIG_VERSION
}

/// 应用配置文件 config.json 的结构。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    #[serde(default = "default_app_version")]
    pub version: u32,
    #[serde(default)]
    pub last_module: Option<String>,
    #[serde(default)]
    pub settings: AppSettings,
    #[serde(default, flatten)]
    pub extra: ExtraFields,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: APP_CONFIG_VERSION,
            last_module: None,
            settings: AppSettings::default(),
            extra: ExtraFields::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigResetNotice {
    pub reason: String,
    pub backup_path: String,
}

/// 热键注册中心返回的冲突/错误信息（归属模块 + 归属对象）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HotkeyError {
    pub module: String,
    pub owner_id: String,
    pub owner_name: String,
    pub hotkey: String,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStateResult {
    pub config: AppConfig,
    pub reset_notice: Option<ConfigResetNotice>,
    pub hotkey_errors: Vec<HotkeyError>,
}

// ---------- 外壳级数据导入导出结构（见《总体方案》7.6） ----------

pub const EXPORT_KIND: &str = "mytoys-export";
pub const EXPORT_FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportFile {
    pub kind: String,
    pub format_version: u32,
    pub exported_at: i64,
    #[serde(default)]
    pub modules: HashMap<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleImportBrief {
    pub module_id: String,
    pub name: String,
    pub version: u32,
    pub supported: bool,
    /// 模块自定义摘要；工作台为 WorkbenchImportBrief
    pub summary: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    pub format_version: u32,
    pub exported_at: i64,
    pub modules: Vec<ModuleImportBrief>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleImportReport {
    pub module_id: String,
    pub added: u32,
    pub updated: u32,
    pub cleared_hotkeys: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub mode: String,
    pub scope: String,
    pub backups: Vec<String>,
    pub modules: Vec<ModuleImportReport>,
    pub ignored_modules: Vec<String>,
}

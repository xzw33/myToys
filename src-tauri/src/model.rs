use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

/// 未知字段原样保留。旧版本读取新版本写出的配置再保存时，不会丢掉它不认识的字段。
pub type ExtraFields = HashMap<String, Value>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceAction {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub action_type: String,
    pub enabled: bool,
    #[serde(default)]
    pub note: Option<String>,

    #[serde(default)]
    pub exe_path: Option<String>,
    #[serde(default)]
    pub args: Option<Vec<String>>,
    #[serde(default)]
    pub working_dir: Option<String>,
    #[serde(default)]
    pub run_as_admin: Option<bool>,
    #[serde(default)]
    pub window_state: Option<String>,
    #[serde(default)]
    pub process_name: Option<String>,

    #[serde(default)]
    pub target: Option<String>,

    #[serde(default)]
    pub script_content: Option<String>,
    #[serde(default)]
    pub script_timeout_ms: Option<u64>,

    #[serde(default)]
    pub delay_before_ms: u64,
    #[serde(default = "default_single_instance")]
    pub single_instance: String,

    #[serde(default, flatten)]
    pub extra: ExtraFields,
}

fn default_single_instance() -> String {
    "focus".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub hotkey: Option<String>,
    #[serde(default)]
    pub actions: Vec<WorkspaceAction>,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(default, flatten)]
    pub extra: ExtraFields,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub start_minimized: bool,
    pub start_in_tray: bool,
    pub close_to_tray: bool,
    pub auto_start: bool,
    pub continue_on_error: bool,
    pub show_window_on_hotkey: bool,
    pub theme: String,
    pub log_retention_days: u32,
    pub last_workspace_id: Option<String>,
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
            continue_on_error: true,
            show_window_on_hotkey: false,
            theme: "auto".into(),
            log_retention_days: 14,
            last_workspace_id: None,
            extra: ExtraFields::default(),
        }
    }
}

pub const CONFIG_VERSION: u32 = 1;

fn default_version() -> u32 {
    CONFIG_VERSION
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub workspaces: Vec<Workspace>,
    #[serde(default)]
    pub settings: AppSettings,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self { version: CONFIG_VERSION, workspaces: vec![], settings: AppSettings::default() }
    }
}

// ---------- 运行相关结构 ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunAccepted {
    pub run_id: String,
    pub workspace_id: String,
    pub total: u32,
    pub started_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunSummary {
    pub run_id: String,
    pub workspace_id: String,
    pub started_at: i64,
    pub finished_at: i64,
    pub total: u32,
    pub succeeded: u32,
    pub failed: u32,
    pub skipped: u32,
    pub cancelled: u32,
    pub is_cancelled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionStatus {
    pub action_id: String,
    pub status: String,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunSnapshot {
    pub run_id: String,
    pub workspace_id: String,
    pub started_at: i64,
    pub total: u32,
    pub statuses: Vec<ActionStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunActionPayload {
    pub run_id: String,
    pub action_id: String,
    pub index: usize,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    pub elapsed_ms: u64,
}

// ---------- 校验、探测、导入相关结构 ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionValidation {
    pub action_id: String,
    pub ok: bool,
    pub code: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum DetectResult {
    NotRunning,
    Running { pid: u32, window_title: Option<String>, has_window: bool },
    NotApplicable { reason: String },
    Invalid { code: String, message: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HotkeyError {
    pub workspace_id: String,
    pub workspace_name: String,
    pub hotkey: String,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigResetNotice {
    pub reason: String,
    pub backup_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GetConfigResult {
    pub config: AppConfig,
    pub reset_notice: Option<ConfigResetNotice>,
    pub hotkey_errors: Vec<HotkeyError>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    pub version: u32,
    pub workspace_count: u32,
    pub action_count: u32,
    pub invalid_action_count: u32,
    pub workspaces: Vec<ImportWorkspaceBrief>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportWorkspaceBrief {
    pub id: String,
    pub name: String,
    pub action_count: u32,
    pub script_count: u32,
    /// 该工作区中的脚本动作名称，供导入确认对话框列出
    #[serde(default)]
    pub script_names: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub config: AppConfig,
    pub mode: String,
    pub backup_path: String,
    pub added: u32,
    pub updated: u32,
    pub cleared_hotkeys: Vec<String>,
}

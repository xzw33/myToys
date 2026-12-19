use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

pub type ExtraFields = HashMap<String, Value>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PasteSettings {
    pub auto_paste: bool,
    pub json_mode: String, // pretty2 | pretty4 | minify
    pub trim_trailing_spaces: bool,
    pub strip_zero_width: bool,
    #[serde(flatten)]
    pub extra: ExtraFields,
}

impl Default for PasteSettings {
    fn default() -> Self {
        Self {
            auto_paste: true,
            json_mode: "pretty2".into(),
            trim_trailing_spaces: true,
            strip_zero_width: true,
            extra: ExtraFields::default(),
        }
    }
}

pub const PASTE_CONFIG_VERSION: u32 = 1;

fn default_version() -> u32 {
    PASTE_CONFIG_VERSION
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PasteConfig {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub settings: PasteSettings,
    #[serde(default)]
    pub extra: ExtraFields,
}

impl Default for PasteConfig {
    fn default() -> Self {
        Self {
            version: PASTE_CONFIG_VERSION,
            settings: PasteSettings::default(),
            extra: ExtraFields::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GetPasteConfigResult {
    pub config: PasteConfig,
    pub reset_notice: Option<crate::app::model::ConfigResetNotice>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ClipboardSnapshot {
    pub text: Option<String>,
    pub html: Option<String>,
    pub has_image: bool,
    pub too_large: bool,
}

impl ClipboardSnapshot {
    pub fn has_text_or_html(&self) -> bool {
        self.text.is_some() || self.html.is_some()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItem {
    pub id: String,
    pub source_kind: String, // text | html
    pub preview: String,
    pub preview_truncated: bool,
    pub text_length: u32,
    pub html_length: u32,
    pub created_at: i64,
    pub saved: bool,
    pub saved_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryDetail {
    pub item: HistoryItem,
    pub text: Option<String>,
    pub html: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedHistoryItem {
    pub id: String,
    pub snapshot: ClipboardSnapshot,
    pub created_at: i64,
    pub saved_at: i64,
}

pub const SAVED_HISTORY_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SavedHistoryFile {
    pub version: u32,
    pub items: Vec<SavedHistoryItem>,
}

impl Default for SavedHistoryFile {
    fn default() -> Self {
        Self { version: SAVED_HISTORY_VERSION, items: Vec::new() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransformResult {
    pub format: String,
    pub ok: bool,
    pub error: Option<String>,
    pub preview: String,
    pub output_length: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PasteApplyResult {
    pub copied: bool,
    pub pasted: bool,
    pub message: Option<String>,
}

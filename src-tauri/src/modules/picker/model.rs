use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

pub type ExtraFields = HashMap<String, Value>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PickerSettings {
    pub copy_format: String, // hex | rgb | hsl
    pub hex_upper_case: bool,
    pub magnifier_cells: u32,
    #[serde(flatten)]
    pub extra: ExtraFields,
}

impl Default for PickerSettings {
    fn default() -> Self {
        Self {
            copy_format: "hex".into(),
            hex_upper_case: true,
            magnifier_cells: 11,
            extra: ExtraFields::default(),
        }
    }
}

pub const PICKER_CONFIG_VERSION: u32 = 1;

fn default_version() -> u32 {
    PICKER_CONFIG_VERSION
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PickerConfig {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub settings: PickerSettings,
    #[serde(default)]
    pub extra: ExtraFields,
}

impl Default for PickerConfig {
    fn default() -> Self {
        Self {
            version: PICKER_CONFIG_VERSION,
            settings: PickerSettings::default(),
            extra: ExtraFields::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GetPickerConfigResult {
    pub config: PickerConfig,
    pub reset_notice: Option<crate::app::model::ConfigResetNotice>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotMeta {
    pub origin_x: i32,
    pub origin_y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PickResult {
    pub hex: String,
    pub rgb: [u8; 3],
    pub hsl: [u32; 3],
    pub copied_text: String,
    pub format: String,
}

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WebEngine {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub keyword: Option<String>,
    pub url_template: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LauncherSettings {
    pub hotkey: String,
    pub hide_on_blur: bool,
    pub max_results: u32,
    pub file_search_enabled: bool,
    pub file_search_roots: Vec<String>,
    pub default_engine_id: String,
    pub engines: Vec<WebEngine>,
    pub show_recents_on_empty: bool,
}

impl Default for LauncherSettings {
    fn default() -> Self {
        Self {
            hotkey: "Alt+Space".into(),
            hide_on_blur: true,
            max_results: 10,
            file_search_enabled: true,
            file_search_roots: vec![
                "%USERPROFILE%\\Desktop".into(),
                "%USERPROFILE%\\Documents".into(),
                "%USERPROFILE%\\Downloads".into(),
            ],
            default_engine_id: "bing".into(),
            engines: vec![
                WebEngine {
                    id: "bing".into(),
                    name: "必应".into(),
                    keyword: Some("bing".into()),
                    url_template: "https://www.bing.com/search?q={query}".into(),
                },
                WebEngine {
                    id: "baidu".into(),
                    name: "百度".into(),
                    keyword: Some("baidu".into()),
                    url_template: "https://www.baidu.com/s?wd={query}".into(),
                },
            ],
            show_recents_on_empty: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct UsageStat {
    pub count: u64,
    pub last_used_at: i64,
}

pub const LAUNCHER_CONFIG_VERSION: u32 = 1;

fn default_version() -> u32 {
    LAUNCHER_CONFIG_VERSION
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherConfig {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub settings: LauncherSettings,
    #[serde(default)]
    pub usage: HashMap<String, UsageStat>,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            version: LAUNCHER_CONFIG_VERSION,
            settings: LauncherSettings::default(),
            usage: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GetLauncherConfigResult {
    pub config: LauncherConfig,
    pub reset_notice: Option<crate::app::model::ConfigResetNotice>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexStatus {
    pub apps_ready: bool,
    pub files_building: bool,
    pub files_indexed: u32,
}

/// 搜索结果：序列化为 { kind: "app"|..., ... }，对应前端 SearchResult 联合类型
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum SearchResult {
    App {
        id: String,
        title: String,
        subtitle: String,
        score: f64,
        path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        args: Option<Vec<String>>,
    },
    File {
        id: String,
        title: String,
        subtitle: String,
        score: f64,
        path: String,
    },
    Command {
        id: String,
        title: String,
        subtitle: String,
        score: f64,
        action_id: String,
    },
    ModuleAction {
        id: String,
        title: String,
        subtitle: String,
        score: f64,
        module: String,
        action_id: String,
    },
    Web {
        id: String,
        title: String,
        subtitle: String,
        score: f64,
        url: String,
    },
    Url {
        id: String,
        title: String,
        subtitle: String,
        score: f64,
        url: String,
    },
    Calc {
        id: String,
        title: String,
        subtitle: String,
        score: f64,
        expression: String,
        value: String,
    },
}

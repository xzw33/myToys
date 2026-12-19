use crate::error::ApiError;
use chrono::{DateTime, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionLogLine {
    pub ts: i64,
    pub run_id: String,
    pub workspace_id: String,
    pub action_id: String,
    pub action_name: String,
    #[serde(rename = "type")]
    pub action_type: String,
    pub status: String,
    pub reason: Option<String>,
    pub elapsed_ms: u64,
    pub pid: Option<u32>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunLogLine {
    pub ts: i64,
    pub run_id: String,
    pub workspace_id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub status: String,
    pub total: u32,
    pub succeeded: u32,
    pub failed: u32,
    pub skipped: u32,
    pub cancelled: u32,
    pub is_cancelled: bool,
    pub duration_ms: u64,
}

/// 工作台模块日志目录：{app_log_dir}/workbench/runs/
pub fn runs_dir(log_dir: &Path) -> PathBuf {
    log_dir.join("workbench").join("runs")
}

pub fn init(app: &AppHandle) -> Result<PathBuf, ApiError> {
    let log_dir = app
        .path()
        .app_log_dir()
        .map_err(|e| ApiError::with_source("CONFIG_WRITE_FAILED", "日志目录不可用", e))?;
    let runs = runs_dir(&log_dir);
    fs::create_dir_all(&runs).map_err(|e| ApiError::with_source("CONFIG_WRITE_FAILED", "日志目录不可用", e))?;

    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();

    cleanup_temp_scripts();
    Ok(log_dir)
}

pub fn day_file_name(ts: i64) -> String {
    let dt: DateTime<Local> = DateTime::from_timestamp_millis(ts)
        .map(|d| d.with_timezone(&Local))
        .unwrap_or_else(Local::now);
    format!("run-{}.jsonl", dt.format("%Y%m%d"))
}

fn append_line<T: Serialize>(runs: &Path, ts: i64, line: &T) {
    if let Err(e) = fs::create_dir_all(runs) {
        tracing::warn!("create log dir failed: {e}");
        return;
    }
    let path = runs.join(day_file_name(ts));
    let json = match serde_json::to_string(line) {
        Ok(j) => j,
        Err(e) => {
            tracing::warn!("serialize log line failed: {e}");
            return;
        }
    };
    let result = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .and_then(|mut f| writeln!(f, "{json}"));
    if let Err(e) = result {
        tracing::warn!("write log line failed: {e}");
    }
}

pub fn append_action(runs: &Path, line: &ActionLogLine) {
    append_line(runs, line.ts, line);
}

pub fn append_run(runs: &Path, line: &RunLogLine) {
    append_line(runs, line.ts, line);
}

/// 清理超过 retention_days 的日志文件
pub fn cleanup_old_logs(runs: &Path, retention_days: u32) {
    let Ok(entries) = fs::read_dir(runs) else { return };
    let today = Local::now().date_naive();
    for entry in entries.filter_map(|e| e.ok()) {
        let name = entry.file_name().to_string_lossy().to_string();
        let Some(date_part) = name.strip_prefix("run-").and_then(|s| s.strip_suffix(".jsonl")) else { continue };
        let Ok(date) = NaiveDate::parse_from_str(date_part, "%Y%m%d") else { continue };
        if (today - date).num_days() > retention_days as i64 {
            if let Err(e) = fs::remove_file(entry.path()) {
                tracing::warn!("remove old log {name} failed: {e}");
            }
        }
    }
}

/// 清理上次运行残留的临时脚本
pub fn cleanup_temp_scripts() {
    let dir = std::env::temp_dir().join("workbench").join("runs");
    if dir.exists() {
        let _ = fs::remove_dir_all(dir);
    }
}

pub fn tail_chars(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars {
        s.to_string()
    } else {
        chars[chars.len() - max_chars..].iter().collect()
    }
}

fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric()
}

/// 对 token / password / secret / key 后面跟着的值做掩码
pub fn sanitize(text: &str) -> String {
    const KEYS: [&str; 4] = ["password", "secret", "token", "key"];
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    'outer: while i < chars.len() {
        let at_boundary = i == 0 || !is_ident_char(chars[i - 1]);
        if at_boundary {
            for key in KEYS {
                let klen = key.len();
                if i + klen > chars.len() {
                    continue;
                }
                let seg: String = chars[i..i + klen].iter().collect::<String>().to_lowercase();
                if seg != key {
                    continue;
                }
                if i + klen < chars.len() && is_ident_char(chars[i + klen]) {
                    continue;
                }
                // 找分隔符 = 或 :（允许跳过空格与引号）
                let mut j = i + klen;
                let mut closer: Option<char> = None;
                while j < chars.len() && (chars[j] == ' ' || chars[j] == '"' || chars[j] == '\'') {
                    if chars[j] == '"' || chars[j] == '\'' {
                        closer = Some(chars[j]);
                    }
                    j += 1;
                }
                if closer.is_some() {
                    // 键名本身被引号包住时，必须紧跟 : 或 =
                    // j 已经越过引号，检查分隔符
                }
                if j >= chars.len() || (chars[j] != '=' && chars[j] != ':') {
                    continue;
                }
                // 复制键名部分（直到分隔符，剥掉键名后的引号）
                for c in &chars[i..=j] {
                    if Some(*c) != closer || *c == '=' || *c == ':' {
                        out.push(*c);
                    }
                }
                let mut k = j + 1;
                while k < chars.len() && (chars[k] == ' ' || chars[k] == '\t') {
                    out.push(chars[k]);
                    k += 1;
                }
                if k >= chars.len() {
                    i = k;
                    continue 'outer;
                }
                let quote = if chars[k] == '"' || chars[k] == '\'' {
                    let q = chars[k];
                    out.push(q);
                    k += 1;
                    Some(q)
                } else {
                    None
                };
                out.push_str("***");
                let mut m = k;
                if let Some(q) = quote {
                    while m < chars.len() && chars[m] != q && chars[m] != '\n' {
                        m += 1;
                    }
                    if m < chars.len() && chars[m] == q {
                        out.push(q);
                        m += 1;
                    }
                } else {
                    while m < chars.len()
                        && !chars[m].is_whitespace()
                        && chars[m] != ','
                        && chars[m] != ';'
                        && chars[m] != '&'
                        && chars[m] != '"'
                        && chars[m] != '\''
                    {
                        m += 1;
                    }
                }
                i = m;
                continue 'outer;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_masks_values() {
        assert_eq!(sanitize("token=abc123"), "token=***");
        assert_eq!(sanitize("password: \"s3cr3t!\" next"), "password: \"***\" next");
        assert_eq!(sanitize("api_key=xyz&x=1"), "api_key=***&x=1");
        assert_eq!(sanitize("monkey=1"), "monkey=1");
        assert_eq!(sanitize("secret: topsecret\nline2"), "secret: ***\nline2");
    }

    #[test]
    fn tail_truncates() {
        assert_eq!(tail_chars("abcdef", 3), "def");
        assert_eq!(tail_chars("ab", 3), "ab");
    }

    #[test]
    fn cleanup_removes_old_files() {
        let dir = tempfile::tempdir().unwrap();
        let runs = dir.path();
        let old = runs.join("run-20200101.jsonl");
        let today = runs.join(day_file_name(chrono::Local::now().timestamp_millis()));
        fs::write(&old, "x").unwrap();
        fs::write(&today, "x").unwrap();
        cleanup_old_logs(runs, 14);
        assert!(!old.exists());
        assert!(today.exists());
    }
}

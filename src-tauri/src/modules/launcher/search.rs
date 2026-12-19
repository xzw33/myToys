use crate::modules::launcher::calc;
use crate::modules::launcher::matcher::best_field_score;
use crate::modules::launcher::model::{LauncherConfig, SearchResult, UsageStat, WebEngine};
use crate::modules::launcher::state::LauncherState;
use std::collections::HashMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn hash_id(prefix: &str, value: &str) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    value.to_lowercase().hash(&mut h);
    format!("{prefix}:{:x}", h.finish())
}

struct Builtin {
    action_id: &'static str,
    title: &'static str,
    subtitle: &'static str,
    keywords: &'static [&'static str],
}

const BUILTINS: &[Builtin] = &[
    Builtin { action_id: "open-settings", title: "打开设置", subtitle: "myToys", keywords: &["settings", "设置", "常规"] },
    Builtin { action_id: "open-config-dir", title: "打开配置目录", subtitle: "myToys", keywords: &["config", "配置"] },
    Builtin { action_id: "open-log-dir", title: "打开日志目录", subtitle: "myToys", keywords: &["log", "日志"] },
    Builtin { action_id: "rebuild-index", title: "重建搜索索引", subtitle: "快捷启动器", keywords: &["rebuild", "index", "索引"] },
    Builtin { action_id: "hide-to-tray", title: "隐藏到托盘", subtitle: "myToys", keywords: &["hide", "tray", "隐藏"] },
    Builtin { action_id: "quit", title: "退出 myToys", subtitle: "myToys", keywords: &["quit", "exit", "退出"] },
];

fn usage_bonus(usage: &HashMap<String, UsageStat>, id: &str, now: i64) -> f64 {
    let Some(stat) = usage.get(id) else { return 0.0 };
    let count_bonus = ((1.0 + stat.count as f64).ln()) * 1.5;
    let age_ms = (now - stat.last_used_at).max(0) as f64;
    let seven_days = 7.0 * 24.0 * 3600.0 * 1000.0;
    let recency_bonus = if age_ms < seven_days {
        (1.0 - age_ms / seven_days) * 2.0
    } else {
        0.0
    };
    count_bonus + recency_bonus
}

fn encode_query(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char),
            other => out.push_str(&format!("%{:02X}", other)),
        }
    }
    out
}

fn web_result(engine: &WebEngine, query: &str, score: f64) -> SearchResult {
    let url = engine.url_template.replace("{query}", &encode_query(query));
    SearchResult::Web {
        id: hash_id("web", &(engine.id.clone() + ":" + query)),
        title: format!("使用 {} 搜索「{}」", engine.name, query),
        subtitle: engine.name.clone(),
        score,
        url,
    }
}

fn calc_result(expression: &str) -> SearchResult {
    let expr = expression.trim().to_string();
    let (value, subtitle) = match calc::eval(&expr) {
        Ok(v) => (v.clone(), format!("= {}", v)),
        Err(e) => (format!("表达式无效（{}）", e), "表达式无效".to_string()),
    };
    SearchResult::Calc {
        id: "calc".into(),
        title: expr.clone(),
        subtitle,
        score: 1000.0,
        expression: expr,
        value,
    }
}

pub fn web_engines(config: &LauncherConfig) -> Vec<WebEngine> {
    if config.settings.engines.is_empty() {
        return vec![WebEngine {
            id: "bing".into(),
            name: "必应".into(),
            keyword: Some("bing".into()),
            url_template: "https://www.bing.com/search?q={query}".into(),
        }];
    }
    config.settings.engines.clone()
}

pub fn default_engine(config: &LauncherConfig) -> WebEngine {
    let engines = web_engines(config);
    engines
        .iter()
        .find(|e| e.id == config.settings.default_engine_id)
        .cloned()
        .unwrap_or_else(|| engines[0].clone())
}

fn looks_like_url(q: &str) -> bool {
    let lower = q.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return true;
    }
    if q.chars().any(|c| c.is_whitespace()) || q.contains('\\') {
        return false;
    }
    if q.starts_with('/') || q.starts_with('.') || q.contains(":/") {
        return false;
    }
    // 裸域名（至少包含一个点，且不以点开头/结尾）
    q.contains('.') && !q.starts_with('.') && !q.ends_with('.')
}

fn normalize_url(q: &str) -> String {
    let lower = q.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        q.to_string()
    } else {
        format!("https://{}", q)
    }
}

fn path_result(q: &str) -> Option<SearchResult> {
    let trimmed = q.trim().trim_matches('"');
    if trimmed.is_empty() {
        return None;
    }
    let expanded = crate::modules::workbench::paths::expand_env(trimmed);
    let p = Path::new(&expanded);
    if !p.is_absolute() || !p.exists() {
        return None;
    }
    let title = p
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| expanded.clone());
    Some(SearchResult::File {
        id: hash_id("file", &expanded),
        title,
        subtitle: expanded.clone(),
        score: 900.0,
        path: expanded,
    })
}

fn builtin_results(query: &str, max: usize, commands_only: bool) -> Vec<SearchResult> {
    let mut out = Vec::new();
    for b in BUILTINS {
        let fields: Vec<&str> = std::iter::once(b.title)
            .chain(std::iter::once(b.subtitle))
            .chain(b.keywords.iter().copied())
            .collect();
        if let Some(score) = best_field_score(query, &fields) {
            out.push(SearchResult::Command {
                id: format!("command:{}", b.action_id),
                title: b.title.into(),
                subtitle: b.subtitle.into(),
                score,
                action_id: b.action_id.into(),
            });
        }
    }
    let _ = commands_only;
    out.sort_by(|a, b| score_of(b).partial_cmp(&score_of(a)).unwrap_or(std::cmp::Ordering::Equal));
    out.truncate(max);
    out
}

fn score_of(r: &SearchResult) -> f64 {
    match r {
        SearchResult::App { score, .. }
        | SearchResult::File { score, .. }
        | SearchResult::Command { score, .. }
        | SearchResult::ModuleAction { score, .. }
        | SearchResult::Web { score, .. }
        | SearchResult::Url { score, .. }
        | SearchResult::Calc { score, .. } => *score,
    }
}

fn title_of(r: &SearchResult) -> &str {
    match r {
        SearchResult::App { title, .. }
        | SearchResult::File { title, .. }
        | SearchResult::Command { title, .. }
        | SearchResult::ModuleAction { title, .. }
        | SearchResult::Web { title, .. }
        | SearchResult::Url { title, .. }
        | SearchResult::Calc { title, .. } => title,
    }
}

fn id_of(r: &SearchResult) -> &str {
    match r {
        SearchResult::App { id, .. }
        | SearchResult::File { id, .. }
        | SearchResult::Command { id, .. }
        | SearchResult::ModuleAction { id, .. }
        | SearchResult::Web { id, .. }
        | SearchResult::Url { id, .. }
        | SearchResult::Calc { id, .. } => id,
    }
}

fn sort_and_truncate(mut list: Vec<SearchResult>, max: usize) -> Vec<SearchResult> {
    list.sort_by(|a, b| {
        score_of(b)
            .partial_cmp(&score_of(a))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| title_of(a).to_lowercase().cmp(&title_of(b).to_lowercase()))
    });
    // 去重（同 id 保留最高分）
    let mut seen = std::collections::HashSet::new();
    list.retain(|r| seen.insert(id_of(r).to_string()));
    list.truncate(max);
    list
}

fn empty_query_results(state: &LauncherState, config: &LauncherConfig, max: usize) -> Vec<SearchResult> {
    if !config.settings.show_recents_on_empty {
        return Vec::new();
    }
    let now = now_ms();
    let apps = state.apps.read().unwrap_or_else(|e| e.into_inner()).clone();
    let files = state.files.read().unwrap_or_else(|e| e.into_inner()).clone();
    let recent = state.recent_files.read().unwrap_or_else(|e| e.into_inner()).clone();
    let actions = state.actions.read().unwrap_or_else(|e| e.into_inner()).clone();
    let mut out: Vec<SearchResult> = Vec::new();

    // 按最近使用时间排序的已使用条目（仍存在于索引中的）
    let mut usage: Vec<(&String, &UsageStat)> = config.usage.iter().collect();
    usage.sort_by(|a, b| b.1.last_used_at.cmp(&a.1.last_used_at));
    for (id, _stat) in usage.iter().take(5) {
        if let Some(a) = apps.iter().find(|a| &a.id == *id) {
            out.push(SearchResult::App {
                id: a.id.clone(),
                title: a.title.clone(),
                subtitle: a.subtitle.clone(),
                score: usage_bonus(&config.usage, &a.id, now) + 5.0,
                path: a.path.clone(),
                args: a.args.clone(),
            });
        } else if let Some(f) = files.iter().find(|f| &f.id == *id).or_else(|| recent.iter().find(|f| &f.id == *id)) {
            out.push(SearchResult::File {
                id: f.id.clone(),
                title: f.title.clone(),
                subtitle: f.subtitle.clone(),
                score: usage_bonus(&config.usage, &f.id, now) + 4.0,
                path: f.path.clone(),
            });
        } else if let Some(a) = actions.iter().find(|a| format!("module:{}:{}", a.module, a.action_id) == **id) {
            out.push(SearchResult::ModuleAction {
                id: (*id).clone(),
                title: a.title.clone(),
                subtitle: a.subtitle.clone(),
                score: usage_bonus(&config.usage, (*id).as_str(), now) + 4.0,
                module: a.module.clone(),
                action_id: a.action_id.clone(),
            });
        }
    }
    for f in recent.iter().take(5) {
        out.push(SearchResult::File {
            id: f.id.clone(),
            title: f.title.clone(),
            subtitle: f.subtitle.clone(),
            score: 1.5,
            path: f.path.clone(),
        });
    }
    for a in actions.iter().take(5) {
        out.push(SearchResult::ModuleAction {
            id: format!("module:{}:{}", a.module, a.action_id),
            title: a.title.clone(),
            subtitle: a.subtitle.clone(),
            score: 1.0,
            module: a.module.clone(),
            action_id: a.action_id.clone(),
        });
    }
    sort_and_truncate(out, max)
}

pub fn run_query(state: &LauncherState, raw: &str) -> Vec<SearchResult> {
    let config = state.snapshot();
    let max = config.settings.max_results.clamp(5, 20) as usize;
    let q = raw.trim();
    if q.is_empty() {
        return empty_query_results(state, &config, max);
    }

    // 1. 计算器
    if let Some(rest) = q.strip_prefix('=') {
        return vec![calc_result(rest)];
    }

    // 2. 网页搜索
    if let Some(rest) = q.strip_prefix('?') {
        let rest = rest.trim();
        if rest.is_empty() {
            return Vec::new();
        }
        return vec![web_result(&default_engine(&config), rest, 900.0)];
    }
    let engines = web_engines(&config);
    if let Some((first, rest)) = q.split_once(char::is_whitespace) {
        let rest = rest.trim();
        if !rest.is_empty() {
            if let Some(engine) = engines.iter().find(|e| {
                e.keyword
                    .as_deref()
                    .map(|k| !k.is_empty() && k.eq_ignore_ascii_case(first))
                    .unwrap_or(false)
            }) {
                return vec![web_result(engine, rest, 900.0)];
            }
        }
    }

    // 3. 已存在的绝对路径
    if let Some(f) = path_result(q) {
        return vec![f];
    }

    // 4. URL / 裸域名直开
    if looks_like_url(q) {
        let url = normalize_url(q);
        return vec![SearchResult::Url {
            id: hash_id("url", &url),
            title: url.clone(),
            subtitle: "打开网址".into(),
            score: 900.0,
            url,
        }];
    }

    let now = now_ms();
    let usage = &config.usage;

    // 5. > 命令模式：只匹配内置命令与模块动作
    if let Some(rest) = q.strip_prefix('>') {
        let rest = rest.trim();
        if rest.is_empty() {
            let mut list = builtin_results("", max, true);
            let actions = state.actions.read().unwrap_or_else(|e| e.into_inner()).clone();
            for a in actions {
                list.push(SearchResult::ModuleAction {
                    id: format!("module:{}:{}", a.module, a.action_id),
                    title: a.title,
                    subtitle: a.subtitle,
                    score: 0.5,
                    module: a.module,
                    action_id: a.action_id,
                });
            }
            return sort_and_truncate(list, max);
        }
        let mut list = builtin_results(rest, max * 2, true);
        let actions = state.actions.read().unwrap_or_else(|e| e.into_inner()).clone();
        for a in actions {
            let mut fields: Vec<&str> = vec![a.title.as_str(), a.subtitle.as_str()];
            fields.extend(a.keywords.iter().map(|s| s.as_str()));
            if let Some(score) = best_field_score(rest, &fields) {
                let id = format!("module:{}:{}", a.module, a.action_id);
                list.push(SearchResult::ModuleAction {
                    id: id.clone(),
                    title: a.title,
                    subtitle: a.subtitle,
                    score: score * 2.6 + usage_bonus(usage, &id, now),
                    module: a.module,
                    action_id: a.action_id,
                });
            }
        }
        return sort_and_truncate(list, max);
    }

    // 6. 普通混合搜索：应用、文件、模块动作、内置命令
    let mut list: Vec<SearchResult> = Vec::new();

    let apps = state.apps.read().unwrap_or_else(|e| e.into_inner()).clone();
    for a in &apps {
        if let Some(score) = best_field_score(q, &[a.title.as_str(), a.path.as_str()]) {
            let weighted = score * 3.0 + usage_bonus(usage, &a.id, now);
            list.push(SearchResult::App {
                id: a.id.clone(),
                title: a.title.clone(),
                subtitle: a.subtitle.clone(),
                score: weighted,
                path: a.path.clone(),
                args: a.args.clone(),
            });
        }
    }

    let recent = state.recent_files.read().unwrap_or_else(|e| e.into_inner()).clone();
    for f in &recent {
        if let Some(score) = best_field_score(q, &[f.name_lower.as_str(), f.title.as_str()]) {
            list.push(SearchResult::File {
                id: f.id.clone(),
                title: f.title.clone(),
                subtitle: f.subtitle.clone(),
                score: score * 2.2 + usage_bonus(usage, &f.id, now),
                path: f.path.clone(),
            });
        }
    }
    let q_lower = q.to_lowercase();
    let q_chars: Vec<char> = q_lower.chars().collect();
    let files_guard = state.files.read().unwrap_or_else(|e| e.into_inner());
    for f in files_guard.iter() {
        let matched = crate::modules::launcher::matcher::fuzzy_score_prepared(&f.name_lower, &q_lower, &q_chars)
            .or_else(|| crate::modules::launcher::matcher::fuzzy_score_prepared(&f.dir_lower, &q_lower, &q_chars));
        if let Some(score) = matched {
            list.push(SearchResult::File {
                id: f.id.clone(),
                title: f.title.clone(),
                subtitle: f.subtitle.clone(),
                score: score * 1.7 + usage_bonus(usage, &f.id, now),
                path: f.path.clone(),
            });
        }
    }
    drop(files_guard);

    let actions = state.actions.read().unwrap_or_else(|e| e.into_inner()).clone();
    for a in actions {
        let mut fields: Vec<&str> = vec![a.title.as_str(), a.subtitle.as_str()];
        fields.extend(a.keywords.iter().map(|s| s.as_str()));
        if let Some(score) = best_field_score(q, &fields) {
            let id = format!("module:{}:{}", a.module, a.action_id);
            list.push(SearchResult::ModuleAction {
                id: id.clone(),
                title: a.title,
                subtitle: a.subtitle,
                score: score * 2.6 + usage_bonus(usage, &id, now),
                module: a.module,
                action_id: a.action_id,
            });
        }
    }

    list.extend(builtin_results(q, max * 2, false));
    sort_and_truncate(list, max)
}

#[allow(dead_code)]
fn _hash_used() -> String {
    hash_id("x", "y")
}

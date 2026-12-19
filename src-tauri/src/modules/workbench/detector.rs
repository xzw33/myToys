use crate::modules::workbench::focus;
use crate::modules::workbench::paths;
use std::path::PathBuf;
use sysinfo::{ProcessesToUpdate, System};

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub exe: Option<PathBuf>,
}

/// 枚举全部进程并按候选名 / exePath 匹配。匹配忽略大小写。
/// 多个命中时：拥有可见顶层窗口的进程优先，其次 PID 最小者。
pub fn find_process(candidates: &[String], exe_path: Option<&str>) -> Option<ProcessInfo> {
    let exe_norm = exe_path
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| paths::normalize_for_compare(&paths::expand_env(s)));

    let cands: Vec<String> = candidates
        .iter()
        .map(|c| c.trim().to_lowercase())
        .filter(|c| !c.is_empty())
        .map(|c| c.strip_suffix(".exe").unwrap_or(&c).to_string())
        .collect();

    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);

    let mut hits: Vec<ProcessInfo> = Vec::new();
    for (pid, process) in sys.processes() {
        let name = process.name().to_string_lossy().to_string();
        let name_l = name.to_lowercase();
        let stem_l = name_l.strip_suffix(".exe").unwrap_or(&name_l).to_string();
        let mut matched = cands.contains(&stem_l);
        let exe_buf = process.exe().map(|p| p.to_path_buf());
        if !matched {
            if let (Some(expected), Some(actual)) = (&exe_norm, &exe_buf) {
                if paths::normalize_for_compare(&actual.to_string_lossy()) == *expected {
                    matched = true;
                }
            }
        }
        if matched {
            hits.push(ProcessInfo { pid: pid.as_u32(), name, exe: exe_buf });
        }
    }
    if hits.is_empty() {
        return None;
    }
    hits.sort_by_key(|h| (if focus::has_visible_window(h.pid) { 0u8 } else { 1u8 }, h.pid));
    hits.into_iter().next()
}

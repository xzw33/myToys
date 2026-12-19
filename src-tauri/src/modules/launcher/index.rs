use crate::modules::launcher::state::{AppEntry, AppSource, FileEntry, LauncherState};
use crate::modules::workbench::paths;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

const MAX_FILES: usize = 200_000;
const MAX_DEPTH: usize = 6;

fn hash_id(prefix: &str, value: &str) -> String {
    let mut h = DefaultHasher::new();
    value.to_lowercase().hash(&mut h);
    format!("{prefix}:{:x}", h.finish())
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn collect_lnks(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 8 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        if path.is_dir() {
            collect_lnks(&path, depth + 1, out);
        } else if path
            .extension()
            .map(|e| e.eq_ignore_ascii_case("lnk"))
            .unwrap_or(false)
        {
            out.push(path);
        }
    }
}

/// 扫描注册表 App Paths（HKLM / HKCU），返回真实 exe 路径条目
fn scan_app_paths() -> Vec<AppEntry> {
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Foundation::{ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER,
        HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY, REG_EXPAND_SZ, REG_SZ, REG_VALUE_TYPE,
    };

    let mut out = Vec::new();
    let subkey: Vec<u16> = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut roots = Vec::new();
    unsafe {
        for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
            let mut hkey = HKEY::default();
            let rc = RegOpenKeyExW(
                root,
                PCWSTR(subkey.as_ptr()),
                0,
                KEY_READ | KEY_WOW64_64KEY,
                &mut hkey,
            );
            if rc == ERROR_SUCCESS {
                roots.push(hkey);
            }
        }

        for hkey in roots {
            let mut index = 0u32;
            loop {
                let mut name_buf = [0u16; 256];
                let mut name_len = name_buf.len() as u32;
                let rc = RegEnumKeyExW(
                    hkey,
                    index,
                    PWSTR(name_buf.as_mut_ptr()),
                    &mut name_len,
                    None,
                    PWSTR::null(),
                    None,
                    None,
                );
                if rc == ERROR_NO_MORE_ITEMS {
                    break;
                }
                if rc != ERROR_SUCCESS {
                    break;
                }
                index += 1;
                let sub_name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
                if sub_name.trim().is_empty() {
                    continue;
                }
                let sub_w: Vec<u16> = sub_name.encode_utf16().chain(std::iter::once(0)).collect();
                let mut app_key = HKEY::default();
                if RegOpenKeyExW(
                    hkey,
                    PCWSTR(sub_w.as_ptr()),
                    0,
                    KEY_READ | KEY_WOW64_64KEY,
                    &mut app_key,
                ) != ERROR_SUCCESS
                {
                    continue;
                }
                let mut size = 0u32;
                let mut ty = REG_VALUE_TYPE::default();
                let rc = RegQueryValueExW(
                    app_key,
                    PCWSTR::null(),
                    None,
                    Some(&mut ty),
                    None,
                    Some(&mut size),
                );
                if rc == ERROR_SUCCESS && size > 0 && (ty == REG_SZ || ty == REG_EXPAND_SZ) {
                    let mut data = vec![0u8; size as usize];
                    let rc2 = RegQueryValueExW(
                        app_key,
                        PCWSTR::null(),
                        None,
                        Some(&mut ty),
                        Some(data.as_mut_ptr()),
                        Some(&mut size),
                    );
                    if rc2 == ERROR_SUCCESS {
                        let units: Vec<u16> = data
                            .chunks_exact(2)
                            .map(|c| u16::from_le_bytes([c[0], c[1]]))
                            .collect();
                        let len = units.iter().position(|&c| c == 0).unwrap_or(units.len());
                        let raw = String::from_utf16_lossy(&units[..len]);
                        let path = paths::expand_env(raw.trim().trim_matches('"'));
                        if !path.is_empty() && Path::new(&path).exists() {
                            let stem = sub_name
                                .strip_suffix(".exe")
                                .or_else(|| sub_name.strip_suffix(".EXE"))
                                .unwrap_or(&sub_name)
                                .trim()
                                .to_string();
                            if !stem.is_empty() {
                                out.push(AppEntry {
                                    id: hash_id("app", &path),
                                    title: stem,
                                    subtitle: path.clone(),
                                    path,
                                    args: None,
                                    source: AppSource::AppPath,
                                });
                            }
                        }
                    }
                }
                let _ = RegCloseKey(app_key);
            }
            let _ = RegCloseKey(hkey);
        }
    }
    out
}

pub fn build_apps() -> Vec<AppEntry> {
    let mut by_title: HashMap<String, AppEntry> = HashMap::new();

    // 1. 开始菜单快捷方式（用户 + 公共）
    let mut lnks = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        collect_lnks(
            &PathBuf::from(&appdata).join("Microsoft").join("Windows").join("Start Menu").join("Programs"),
            0,
            &mut lnks,
        );
    }
    if let Ok(programdata) = std::env::var("ProgramData") {
        collect_lnks(
            &PathBuf::from(&programdata).join("Microsoft").join("Windows").join("Start Menu").join("Programs"),
            0,
            &mut lnks,
        );
    }
    for lnk in lnks {
        let Some(stem) = lnk.file_stem().and_then(|s| s.to_str()) else { continue };
        let title = stem.trim().to_string();
        if title.is_empty() {
            continue;
        }
        let path = lnk.to_string_lossy().to_string();
        let key = title.to_lowercase();
        by_title.entry(key).or_insert_with(|| AppEntry {
            id: hash_id("app", &path),
            title,
            subtitle: path.clone(),
            path,
            args: None,
            source: AppSource::StartMenu,
        });
    }

    // 2. 注册表 App Paths（真实 exe 路径，优先于同名开始菜单快捷方式）
    for entry in scan_app_paths() {
        by_title.insert(entry.title.to_lowercase(), entry);
    }

    // 3. WindowsApps 应用执行别名（.exe）
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let alias_dir = PathBuf::from(local).join("Microsoft").join("WindowsApps");
        if let Ok(entries) = fs::read_dir(&alias_dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                let path = entry.path();
                if !path
                    .extension()
                    .map(|e| e.eq_ignore_ascii_case("exe"))
                    .unwrap_or(false)
                {
                    continue;
                }
                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else { continue };
                let title = stem.trim().to_string();
                if title.is_empty() {
                    continue;
                }
                let path_str = path.to_string_lossy().to_string();
                // 应用执行别名优先于开始菜单里的同名快捷方式
                by_title.insert(
                    title.to_lowercase(),
                    AppEntry {
                        id: hash_id("app", &path_str),
                        title,
                        subtitle: path_str.clone(),
                        path: path_str,
                        args: None,
                        source: AppSource::Alias,
                    },
                );
            }
        }
    }

    let mut list: Vec<AppEntry> = by_title.into_values().collect();
    list.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    list
}

const NOISE_DIRS: [&str; 12] = [
    "appdata",
    "windows",
    "program files",
    "program files (x86)",
    "$recycle.bin",
    "system volume information",
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    "programdata",
];

fn build_recent_files() -> Vec<FileEntry> {
    let mut items: Vec<(i64, FileEntry)> = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        let recent_dir = PathBuf::from(appdata).join("Microsoft").join("Windows").join("Recent");
        if let Ok(entries) = fs::read_dir(&recent_dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                let path = entry.path();
                if !path
                    .extension()
                    .map(|e| e.eq_ignore_ascii_case("lnk"))
                    .unwrap_or(false)
                {
                    continue;
                }
                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else { continue };
                let title = stem.trim().to_string();
                if title.is_empty() {
                    continue;
                }
                let modified = entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as i64)
                    .unwrap_or(0);
                let path_str = path.to_string_lossy().to_string();
                items.push((
                    modified,
                    FileEntry {
                        id: hash_id("file", &path_str),
                        title: title.clone(),
                        subtitle: "最近使用".into(),
                        path: path_str.clone(),
                        name_lower: title.to_lowercase(),
                        dir_lower: String::new(),
                    },
                ));
            }
        }
    }
    items.sort_by(|a, b| b.0.cmp(&a.0));
    items.into_iter().take(50).map(|(_, f)| f).collect()
}

fn scan_dir(
    dir: &Path,
    depth: usize,
    out: &mut Vec<FileEntry>,
    seen: &mut std::collections::HashSet<String>,
) {
    if depth > MAX_DEPTH || out.len() >= MAX_FILES {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.filter_map(|e| e.ok()) {
        if out.len() >= MAX_FILES {
            return;
        }
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else { continue };
        let low = name.to_lowercase();
        if low.starts_with('.') {
            continue;
        }
        let is_dir = path.is_dir();
        if is_dir {
            if NOISE_DIRS.contains(&low.as_str()) {
                continue;
            }
            // 不跟随符号链接 / 重解析点（避免循环）
            if entry.file_type().map(|t| t.is_symlink()).unwrap_or(false) {
                continue;
            }
        }
        let path_str = path.to_string_lossy().to_string();
        let key = path_str.to_lowercase();
        if seen.insert(key.clone()) {
            let parent = path
                .parent()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();
            out.push(FileEntry {
                id: hash_id("file", &path_str),
                title: name.to_string(),
                subtitle: parent.clone(),
                path: path_str,
                name_lower: low,
                dir_lower: parent.to_lowercase(),
            });
        }
        if is_dir {
            scan_dir(&path, depth + 1, out, seen);
        }
    }
}

fn build_file_index(roots: &[String]) -> Vec<FileEntry> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for root in roots {
        let expanded = paths::expand_env(root);
        if expanded.trim().is_empty() {
            continue;
        }
        let p = PathBuf::from(&expanded);
        if p.exists() && p.is_dir() {
            scan_dir(&p, 0, &mut out, &mut seen);
        }
    }
    out
}

/// 后台构建应用索引与文件索引（不阻塞 UI / 启动）
pub fn spawn_build(app: AppHandle) {
    std::thread::spawn(move || {
        let Some(state) = app.try_state::<LauncherState>() else { return };
        let config = state.snapshot();
        state.apps_ready.store(false, Ordering::SeqCst);
        let apps = build_apps();
        *state.apps.write().unwrap_or_else(|e| e.into_inner()) = apps;
        state.apps_ready.store(true, Ordering::SeqCst);
        let _ = app.emit("launcher://index-status", state.index_status());

        if config.settings.file_search_enabled {
            state.files_building.store(true, Ordering::SeqCst);
            let _ = app.emit("launcher://index-status", state.index_status());
            let recent = build_recent_files();
            let files = build_file_index(&config.settings.file_search_roots);
            *state.recent_files.write().unwrap_or_else(|e| e.into_inner()) = recent;
            state.files_indexed.store(files.len() as u32, Ordering::SeqCst);
            *state.files.write().unwrap_or_else(|e| e.into_inner()) = files;
            state.files_building.store(false, Ordering::SeqCst);
        } else {
            state.recent_files.write().unwrap_or_else(|e| e.into_inner()).clear();
            state.files.write().unwrap_or_else(|e| e.into_inner()).clear();
            state.files_indexed.store(0, Ordering::SeqCst);
        }
        let _ = app.emit("launcher://index-status", state.index_status());
    });
}

#[allow(dead_code)]
fn _keep_now_ms_used() -> i64 {
    now_ms()
}

use crate::modules::workbench::paths;
use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::Path;
use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED, STGM_READ,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindow, GetWindowLongW, GetWindowRect, GetWindowTextLengthW,
    GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, GWL_EXSTYLE, GW_OWNER,
    WS_EX_TOOLWINDOW,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppChoice {
    pub key: String,
    pub name: String,
    pub exe_path: String,
    /// 用于提取软件本身图标的路径（通常是快捷方式解析后的真实 exe，避免快捷方式箭头叠加）
    pub icon_path: String,
    pub process_name: Option<String>,
    pub working_dir: Option<String>,
    pub subtitle: String,
    pub origin: String, // installed | active
    pub pid: Option<u32>,
    pub window_title: Option<String>,
}

fn hash_id(prefix: &str, value: &str) -> String {
    let mut h = DefaultHasher::new();
    value.to_lowercase().hash(&mut h);
    format!("{prefix}:{:x}", h.finish())
}

struct LnkInfo {
    target: String,
    arguments: String,
    working_dir: String,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn wide_to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len]).trim().to_string()
}

/// 解析 .lnk 快捷方式的目标、参数、起始位置（调用方需已初始化 COM）
unsafe fn resolve_lnk_no_init(path: &str) -> Option<LnkInfo> {
    let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
    let persist: IPersistFile = link.cast().ok()?;
    let path_w = wide(path);
    persist.Load(PCWSTR(path_w.as_ptr()), STGM_READ).ok()?;

    let mut path_buf = vec![0u16; 1024];
    let _ = link.GetPath(&mut path_buf, std::ptr::null_mut(), 0);
    let target = paths::expand_env(&wide_to_string(&path_buf));
    if target.is_empty() {
        return None;
    }
    let mut args_buf = vec![0u16; 2048];
    let _ = link.GetArguments(&mut args_buf);
    let arguments = wide_to_string(&args_buf);
    let mut wd_buf = vec![0u16; 1024];
    let _ = link.GetWorkingDirectory(&mut wd_buf);
    let working_dir = paths::expand_env(&wide_to_string(&wd_buf));
    Some(LnkInfo { target, arguments, working_dir })
}

fn is_executable_target(path: &str) -> bool {
    matches!(paths::extension_lower(path).as_str(), "exe" | "bat" | "cmd" | "com")
}

fn title_is_bad(title: &str) -> bool {
    let t = title.trim().to_lowercase();
    if t.is_empty() {
        return true;
    }
    const BAD_SUBSTR: &[&str] = &[
        "uninstall",
        "uninst",
        "卸载",
        "删除",
        "移除",
        "修复",
        "repair",
        "modify",
        "readme",
        "read me",
        "documentation",
        "manual",
        "manuals",
        "pydoc",
        "gethelp",
        "app cert kit",
        "手册",
        "文档",
        "帮助",
        "release notes",
        "revision history",
        "what's new",
        "whatsnew",
        "更新日志",
        "最新版本里",
        "官网",
        "website",
        "homepage",
        "license",
        "许可",
        "eula",
        "sample",
        "example",
        "示例",
        "bug report",
        "error report",
        "error reporter",
        "crash report",
        "crash reporter",
        "崩溃报告",
        "错误报告",
        "recovery",
        "updater",
        "更新程序",
        "install manager",
        "安装管理",
        "install additional",
        "日志",
        "log viewer",
        "logviewer",
        "配置",
        "设置",
    ];
    if BAD_SUBSTR.iter().any(|k| t.contains(k)) {
        return true;
    }
    // 英文短词按单词边界匹配，避免把 Logitech 之类的名称误判为日志工具
    t.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .any(|w| {
            matches!(
                w,
                "faq"
                    | "faqs"
                    | "docs"
                    | "help"
                    | "remove"
                    | "delete"
                    | "update"
                    | "updates"
                    | "log"
                    | "logs"
                    | "config"
                    | "configuration"
                    | "settings"
            )
        })
}

/// 开始菜单中属于系统管理/辅助工具的目录，不作为“已安装软件”列出
fn is_system_menu_entry(path: &str) -> bool {
    let p = path.to_lowercase().replace('/', "\\");
    if !p.contains("\\start menu\\programs\\") {
        return false;
    }
    const BLOCKED_DIRS: &[&str] = &["\\administrative tools\\", "\\system tools\\", "\\accessibility\\"];
    BLOCKED_DIRS.iter().any(|d| p.contains(d))
}

/// 只用于记录来源/预读的启动参数，不影响实际启动效果
fn is_benign_launch_args(args: &str) -> bool {
    args.split_whitespace().all(|a| {
        let l = a.to_lowercase();
        l.starts_with("/prefetch:")
            || l.starts_with("--source-shortcut-location")
            || l.starts_with("--single-argument")
            || l.starts_with("-single-argument")
    })
}

fn target_is_bad(target_path: &str, arguments: &str) -> bool {
    let target_l = target_path.to_lowercase().replace('/', "\\");
    // MSI 缓存目录里的图标/卸载程序等广告式快捷方式目标
    if target_l.contains("\\windows\\installer\\") {
        return true;
    }
    if matches!(paths::extension_lower(target_path).as_str(), "ico" | "msi" | "msp" | "dll") {
        return true;
    }
    let stem = Path::new(target_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    if stem.is_empty() {
        return false;
    }
    const BAD_STEM_SUBSTR: &[&str] = &[
        "uninstall",
        "uninst",
        "unwise",
        "unins",
        "bugreport",
        "errorreport",
        "crashreport",
        "updater",
        "update",
        "installmanager",
        "amdinstallmanager",
        "recovery",
        "recover",
        "mcpserver",
        "packagemanagerserver",
        "imeconfig",
        "ksomisc",
        "appverif",
        "documentation",
        "gamebarelevatedft_alias",
    ];
    if BAD_STEM_SUBSTR.iter().any(|k| stem.contains(k)) {
        return true;
    }
    if matches!(
        stem.as_str(),
        "control" | "mmc" | "explorer" | "rundll32" | "tabtip" | "wab" | "wabmig" | "iediagcmd" | "iexplore"
    ) {
        return true;
    }
    let args = arguments.trim().to_lowercase();
    if !args.is_empty() {
        if args.contains("uninstall") || args.contains("--remove") || args.contains("/uninstall") {
            return true;
        }
        // msiexec /x、/uninstall、/repair 等维护参数
        if args.contains(" /x") || args.starts_with("/x") || args.contains(" /repair") || args.starts_with("/repair") {
            return true;
        }
    }
    false
}

fn skip_installed(
    title: &str,
    entry_path: &str,
    target_path: Option<&str>,
    arguments: &str,
    current_exe: &str,
) -> bool {
    if title_is_bad(title) {
        return true;
    }
    if is_system_menu_entry(entry_path) {
        return true;
    }
    if target_path
        .map(|t| target_is_bad(t, arguments))
        .unwrap_or(false)
    {
        return true;
    }
    // 快捷方式未解析出目标时，也检查快捷方式文件名对应的 exe 名
    if target_path.is_none() && target_is_bad(entry_path, arguments) {
        return true;
    }
    let norm_exe = paths::normalize_for_compare(entry_path);
    if !current_exe.is_empty() && norm_exe == current_exe {
        return true;
    }
    let target_l = target_path.unwrap_or(entry_path).to_lowercase();
    let target_stem = Path::new(&target_l)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if matches!(target_stem, "msiexec" | "uninst" | "uninstall" | "unins000") {
        return true;
    }
    let exe_stem = paths::file_stem(entry_path).unwrap_or_default().to_lowercase();
    exe_stem.contains("uninstall") || exe_stem.contains("unins")
}

fn name_quality(name: &str) -> i32 {
    let mut score = 0i32;
    if !name.chars().all(|c| c.is_ascii_lowercase() || !c.is_ascii_alphabetic()) {
        score += 2;
    }
    if name.contains(' ') || name.chars().any(|c| !c.is_ascii()) {
        score += 2;
    }
    score + name.chars().count().min(20) as i32
}

/// 解析 .lnk 快捷方式的目标路径（自行初始化 COM），供图标提取等场景复用
pub fn resolve_shortcut_target(path: &str) -> Option<String> {
    let co = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let result = unsafe { resolve_lnk_no_init(path) }.map(|info| info.target);
    if co.is_ok() {
        unsafe { CoUninitialize() };
    }
    result
}

/// 扫描电脑上已安装的应用（开始菜单快捷方式 + 注册表 App Paths + WindowsApps 执行别名），
/// 尝试解析快捷方式到真实 exe，并过滤卸载/帮助类条目与重复项。
pub fn list_installed_apps() -> Vec<AppChoice> {
    let entries = crate::modules::launcher::index::build_apps();
    let current_exe = std::env::current_exe()
        .ok()
        .map(|p| paths::normalize_for_compare(&p.to_string_lossy()))
        .unwrap_or_default();

    let co = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let mut by_key: HashMap<String, AppChoice> = HashMap::new();

    for entry in entries {
        let ext = paths::extension_lower(&entry.path);
        let (exe_path, process_name, working_dir, target_opt, arguments, dedupe_key) =
            if ext == "lnk" {
                if let Some(info) = unsafe { resolve_lnk_no_init(&entry.path) } {
                    let target_exists = Path::new(&info.target).is_file();
                    let target_ok = target_exists && is_executable_target(&info.target);
                    let lnk_wd = if !info.working_dir.is_empty()
                        && Path::new(&info.working_dir).is_dir()
                    {
                        Some(info.working_dir.clone())
                    } else {
                        paths::parent_dir(&info.target)
                    };
                    let target_stem = paths::file_stem(&info.target);
                    let target_lower = info.target.to_lowercase();
                    let args_trim = info.arguments.trim();
                    if (args_trim.is_empty() || is_benign_launch_args(args_trim)) && target_ok {
                        let wd = lnk_wd.unwrap_or_default();
                        (
                            info.target.clone(),
                            target_stem,
                            if wd.is_empty() { None } else { Some(wd) },
                            Some(info.target),
                            String::new(),
                            target_lower,
                        )
                    } else {
                        // 带参数或目标不是可直接执行的 exe：保留快捷方式本身，由 ShellExecuteEx 启动
                        let dedupe = if target_exists {
                            format!("{}|{}", target_lower, args_trim.to_lowercase())
                        } else {
                            entry.path.to_lowercase()
                        };
                        (
                            entry.path.clone(),
                            target_stem.or_else(|| paths::file_stem(&entry.path)),
                            lnk_wd,
                            Some(info.target),
                            info.arguments,
                            dedupe,
                        )
                    }
                } else {
                    (
                        entry.path.clone(),
                        paths::file_stem(&entry.path),
                        None,
                        None,
                        String::new(),
                        entry.path.to_lowercase(),
                    )
                }
            } else {
                let wd = paths::parent_dir(&entry.path);
                (
                    entry.path.clone(),
                    paths::file_stem(&entry.path),
                    wd,
                    None,
                    String::new(),
                    entry.path.to_lowercase(),
                )
            };

        if skip_installed(
            &entry.title,
            &entry.path,
            target_opt.as_deref(),
            &arguments,
            &current_exe,
        ) {
            continue;
        }
        let process_name = process_name.filter(|s| !s.trim().is_empty());
        let subtitle = if exe_path.eq_ignore_ascii_case(&entry.path) {
            entry.path.clone()
        } else {
            exe_path.clone()
        };
        let icon_path = if ext == "lnk" {
            match target_opt.as_deref() {
                Some(target)
                    if Path::new(target).is_file()
                        && paths::extension_lower(target) == "exe" =>
                {
                    target.to_string()
                }
                _ => entry.path.clone(),
            }
        } else if paths::extension_lower(&entry.path) == "exe"
            && entry.path.to_lowercase().contains("\\appdata\\local\\microsoft\\windowsapps\\")
        {
            // WindowsApps 执行别名是 AppExecLink 存根，直接取图标会得到通用图标；
            // 解析到包内真实 exe 后再提取图标
            crate::modules::workbench::icons::resolve_exec_alias_target(&entry.path)
                .unwrap_or_else(|| entry.path.clone())
        } else {
            entry.path.clone()
        };
        let candidate = AppChoice {
            key: hash_id("installed", &dedupe_key),
            name: entry.title.trim().to_string(),
            exe_path,
            icon_path,
            process_name,
            working_dir: working_dir.filter(|s| !s.trim().is_empty()),
            subtitle,
            origin: "installed".into(),
            pid: None,
            window_title: None,
        };
        match by_key.get(&dedupe_key) {
            Some(existing) if name_quality(&existing.name) >= name_quality(&candidate.name) => {}
            _ => {
                by_key.insert(dedupe_key, candidate);
            }
        }
    }

    if co.is_ok() {
        unsafe { CoUninitialize() };
    }

    let mut out: Vec<AppChoice> = by_key.into_values().collect();
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

// ---------- 当前桌面激活的软件（有可见顶层窗口的正在运行应用） ----------

struct WindowHit {
    pid: u32,
    title: String,
    area: i64,
}

struct ActiveCtx {
    current_pid: u32,
    items: Vec<WindowHit>,
}

unsafe extern "system" fn enum_active_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut ActiveCtx);
    if !IsWindowVisible(hwnd).as_bool() {
        return true.into();
    }
    if let Ok(owner) = GetWindow(hwnd, GW_OWNER) {
        if !owner.0.is_null() {
            return true.into();
        }
    }
    let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if (ex & WS_EX_TOOLWINDOW.0) != 0 {
        return true.into();
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == 0 || pid == ctx.current_pid {
        return true.into();
    }
    let len = GetWindowTextLengthW(hwnd);
    if len <= 0 {
        return true.into();
    }
    let mut buf = vec![0u16; (len + 1) as usize];
    let n = GetWindowTextW(hwnd, &mut buf);
    let title = String::from_utf16_lossy(&buf[..n.max(0) as usize]).trim().to_string();
    if title.is_empty() {
        return true.into();
    }
    let mut cls_buf = [0u16; 128];
    let ncls = GetClassNameW(hwnd, &mut cls_buf);
    let class = String::from_utf16_lossy(&cls_buf[..ncls.max(0) as usize]);
    if matches!(
        class.as_str(),
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    ) {
        return true.into();
    }
    let mut rect = RECT::default();
    let area = if GetWindowRect(hwnd, &mut rect).is_ok() {
        (rect.right - rect.left) as i64 * (rect.bottom - rect.top) as i64
    } else {
        0
    };
    ctx.items.push(WindowHit { pid, title, area });
    true.into()
}

fn strip_zero_width(input: &str) -> String {
    input
        .chars()
        .filter(|c| !matches!(c, '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{FEFF}'))
        .collect()
}

fn friendly_active_name(title: &str, exe_stem: &str) -> String {
    if exe_stem.eq_ignore_ascii_case("explorer") {
        return "文件资源管理器".into();
    }
    let cleaned = strip_zero_width(title);
    let t = cleaned.trim();
    if let Some((_, last)) = t.rsplit_once(" - ") {
        let last = last.trim();
        if !last.is_empty() && last.chars().count() <= 32 {
            return last.to_string();
        }
    }
    t.to_string()
}

/// 枚举当前桌面正在运行、拥有可见顶层窗口的应用（按 exe 合并多个窗口）
pub fn list_active_desktop_apps() -> Vec<AppChoice> {
    let current_pid = std::process::id();
    let mut ctx = ActiveCtx { current_pid, items: Vec::new() };
    unsafe {
        let _ = EnumWindows(Some(enum_active_proc), LPARAM(&mut ctx as *mut _ as isize));
    }
    if ctx.items.is_empty() {
        return Vec::new();
    }

    const SKIP_PROCESSES: &[&str] = &[
        "applicationframehost",
        "searchhost",
        "startmenuexperiencehost",
        "shellexperiencehost",
        "lockapp",
        "textinputhost",
        "systemsettings",
    ];
    let current_exe = std::env::current_exe()
        .ok()
        .map(|p| paths::normalize_for_compare(&p.to_string_lossy()))
        .unwrap_or_default();

    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

    // exe 路径小写 -> (exe 路径, pid, 窗口面积, 窗口标题)
    let mut groups: HashMap<String, (String, u32, i64, String)> = HashMap::new();
    for hit in ctx.items {
        let Some(proc) = sys.process(sysinfo::Pid::from_u32(hit.pid)) else {
            continue;
        };
        let Some(exe_buf) = proc.exe() else {
            continue;
        };
        let exe_path = exe_buf.to_string_lossy().to_string();
        if exe_path.trim().is_empty() {
            continue;
        }
        let stem = paths::file_stem(&exe_path).unwrap_or_default();
        let stem_l = stem.to_lowercase();
        if SKIP_PROCESSES.contains(&stem_l.as_str()) {
            continue;
        }
        if !current_exe.is_empty() && paths::normalize_for_compare(&exe_path) == current_exe {
            continue;
        }
        let key = exe_path.to_lowercase();
        match groups.get_mut(&key) {
            Some(existing) => {
                if hit.area > existing.2 {
                    existing.1 = hit.pid;
                    existing.2 = hit.area;
                    existing.3 = hit.title;
                }
            }
            None => {
                groups.insert(key, (exe_path, hit.pid, hit.area, hit.title));
            }
        }
    }

    let mut out: Vec<AppChoice> = groups
        .into_values()
        .map(|(exe_path, pid, _area, title)| {
            let stem = paths::file_stem(&exe_path).unwrap_or_default();
            let name = friendly_active_name(&title, &stem);
            AppChoice {
                key: hash_id("active", &exe_path),
                name,
                working_dir: paths::parent_dir(&exe_path),
                process_name: if stem.is_empty() { None } else { Some(stem) },
                subtitle: format!("{} · PID {}", exe_path, pid),
                icon_path: exe_path.clone(),
                exe_path,
                origin: "active".into(),
                pid: Some(pid),
                window_title: Some(title),
            }
        })
        .collect();
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn friendly_active_name_prefers_last_title_segment() {
        assert_eq!(friendly_active_name("笔记 - 记事本", "notepad"), "记事本");
        assert_eq!(
            friendly_active_name("index.ts - project - Visual Studio Code", "Code"),
            "Visual Studio Code"
        );
        assert_eq!(friendly_active_name("微信", "WeChat"), "微信");
        assert_eq!(friendly_active_name("Downloads", "explorer"), "文件资源管理器");
    }

    #[test]
    fn skip_rules_filter_uninstall_helpers_and_system_entries() {
        let cur = paths::normalize_for_compare("C:\\mytoys\\mytoys.exe");
        // 标题关键词：卸载/删除/帮助/文档/日志/配置/更新等
        assert!(skip_installed("卸载 Foo", "C:\\Foo\\Foo.lnk", None, "", ""));
        assert!(skip_installed("删除 Foo", "C:\\Foo\\Foo.lnk", None, "", ""));
        assert!(skip_installed("Foo Help", "C:\\Foo\\Foo.exe", None, "", ""));
        assert!(skip_installed("Inno Setup Documentation", "C:\\Foo\\a.lnk", None, "", ""));
        assert!(skip_installed("Inno Setup FAQ", "C:\\Foo\\a.lnk", None, "", ""));
        assert!(skip_installed("火绒日志", "C:\\Foo\\a.lnk", None, "", ""));
        assert!(skip_installed("配置工具", "C:\\Foo\\a.lnk", None, "", ""));
        assert!(skip_installed("EA app 更新程序", "C:\\Foo\\a.lnk", None, "", ""));
        // 目标 exe 是卸载/报错/更新/管理工具
        assert!(skip_installed("Foo", "C:\\Foo\\Foo.lnk", Some("C:\\Foo\\uninstall.exe"), "", ""));
        assert!(skip_installed("AMD Bug Report Tool", "C:\\Foo\\a.lnk", Some("C:\\Windows\\SysWOW64\\AMDBugReportTool.exe"), "", ""));
        assert!(skip_installed("EA Error Reporter", "C:\\Foo\\a.lnk", Some("C:\\Foo\\ErrorReporter.exe"), "", ""));
        assert!(skip_installed("Foo", "C:\\Foo\\Foo.lnk", Some("C:\\Windows\\System32\\msiexec.exe"), "/x {GUID}", ""));
        assert!(skip_installed("Foo", "C:\\Foo\\Foo.lnk", Some("C:\\Windows\\System32\\control.exe"), "", ""));
        // 系统管理/辅助工具目录
        let admin = "C:\\ProgramData\\Microsoft\\Windows\\Start Menu\\Programs\\Administrative Tools\\Task Manager.lnk";
        assert!(skip_installed("Task Manager", admin, Some("C:\\Windows\\System32\\Taskmgr.exe"), "", ""));
        // 本程序自身
        assert!(skip_installed("myToys", "C:\\mytoys\\mytoys.exe", None, "", &cur));
        // 正常应用保留
        assert!(!skip_installed("Visual Studio Code", "C:\\Apps\\Code.lnk", Some("C:\\Apps\\Code.exe"), "", &cur));
        assert!(!skip_installed("Google Chrome", "C:\\Start Menu\\Programs\\Google Chrome.lnk", Some("C:\\Apps\\chrome.exe"), "", &cur));
        assert!(!skip_installed("Logitech G HUB", "C:\\Apps\\lghub.lnk", Some("C:\\Apps\\lghub.exe"), "", &cur));
    }

    #[test]
    fn name_quality_prefers_friendly_display_names() {
        assert!(name_quality("Google Chrome") > name_quality("chrome"));
        assert!(name_quality("Microsoft Edge") > name_quality("msedge"));
        assert!(name_quality("Windows Media Player") > name_quality("mplayer2"));
    }

    #[test]
    #[ignore = "依赖当前机器的应用与桌面窗口"]
    fn scan_installed_and_active_smoke() {
        let installed = list_installed_apps();
        eprintln!("installed count = {}", installed.len());
        for app in installed.iter().take(15) {
            eprintln!("  installed: {} ||| {} ||| {:?}", app.name, app.exe_path, app.process_name);
        }
        let mut keys = std::collections::HashSet::new();
        for app in &installed {
            assert!(keys.insert(app.key.clone()), "duplicate key {}", app.key);
            assert!(!app.name.trim().is_empty());
            assert!(!app.exe_path.trim().is_empty());
        }

        let active = list_active_desktop_apps();
        eprintln!("active count = {}", active.len());
        for app in active.iter().take(12) {
            eprintln!("  active: {} -> {} ({:?})", app.name, app.exe_path, app.window_title);
        }
        for app in &active {
            assert_eq!(app.origin, "active");
            assert!(app.pid.is_some());
            assert!(!app.exe_path.trim().is_empty());
        }
    }
}

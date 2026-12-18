use std::ffi::c_void;
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, EnumWindows, GetForegroundWindow, GetWindow, GetWindowLongW, GetWindowRect,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    SetForegroundWindow, ShowWindow, GWL_EXSTYLE, GW_OWNER, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE,
    WS_EX_TOOLWINDOW,
};
use windows::Win32::Foundation::BOOL;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};

#[derive(Debug, Clone)]
pub struct WindowInfo {
    pub hwnd: isize,
    pub title: String,
    pub area: i64,
}

struct EnumCtx {
    pid: u32,
    list: Vec<WindowInfo>,
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> windows::Win32::Foundation::BOOL {
    let ctx = &mut *(lparam.0 as *mut EnumCtx);
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid != ctx.pid || pid == 0 {
        return true.into();
    }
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
    let len = GetWindowTextLengthW(hwnd);
    if len <= 0 {
        return true.into();
    }
    let mut buf = vec![0u16; (len + 1) as usize];
    let n = GetWindowTextW(hwnd, &mut buf);
    let title = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
    if title.trim().is_empty() {
        return true.into();
    }
    let mut rect = RECT::default();
    let area = if GetWindowRect(hwnd, &mut rect).is_ok() {
        (rect.right - rect.left) as i64 * (rect.bottom - rect.top) as i64
    } else {
        0
    };
    ctx.list.push(WindowInfo { hwnd: hwnd.0 as isize, title, area });
    true.into()
}

/// 返回属于 pid 的可见顶层窗口（按面积降序）
pub fn windows_for_pid(pid: u32) -> Vec<WindowInfo> {
    let mut ctx = EnumCtx { pid, list: Vec::new() };
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut ctx as *mut _ as isize));
    }
    ctx.list.sort_by_key(|w| std::cmp::Reverse(w.area));
    ctx.list
}

pub fn find_main_window(pid: u32) -> Option<WindowInfo> {
    windows_for_pid(pid).into_iter().next()
}

pub fn has_visible_window(pid: u32) -> bool {
    find_main_window(pid).is_some()
}

fn to_hwnd(raw: isize) -> HWND {
    HWND(raw as *mut c_void)
}

/// 聚焦指定进程的主窗口。仅当窗口最小化时才 SW_RESTORE。
pub fn focus_window(pid: u32) -> Result<(), String> {
    let Some(win) = find_main_window(pid) else {
        return Err("未找到可聚焦的窗口".into());
    };
    unsafe {
        let hwnd = to_hwnd(win.hwnd);
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        let target_tid = GetWindowThreadProcessId(hwnd, None);
        let current_tid = GetCurrentThreadId();
        let attached = AttachThreadInput(current_tid, target_tid, BOOL(1)).as_bool();
        let ok = SetForegroundWindow(hwnd).as_bool();
        let _ = BringWindowToTop(hwnd);
        if attached {
            let _ = AttachThreadInput(current_tid, target_tid, BOOL(0));
        }
        let fg = GetForegroundWindow();
        if fg == hwnd || ok {
            Ok(())
        } else {
            Err("权限不足或系统阻止切换前台窗口".into())
        }
    }
}

/// 对已找到的窗口应用最小化 / 最大化（不无条件 SW_RESTORE）
pub fn apply_window_state(hwnd_raw: isize, state: &str) {
    unsafe {
        let hwnd = to_hwnd(hwnd_raw);
        match state {
            "minimized" => {
                let _ = ShowWindow(hwnd, SW_MINIMIZE);
            }
            "maximized" => {
                if IsIconic(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                }
                let _ = ShowWindow(hwnd, SW_MAXIMIZE);
            }
            _ => {}
        }
    }
}

/// 轮询至多 timeout 找到该 pid 的可见顶层窗口，并按状态调整
pub fn wait_and_apply_window_state(pid: u32, state: &str, timeout: std::time::Duration) {
    if state != "minimized" && state != "maximized" {
        return;
    }
    let deadline = std::time::Instant::now() + timeout;
    loop {
        if let Some(win) = find_main_window(pid) {
            apply_window_state(win.hwnd, state);
            return;
        }
        if std::time::Instant::now() >= deadline {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

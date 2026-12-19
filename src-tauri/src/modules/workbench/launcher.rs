use std::ffi::c_void;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Threading::{GetExitCodeProcess, GetProcessId, WaitForSingleObject};
use windows::Win32::UI::Shell::{
    ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOCLOSEPROCESS, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW,
};
use windows::Win32::UI::WindowsAndMessaging::{SW_SHOWMAXIMIZED, SW_SHOWMINIMIZED, SW_SHOWNORMAL};

pub enum LaunchError {
    PermissionDenied(String),
    LaunchFailed(String),
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 按 Windows 命令行规则引用单个参数：
/// 整体加双引号；引号前的连续反斜杠加倍并转义引号；结尾的反斜杠加倍。
pub fn quote_arg(arg: &str) -> String {
    let mut out = String::with_capacity(arg.len() + 2);
    out.push('"');
    let mut pending_backslashes = 0usize;
    for ch in arg.chars() {
        if ch == '\\' {
            pending_backslashes += 1;
        } else if ch == '"' {
            for _ in 0..(pending_backslashes * 2 + 1) {
                out.push('\\');
            }
            out.push('"');
            pending_backslashes = 0;
        } else {
            for _ in 0..pending_backslashes {
                out.push('\\');
            }
            pending_backslashes = 0;
            out.push(ch);
        }
    }
    for _ in 0..(pending_backslashes * 2) {
        out.push('\\');
    }
    out.push('"');
    out
}

pub fn build_parameters(args: &[String]) -> String {
    args.iter().map(|a| quote_arg(a)).collect::<Vec<_>>().join(" ")
}

pub fn nshow_for(window_state: &str) -> i32 {
    match window_state {
        "minimized" => SW_SHOWMINIMIZED.0,
        "maximized" => SW_SHOWMAXIMIZED.0,
        _ => SW_SHOWNORMAL.0,
    }
}

/// 通过 ShellExecuteExW 启动 .lnk / .msc / .url 等非可执行文件。
/// 返回 (pid, 进程句柄原始值)，句柄用于早退观察，由 wait_process_exit 关闭。
pub fn shell_execute(
    path: &str,
    args: &[String],
    working_dir: Option<&str>,
    nshow: i32,
) -> Result<(u32, isize), LaunchError> {
    unsafe {
        let co_initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let file_w = wide(path);
        let params_w = if args.is_empty() { None } else { Some(wide(&build_parameters(args))) };
        let dir_w = working_dir.filter(|s| !s.is_empty()).map(wide);
        let verb_w = wide("open");

        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
        info.lpVerb = PCWSTR(verb_w.as_ptr());
        info.lpFile = PCWSTR(file_w.as_ptr());
        info.lpParameters = match &params_w {
            Some(v) => PCWSTR(v.as_ptr()),
            None => PCWSTR::null(),
        };
        info.lpDirectory = match &dir_w {
            Some(v) => PCWSTR(v.as_ptr()),
            None => PCWSTR::null(),
        };
        info.nShow = nshow;

        let result = ShellExecuteExW(&mut info);
        if co_initialized {
            CoUninitialize();
        }
        match result {
            Ok(()) => {
                let h = info.hProcess;
                if h.0.is_null() {
                    Ok((0, 0))
                } else {
                    let pid = GetProcessId(h);
                    Ok((pid, h.0 as isize))
                }
            }
            Err(e) => {
                let raw = e.code().0 as u32;
                let last = GetLastError().0;
                let code = if (raw & 0xFFFF_0000) == 0x8007_0000 { raw & 0xFFFF } else { last };
                if code == 1223 {
                    Err(LaunchError::PermissionDenied(
                        "操作已取消或该程序需要管理员权限，V1 不支持自动提权".into(),
                    ))
                } else {
                    Err(LaunchError::LaunchFailed(format!("ShellExecuteEx 启动失败（错误码 {code}）：{e}")))
                }
            }
        }
    }
}

/// 等待进程退出至多 timeout_ms。返回退出码；超时返回 None。无论如何都会关闭句柄。
pub fn wait_process_exit(handle_raw: isize, timeout_ms: u64) -> Option<u32> {
    if handle_raw == 0 {
        return None;
    }
    unsafe {
        let h = HANDLE(handle_raw as *mut c_void);
        let wait = WaitForSingleObject(h, timeout_ms as u32);
        let result = if wait == WAIT_OBJECT_0 {
            let mut code = 0u32;
            if GetExitCodeProcess(h, &mut code).is_ok() {
                Some(code)
            } else {
                Some(0)
            }
        } else {
            None
        };
        let _ = CloseHandle(h);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoting_rules() {
        assert_eq!(quote_arg("plain"), "\"plain\"");
        assert_eq!(quote_arg("a b"), "\"a b\"");
        assert_eq!(quote_arg("a\"b"), "\"a\\\"b\"");
        assert_eq!(quote_arg("dir\\"), "\"dir\\\\\"");
        assert_eq!(build_parameters(&["x".into(), "y z".into()]), "\"x\" \"y z\"");
        assert!(quote_arg("C:\\Program Files\\a b.exe").starts_with('"'));
    }
}

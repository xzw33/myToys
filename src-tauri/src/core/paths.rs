use std::path::Path;

/// 展开 %VAR% 环境变量；无法展开的变量原样保留。
#[cfg(windows)]
pub fn expand_env(input: &str) -> String {
    use windows::core::PCWSTR;
    use windows::Win32::System::Environment::ExpandEnvironmentStringsW;

    if !input.contains('%') {
        return input.to_string();
    }
    let wide: Vec<u16> = input.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let needed = ExpandEnvironmentStringsW(PCWSTR(wide.as_ptr()), None);
        if needed == 0 {
            return input.to_string();
        }
        let mut buf = vec![0u16; needed as usize];
        let written = ExpandEnvironmentStringsW(PCWSTR(wide.as_ptr()), Some(&mut buf));
        if written == 0 || written > needed {
            return input.to_string();
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len])
    }
}

#[cfg(not(windows))]
pub fn expand_env(input: &str) -> String {
    let mut out = String::new();
    let mut rest = input;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        if let Some(end) = after.find('%') {
            let name = &after[..end];
            match std::env::var(name) {
                Ok(v) if !name.is_empty() => out.push_str(&v),
                _ => {
                    out.push('%');
                    out.push_str(name);
                    out.push('%');
                }
            }
            rest = &after[end + 1..];
        } else {
            out.push('%');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

pub fn is_absolute(path: &str) -> bool {
    Path::new(path).is_absolute()
}

pub fn exists(path: &str) -> bool {
    !path.is_empty() && Path::new(path).exists()
}

pub fn parent_dir(path: &str) -> Option<String> {
    Path::new(path).parent().map(|p| p.to_string_lossy().to_string()).filter(|s| !s.is_empty())
}

/// 文件主名（去扩展名），如 "Code.exe" -> "Code"
pub fn file_stem(path: &str) -> Option<String> {
    Path::new(path).file_stem().map(|s| s.to_string_lossy().to_string()).filter(|s| !s.is_empty())
}

pub fn extension_lower(path: &str) -> String {
    Path::new(path).extension().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// 是否是可以直接用 CreateProcess / Command 启动的可执行文件
pub fn is_command_executable(path: &str) -> bool {
    matches!(extension_lower(path).as_str(), "exe" | "bat" | "cmd" | "com")
}

/// 路径比较用规范化：优先 canonicalize，失败则仅做小写（Windows 不区分大小写）
pub fn normalize_for_compare(path: &str) -> String {
    match std::fs::canonicalize(path) {
        Ok(p) => {
            let s = p.to_string_lossy().to_string();
            // 去掉 Windows 的 \\?\ 前缀方便比较
            let s = s.strip_prefix(r"\\?\").map(|x| x.to_string()).unwrap_or(s);
            s.to_lowercase()
        }
        Err(_) => path.to_lowercase(),
    }
}

pub fn is_windows_apps(path: &str) -> bool {
    path.to_lowercase().replace('/', "\\").contains("\\windowsapps\\")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_detection() {
        assert!(is_command_executable("C:/a/Code.EXE"));
        assert!(is_command_executable("a.bat"));
        assert!(!is_command_executable("a.lnk"));
        assert!(!is_command_executable("a.msc"));
    }

    #[test]
    fn stem_and_parent() {
        assert_eq!(file_stem("C:\\Apps\\Code.exe").as_deref(), Some("Code"));
        assert_eq!(parent_dir("C:\\Apps\\Code.exe").as_deref(), Some("C:\\Apps"));
        assert!(is_windows_apps("C:\\Program Files\\WindowsApps\\Foo.exe"));
        assert!(!is_windows_apps("C:\\Windows\\notepad.exe"));
    }
}

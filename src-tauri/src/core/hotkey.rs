use crate::model::{AppConfig, HotkeyError};
use crate::state::AppState;
use std::collections::HashMap;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

const MOD_ORDER: [&str; 4] = ["Ctrl", "Shift", "Alt", "Super"];

const KEY_NAMES: [(&str, &str); 47] = [
    ("BACKQUOTE", "Backquote"),
    ("BACKSLASH", "Backslash"),
    ("BRACKETLEFT", "BracketLeft"),
    ("BRACKETRIGHT", "BracketRight"),
    ("PAUSE", "Pause"),
    ("PAUSEBREAK", "Pause"),
    ("COMMA", "Comma"),
    ("EQUAL", "Equal"),
    ("MINUS", "Minus"),
    ("PERIOD", "Period"),
    ("QUOTE", "Quote"),
    ("SEMICOLON", "Semicolon"),
    ("SLASH", "Slash"),
    ("BACKSPACE", "Backspace"),
    ("CAPSLOCK", "CapsLock"),
    ("ENTER", "Enter"),
    ("RETURN", "Enter"),
    ("SPACE", "Space"),
    ("SPACEBAR", "Space"),
    ("TAB", "Tab"),
    ("DELETE", "Delete"),
    ("DEL", "Delete"),
    ("END", "End"),
    ("HOME", "Home"),
    ("INSERT", "Insert"),
    ("INS", "Insert"),
    ("PAGEDOWN", "PageDown"),
    ("PGDN", "PageDown"),
    ("PAGEUP", "PageUp"),
    ("PGUP", "PageUp"),
    ("PRINTSCREEN", "PrintScreen"),
    ("SCROLLLOCK", "ScrollLock"),
    ("ARROWDOWN", "ArrowDown"),
    ("DOWN", "ArrowDown"),
    ("ARROWLEFT", "ArrowLeft"),
    ("LEFT", "ArrowLeft"),
    ("ARROWRIGHT", "ArrowRight"),
    ("RIGHT", "ArrowRight"),
    ("ARROWUP", "ArrowUp"),
    ("UP", "ArrowUp"),
    ("NUMLOCK", "NumLock"),
    ("ESCAPE", "Escape"),
    ("ESC", "Escape"),
    ("NUMPADADD", "NumpadAdd"),
    ("NUMPADSUBTRACT", "NumpadSubtract"),
    ("NUMPADMULTIPLY", "NumpadMultiply"),
    ("NUMPADDIVIDE", "NumpadDivide"),
];

fn normalize_key(tok: &str) -> Result<String, String> {
    let up = tok.to_ascii_uppercase();
    let chars: Vec<char> = tok.chars().collect();
    if chars.len() == 1 {
        let c = chars[0];
        if c.is_ascii_alphabetic() {
            return Ok(format!("Key{}", c.to_ascii_uppercase()));
        }
        if c.is_ascii_digit() {
            return Ok(format!("Digit{c}"));
        }
    }
    if up.starts_with("KEY") && up.len() == 4 && up.as_bytes()[3].is_ascii_uppercase() {
        return Ok(format!("Key{}", &up[3..]));
    }
    if up.starts_with("DIGIT") && up.len() == 6 && up.as_bytes()[5].is_ascii_digit() {
        return Ok(format!("Digit{}", &up[5..]));
    }
    if up.starts_with("NUMPAD") && up.len() == 7 && up.as_bytes()[6].is_ascii_digit() {
        return Ok(format!("Numpad{}", &up[6..]));
    }
    if up.starts_with('F') && up.len() >= 2 && up.len() <= 3 && up[1..].chars().all(|c| c.is_ascii_digit()) {
        let n: u32 = up[1..].parse().unwrap_or(0);
        if (1..=24).contains(&n) {
            return Ok(up);
        }
    }
    for (alias, canonical) in KEY_NAMES {
        if up == alias {
            return Ok(canonical.to_string());
        }
    }
    Err(format!("无法识别的按键：{tok}"))
}

/// 解析快捷键为规范形式："Ctrl+Shift+Alt+Super+<Key>"，修饰键固定顺序
pub fn canonicalize_hotkey(input: &str) -> Result<String, String> {
    let raw = input.trim();
    if raw.is_empty() {
        return Err("快捷键为空".into());
    }
    let tokens: Vec<&str> = raw.split('+').map(|t| t.trim()).collect();
    if tokens.iter().any(|t| t.is_empty()) {
        return Err("快捷键格式无效".into());
    }
    let mut mods = [false; 4];
    let mut key: Option<String> = None;
    for tok in &tokens {
        let low = tok.to_ascii_lowercase();
        let mod_idx = match low.as_str() {
            "ctrl" | "control" => Some(0usize),
            "shift" => Some(1),
            "alt" | "option" => Some(2),
            "super" | "cmd" | "command" | "meta" => Some(3),
            "cmdorctrl" | "cmdorcontrol" | "commandorctrl" | "commandorcontrol" => Some(0),
            _ => None,
        };
        if let Some(i) = mod_idx {
            if key.is_some() {
                return Err("修饰键必须写在主键之前".into());
            }
            mods[i] = true;
        } else {
            if key.is_some() {
                return Err("只能包含一个主键".into());
            }
            key = Some(normalize_key(tok)?);
        }
    }
    let Some(k) = key else {
        return Err("缺少主键".into());
    };
    if !mods.iter().any(|b| *b) {
        return Err("至少需要一个修饰键".into());
    }
    let mut parts: Vec<&str> = Vec::new();
    for (i, m) in MOD_ORDER.iter().enumerate() {
        if mods[i] {
            parts.push(m);
        }
    }
    Ok(format!("{}+{}", parts.join("+"), k))
}

fn hotkey_error(ws_id: &str, ws_name: &str, hotkey: &str, code: &str, message: &str) -> HotkeyError {
    HotkeyError {
        workspace_id: ws_id.to_string(),
        workspace_name: ws_name.to_string(),
        hotkey: hotkey.to_string(),
        code: code.to_string(),
        message: message.to_string(),
    }
}

/// 重建全部全局快捷键。调用前先 unregister_all 避免重复绑定。
/// 注册失败不阻断，结果通过 hotkey://errors 与 get_config().hotkeyErrors 返回。
pub fn rebuild_hotkeys(app: &AppHandle, config: &AppConfig) -> Vec<HotkeyError> {
    let gs = app.global_shortcut();
    if let Err(e) = gs.unregister_all() {
        tracing::warn!("unregister_all hotkeys failed: {e}");
    }
    let mut errors: Vec<HotkeyError> = Vec::new();
    let mut seen: HashMap<String, String> = HashMap::new(); // canonical → workspace name

    for ws in &config.workspaces {
        let Some(raw) = ws.hotkey.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let canonical = match canonicalize_hotkey(raw) {
            Ok(c) => c,
            Err(_) => {
                errors.push(hotkey_error(&ws.id, &ws.name, raw, "HOTKEY_INVALID", "快捷键格式无效"));
                continue;
            }
        };
        if let Some(other_name) = seen.get(&canonical) {
            errors.push(hotkey_error(
                &ws.id,
                &ws.name,
                raw,
                "HOTKEY_DUPLICATE",
                &format!("与工作区「{other_name}」重复"),
            ));
            continue;
        }
        let shortcut = match canonical.parse::<Shortcut>() {
            Ok(s) => s,
            Err(_) => {
                errors.push(hotkey_error(&ws.id, &ws.name, raw, "HOTKEY_INVALID", "快捷键格式无效"));
                continue;
            }
        };
        let ws_id = ws.id.clone();
        let registered = gs.on_shortcut(shortcut, move |app, _sc, ev| {
            if ev.state() == ShortcutState::Pressed {
                on_hotkey(app, &ws_id);
            }
        });
        match registered {
            Ok(()) => {
                seen.insert(canonical, ws.name.clone());
            }
            Err(e) => errors.push(hotkey_error(
                &ws.id,
                &ws.name,
                raw,
                "HOTKEY_CONFLICT",
                &format!("已被其他程序占用：{e}"),
            )),
        }
    }

    let _ = app.emit("hotkey://errors", serde_json::json!({ "errors": errors }));
    if let Some(state) = app.try_state::<AppState>() {
        *state.startup.hotkey_errors.lock().unwrap_or_else(|e| e.into_inner()) = errors.clone();
    }
    errors
}

/// 热键触发：只 emit 与 spawn，绝不阻塞事件循环线程；默认不弹出主窗口
fn on_hotkey(app: &AppHandle, workspace_id: &str) {
    let _ = app.emit("hotkey://triggered", serde_json::json!({ "workspaceId": workspace_id }));
    let show = app
        .try_state::<AppState>()
        .map(|s| s.lock_config().settings.show_window_on_hotkey)
        .unwrap_or(false);
    if show {
        crate::tray::show_main(app);
    }
    if let Err(e) = crate::commands::run_cmd::run_workspace_with_app(app.clone(), workspace_id.to_string()) {
        // RUN_IN_PROGRESS / WORKSPACE_NOT_FOUND：主窗口可见时由前端提示，隐藏时尝试通过托盘气泡/事件提示
        let _ = app.emit("run://rejected", &e);
        if let Some(tray) = app.try_state::<tauri::tray::TrayIcon>() {
            let _ = tray.set_tooltip(Some(format!("工作台：{}", e.message)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_forms() {
        assert_eq!(canonicalize_hotkey("Ctrl+Alt+Digit1").unwrap(), "Ctrl+Alt+Digit1");
        assert_eq!(canonicalize_hotkey("ctrl + alt + 1").unwrap(), "Ctrl+Alt+Digit1");
        assert_eq!(canonicalize_hotkey("Shift+KeyQ").unwrap(), "Shift+KeyQ");
        assert_eq!(canonicalize_hotkey("Alt+Shift+q").unwrap(), "Shift+Alt+KeyQ");
        assert_eq!(canonicalize_hotkey("Super+F5").unwrap(), "Super+F5");
        assert_eq!(canonicalize_hotkey("Control+Meta+Esc").unwrap(), "Ctrl+Super+Escape");
        assert_eq!(canonicalize_hotkey("CmdOrCtrl+Space").unwrap(), "Ctrl+Space");
    }

    #[test]
    fn rejects_invalid() {
        assert!(canonicalize_hotkey("").is_err());
        assert!(canonicalize_hotkey("Ctrl+Shift").is_err());
        assert!(canonicalize_hotkey("F5").is_err());
        assert!(canonicalize_hotkey("KeyA").is_err());
        assert!(canonicalize_hotkey("Ctrl+Alt").is_err());
        assert!(canonicalize_hotkey("Ctrl+A+B").is_err());
        assert!(canonicalize_hotkey("Ctrl+UnknownKey").is_err());
        assert!(canonicalize_hotkey("KeyA+Ctrl").is_err());
    }
}

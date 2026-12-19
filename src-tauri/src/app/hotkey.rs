use crate::app::model::HotkeyError;
use crate::state::AppState;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, MutexGuard};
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

pub fn module_display_name(module: &str) -> &str {
    match module {
        "workbench" => "工作台",
        "launcher" => "快速启动器",
        "paste" => "高级粘贴",
        "picker" => "颜色选取器",
        other => other,
    }
}

#[derive(Debug, Clone)]
pub struct HotkeyDef {
    pub module: &'static str,
    pub owner_id: String,
    pub owner_name: String,
    pub hotkey: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisteredHotkey {
    pub module: String,
    pub owner_id: String,
    pub owner_name: String,
    pub canonical: String,
}

pub struct PlannedHotkey {
    pub canonical: String,
    pub owner_id: String,
    pub owner_name: String,
    pub shortcut: Shortcut,
}

#[derive(Default)]
pub struct SyncPlan {
    pub unregister: Vec<String>,
    pub register: Vec<PlannedHotkey>,
    pub keep: HashMap<String, RegisteredHotkey>,
    pub errors: Vec<HotkeyError>,
}

/// 纯计算：给定某模块最新定义与当前已注册表，算出需要注销/注册/保留的项并处理查重。
pub fn plan_sync(
    module: &'static str,
    defs: &[HotkeyDef],
    existing: &HashMap<String, RegisteredHotkey>,
) -> SyncPlan {
    let mut used: HashMap<String, (String, String)> = existing
        .iter()
        .filter(|(_, e)| e.module != module)
        .map(|(k, e)| (k.clone(), (e.module.clone(), e.owner_name.clone())))
        .collect();
    let mut accepted: BTreeMap<String, RegisteredHotkey> = BTreeMap::new();
    let mut errors = Vec::new();

    for def in defs {
        let raw = def.hotkey.trim();
        if raw.is_empty() {
            continue;
        }
        let canonical = match canonicalize_hotkey(raw) {
            Ok(c) => c,
            Err(msg) => {
                errors.push(HotkeyError {
                    module: module.to_string(),
                    owner_id: def.owner_id.clone(),
                    owner_name: def.owner_name.clone(),
                    hotkey: raw.to_string(),
                    code: "HOTKEY_INVALID".into(),
                    message: msg,
                });
                continue;
            }
        };
        if let Some((other_module, other_owner)) = used.get(&canonical) {
            let message = if other_module == module {
                format!("与「{other_owner}」重复")
            } else {
                format!("与模块「{}」的「{other_owner}」重复", module_display_name(other_module))
            };
            errors.push(HotkeyError {
                module: module.to_string(),
                owner_id: def.owner_id.clone(),
                owner_name: def.owner_name.clone(),
                hotkey: canonical,
                code: "HOTKEY_DUPLICATE".into(),
                message,
            });
            continue;
        }
        if canonical.parse::<Shortcut>().is_err() {
            errors.push(HotkeyError {
                module: module.to_string(),
                owner_id: def.owner_id.clone(),
                owner_name: def.owner_name.clone(),
                hotkey: canonical,
                code: "HOTKEY_INVALID".into(),
                message: "快捷键格式无效".into(),
            });
            continue;
        }
        used.insert(canonical.clone(), (module.to_string(), def.owner_name.clone()));
        accepted.insert(
            canonical.clone(),
            RegisteredHotkey {
                module: module.to_string(),
                owner_id: def.owner_id.clone(),
                owner_name: def.owner_name.clone(),
                canonical,
            },
        );
    }

    let mut unregister = Vec::new();
    let mut keep = HashMap::new();
    for (canonical, old) in existing.iter().filter(|(_, e)| e.module == module) {
        match accepted.get(canonical) {
            Some(new) if new.owner_id == old.owner_id => {
                keep.insert(canonical.clone(), new.clone());
            }
            _ => unregister.push(canonical.clone()),
        }
    }
    let mut register = Vec::new();
    for (canonical, new) in accepted {
        let already = existing
            .get(&canonical)
            .map(|o| o.module == module && o.owner_id == new.owner_id)
            .unwrap_or(false);
        if already {
            continue;
        }
        let shortcut = canonical.parse::<Shortcut>().expect("canonical shortcut validated");
        register.push(PlannedHotkey {
            canonical,
            owner_id: new.owner_id,
            owner_name: new.owner_name,
            shortcut,
        });
    }

    SyncPlan { unregister, register, keep, errors }
}

#[derive(Default)]
pub struct RegistryInner {
    pub entries: HashMap<String, RegisteredHotkey>,
    pub errors_by_module: BTreeMap<String, Vec<HotkeyError>>,
}

impl RegistryInner {
    pub fn all_errors(&self) -> Vec<HotkeyError> {
        self.errors_by_module.values().flatten().cloned().collect()
    }
}

#[derive(Default)]
pub struct HotkeyRegistry {
    inner: Mutex<RegistryInner>,
}

impl HotkeyRegistry {
    pub fn lock(&self) -> MutexGuard<'_, RegistryInner> {
        self.inner.lock().unwrap_or_else(|e| {
            tracing::warn!("hotkey registry poisoned, recovering");
            e.into_inner()
        })
    }

    pub fn errors(&self) -> Vec<HotkeyError> {
        self.lock().all_errors()
    }
}

fn dispatch(app: &AppHandle, module: &str, owner_id: &str) {
    match module {
        "workbench" => crate::modules::workbench::hotkey::on_hotkey_triggered(app, owner_id),
        "launcher" => crate::modules::launcher::hotkey::on_hotkey_triggered(app),
        _ => {}
    }
}

/// 用某模块最新的定义列表同步全局热键注册中心。
/// 只注销/注册本模块发生变化的项，不影响其他模块已注册的热键。
/// 返回重建后的全量 HotkeyError，并 emit app://hotkey-errors。
pub fn sync_module(
    app: &AppHandle,
    module: &'static str,
    defs: Vec<HotkeyDef>,
) -> Vec<HotkeyError> {
    let Some(state) = app.try_state::<AppState>() else {
        tracing::warn!("sync_module called before AppState managed ({module})");
        return Vec::new();
    };
    let gs = app.global_shortcut();
    let mut guard = state.hotkeys.lock();
    let plan = plan_sync(module, &defs, &guard.entries);
    let mut errors = plan.errors;

    for canonical in &plan.unregister {
        if let Ok(sc) = canonical.parse::<Shortcut>() {
            if let Err(e) = gs.unregister(sc) {
                tracing::warn!("unregister hotkey {canonical} failed: {e}");
            }
        }
    }
    guard.entries.retain(|_, e| e.module != module);
    for (canonical, entry) in plan.keep {
        guard.entries.insert(canonical, entry);
    }
    for planned in plan.register {
        let shortcut = planned.shortcut;
        let owner_for_cb = planned.owner_id.clone();
        let registered = gs.on_shortcut(shortcut, move |app, _sc, ev| {
            if ev.state() == ShortcutState::Pressed {
                dispatch(app, module, &owner_for_cb);
            }
        });
        match registered {
            Ok(()) => {
                guard.entries.insert(
                    planned.canonical.clone(),
                    RegisteredHotkey {
                        module: module.to_string(),
                        owner_id: planned.owner_id,
                        owner_name: planned.owner_name,
                        canonical: planned.canonical,
                    },
                );
            }
            Err(e) => {
                errors.push(HotkeyError {
                    module: module.to_string(),
                    owner_id: planned.owner_id,
                    owner_name: planned.owner_name,
                    hotkey: planned.canonical,
                    code: "HOTKEY_CONFLICT".into(),
                    message: format!("已被其他程序占用：{e}"),
                });
            }
        }
    }

    guard.errors_by_module.insert(module.to_string(), errors.clone());
    let all = guard.all_errors();
    drop(guard);

    let _ = app.emit("app://hotkey-errors", serde_json::json!({ "errors": all }));
    *state
        .startup
        .hotkey_errors
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = all.clone();
    all
}

/// 查询某规范热键是否被其他模块注册（导入时用于跨模块冲突清理）
pub fn registered_by_other(
    app: &AppHandle,
    module: &str,
    canonical: &str,
) -> Option<RegisteredHotkey> {
    let state = app.try_state::<AppState>()?;
    let guard = state.hotkeys.lock();
    guard.entries.get(canonical).filter(|e| e.module != module).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(module: &'static str, owner_id: &str, owner_name: &str, hotkey: &str) -> HotkeyDef {
        HotkeyDef {
            module,
            owner_id: owner_id.into(),
            owner_name: owner_name.into(),
            hotkey: hotkey.into(),
        }
    }

    fn reg(module: &str, owner_id: &str, owner_name: &str, canonical: &str) -> RegisteredHotkey {
        RegisteredHotkey {
            module: module.into(),
            owner_id: owner_id.into(),
            owner_name: owner_name.into(),
            canonical: canonical.into(),
        }
    }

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

    #[test]
    fn plan_sync_keeps_same_owner_and_registers_new() {
        let existing = HashMap::from([("Ctrl+Alt+Digit1".into(), reg("workbench", "ws_1", "编码", "Ctrl+Alt+Digit1"))]);
        let defs = vec![
            def("workbench", "ws_1", "编码", "Ctrl+Alt+Digit1"),
            def("workbench", "ws_2", "文档", "Ctrl+Alt+Digit2"),
        ];
        let plan = plan_sync("workbench", &defs, &existing);
        assert!(plan.errors.is_empty());
        assert_eq!(plan.keep.len(), 1);
        assert!(plan.keep.contains_key("Ctrl+Alt+Digit1"));
        assert_eq!(plan.register.len(), 1);
        assert_eq!(plan.register[0].canonical, "Ctrl+Alt+Digit2");
        assert!(plan.unregister.is_empty());
    }

    #[test]
    fn plan_sync_diff_unregisters_removed_and_changed() {
        let existing = HashMap::from([
            ("Ctrl+Alt+Digit1".into(), reg("workbench", "ws_1", "编码", "Ctrl+Alt+Digit1")),
            ("Ctrl+Alt+Digit2".into(), reg("workbench", "ws_2", "文档", "Ctrl+Alt+Digit2")),
        ]);
        // ws_1 改变快捷键，ws_2 移除
        let defs = vec![def("workbench", "ws_1", "编码", "Ctrl+Alt+Digit9")];
        let plan = plan_sync("workbench", &defs, &existing);
        let mut removed = plan.unregister.clone();
        removed.sort();
        assert_eq!(removed, vec!["Ctrl+Alt+Digit1", "Ctrl+Alt+Digit2"]);
        assert_eq!(plan.register.len(), 1);
        assert_eq!(plan.register[0].canonical, "Ctrl+Alt+Digit9");
        assert!(plan.keep.is_empty());
    }

    #[test]
    fn plan_sync_rejects_duplicates_within_module_and_across_modules() {
        let existing = HashMap::from([
            ("Ctrl+Alt+Digit5".into(), reg("launcher", "global", "快速启动器", "Ctrl+Alt+Digit5")),
            ("Ctrl+Alt+Digit1".into(), reg("workbench", "ws_1", "编码", "Ctrl+Alt+Digit1")),
        ]);
        let defs = vec![
            def("workbench", "ws_1", "编码", "Ctrl+Alt+Digit1"),
            def("workbench", "ws_2", "文档", "ctrl+alt+1"), // 与 ws_1 规范化后重复
            def("workbench", "ws_3", "其他", "Ctrl+Alt+Digit5"), // 与 launcher 跨模块重复
            def("workbench", "ws_4", "无效", "Ctrl+Shift"), // 格式非法
        ];
        let plan = plan_sync("workbench", &defs, &existing);
        assert!(plan.keep.contains_key("Ctrl+Alt+Digit1"));
        assert!(plan.register.is_empty());
        assert_eq!(plan.errors.len(), 3);
        let dup_same = plan.errors.iter().find(|e| e.owner_id == "ws_2").unwrap();
        assert_eq!(dup_same.code, "HOTKEY_DUPLICATE");
        assert!(dup_same.message.contains("ws_1") || dup_same.message.contains("编码"));
        let dup_cross = plan.errors.iter().find(|e| e.owner_id == "ws_3").unwrap();
        assert_eq!(dup_cross.code, "HOTKEY_DUPLICATE");
        assert!(dup_cross.message.contains("快速启动器"));
        let invalid = plan.errors.iter().find(|e| e.owner_id == "ws_4").unwrap();
        assert_eq!(invalid.code, "HOTKEY_INVALID");
    }

    #[test]
    fn plan_sync_preserves_other_modules_entries() {
        let existing = HashMap::from([
            ("Alt+Space".into(), reg("launcher", "global", "快速启动器", "Alt+Space")),
            ("Ctrl+Alt+Digit1".into(), reg("workbench", "ws_1", "编码", "Ctrl+Alt+Digit1")),
        ]);
        let defs = vec![def("workbench", "ws_1", "编码新名", "Ctrl+Alt+Digit1")];
        let plan = plan_sync("workbench", &defs, &existing);
        assert!(plan.register.is_empty());
        assert!(plan.unregister.is_empty());
        let kept = plan.keep.get("Ctrl+Alt+Digit1").unwrap();
        assert_eq!(kept.owner_name, "编码新名");
        // 其他模块的条目不在 unregister 中（由 sync_module 保留）
        assert!(!plan.unregister.contains(&"Alt+Space".to_string()));
    }
}

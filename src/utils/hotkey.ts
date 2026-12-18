const MODIFIER_CODES = new Set([
  "ControlLeft",
  "ControlRight",
  "ShiftLeft",
  "ShiftRight",
  "AltLeft",
  "AltRight",
  "MetaLeft",
  "MetaRight",
  "OSLeft",
  "OSRight",
  "CapsLock",
]);

export interface HotkeyEventResult {
  hotkey: string | null;
  error?: string;
}

/**
 * 把 keydown 事件转换为规范快捷键字符串（Ctrl → Shift → Alt → Super + 主键）。
 * 只按了修饰键时 hotkey 为 null 且无 error（继续等待）。
 */
export function hotkeyFromEvent(e: KeyboardEvent): HotkeyEventResult {
  if (e.key === "Escape") return { hotkey: null };
  if (MODIFIER_CODES.has(e.code) || ["Control", "Shift", "Alt", "Meta", "OS"].includes(e.key)) {
    return { hotkey: null };
  }
  if (!e.code) {
    return { hotkey: null, error: "无法识别该按键" };
  }
  const mods: string[] = [];
  if (e.ctrlKey) mods.push("Ctrl");
  if (e.shiftKey) mods.push("Shift");
  if (e.altKey) mods.push("Alt");
  if (e.metaKey) mods.push("Super");
  if (mods.length === 0) {
    return { hotkey: null, error: "需要至少一个修饰键 + 主键" };
  }
  const key = normalizeKeyCode(e.code);
  if (!key) return { hotkey: null, error: "无法识别该按键" };
  return { hotkey: [...mods, key].join("+") };
}

function normalizeKeyCode(code: string): string | null {
  if (!code) return null;
  if (code === "OSLeft" || code === "OSRight") return "SuperLeft";
  return code;
}

/** 用于展示与去重比较：把 KeyK / Digit1 等转换为简短显示 */
export function formatHotkey(hotkey?: string | null): string {
  if (!hotkey) return "";
  return hotkey
    .split("+")
    .map((t) => t.trim())
    .filter(Boolean)
    .map(displayKey)
    .join(" + ");
}

function displayKey(token: string): string {
  if (/^Key[A-Z]$/.test(token)) return token.slice(3);
  if (/^Digit[0-9]$/.test(token)) return token.slice(5);
  if (token === "Escape") return "Esc";
  if (token === "Super") return "Win";
  return token;
}

/** 规范化快捷键用于应用内重复比较（简写 → 标准形式） */
export function canonicalHotkey(hotkey?: string | null): string {
  if (!hotkey) return "";
  const tokens = hotkey
    .split("+")
    .map((t) => t.trim())
    .filter(Boolean);
  const mods: string[] = [];
  let key = "";
  for (const tok of tokens) {
    const low = tok.toLowerCase();
    if (low === "ctrl" || low === "control" || low === "cmdorctrl" || low === "commandorcontrol") {
      if (!mods.includes("Ctrl")) mods.push("Ctrl");
    } else if (low === "shift") {
      if (!mods.includes("Shift")) mods.push("Shift");
    } else if (low === "alt" || low === "option") {
      if (!mods.includes("Alt")) mods.push("Alt");
    } else if (low === "super" || low === "cmd" || low === "command" || low === "meta") {
      if (!mods.includes("Super")) mods.push("Super");
    } else if (tok.length === 1) {
      key = /[a-zA-Z]/.test(tok) ? `Key${tok.toUpperCase()}` : /[0-9]/.test(tok) ? `Digit${tok}` : tok;
    } else if (/^key[a-z]$/i.test(tok)) {
      key = `Key${tok[3]?.toUpperCase() ?? ""}`;
    } else if (/^digit[0-9]$/i.test(tok)) {
      key = `Digit${tok[5] ?? ""}`;
    } else if (low === "esc") {
      key = "Escape";
    } else {
      key = tok;
    }
  }
  const ordered = ["Ctrl", "Shift", "Alt", "Super"].filter((m) => mods.includes(m));
  return key ? [...ordered, key].join("+") : ordered.join("+");
}

import { describe, expect, it } from "vitest";
import { canonicalHotkey, formatHotkey, hotkeyFromEvent } from "../utils/hotkey";

function keydown(init: KeyboardEventInit): KeyboardEvent {
  return new KeyboardEvent("keydown", init);
}

describe("HotkeyRecorder 按键规则", () => {
  it("修饰键 + 主键生成规范字符串", () => {
    const e = keydown({ code: "Digit1", key: "1", ctrlKey: true, altKey: true });
    expect(hotkeyFromEvent(e)).toEqual({ hotkey: "Ctrl+Alt+Digit1" });
  });

  it("修饰键顺序固定为 Ctrl → Shift → Alt → Super", () => {
    const e = keydown({ code: "KeyK", key: "k", ctrlKey: true, shiftKey: true, altKey: true, metaKey: true });
    expect(hotkeyFromEvent(e).hotkey).toBe("Ctrl+Shift+Alt+Super+KeyK");
  });

  it("只按修饰键时继续等待", () => {
    const e = keydown({ code: "ControlLeft", key: "Control", ctrlKey: true });
    expect(hotkeyFromEvent(e)).toEqual({ hotkey: null });
  });

  it("没有修饰键时拒绝并提示", () => {
    const e = keydown({ code: "KeyA", key: "a" });
    const res = hotkeyFromEvent(e);
    expect(res.hotkey).toBeNull();
    expect(res.error).toBeTruthy();
  });

  it("code 为空时提示无法识别", () => {
    const e = keydown({ key: "Process" });
    const res = hotkeyFromEvent(e);
    expect(res.hotkey).toBeNull();
    expect(res.error).toBe("无法识别该按键");
  });

  it("展示格式与规范化", () => {
    expect(formatHotkey("Ctrl+Alt+Digit1")).toBe("Ctrl + Alt + 1");
    expect(formatHotkey("Ctrl+Shift+KeyK")).toBe("Ctrl + Shift + K");
    expect(formatHotkey(undefined)).toBe("");
    expect(canonicalHotkey("ctrl+alt+1")).toBe("Ctrl+Alt+Digit1");
    expect(canonicalHotkey("shift+alt+q")).toBe("Shift+Alt+KeyQ");
    expect(canonicalHotkey("Control+Super+Esc")).toBe("Ctrl+Super+Escape");
    expect(canonicalHotkey("")).toBe("");
  });
});

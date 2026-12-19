import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { HotkeyError } from "../types/app";

/** 外壳事件：热键注册中心全量错误列表（总体方案 7.2） */
export const onAppHotkeyErrors = (cb: (p: { errors: HotkeyError[] }) => void): Promise<UnlistenFn> =>
  listen<{ errors: HotkeyError[] }>("app://hotkey-errors", (e) => cb(e.payload));

/** 外壳事件：托盘「设置」菜单请求打开常规设置页 */
export const onOpenSettings = (cb: () => void): Promise<UnlistenFn> =>
  listen<null>("app://open-settings", () => cb());

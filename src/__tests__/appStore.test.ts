import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";

type Handler = (payload: unknown) => void;
const handlers: Record<string, Handler> = {};

vi.mock("../api/app", () => ({
  getAppState: vi.fn(),
  updateAppSettings: vi.fn(),
  setLastModule: vi.fn().mockResolvedValue(undefined),
  isApiError: (e: unknown) => typeof e === "object" && e !== null && "code" in e && "message" in e,
  toApiError: (e: unknown) => e,
}));
vi.mock("../api/events", () => ({
  onAppHotkeyErrors: vi.fn(async (cb: Handler) => {
    handlers.hotkeyErrors = cb;
    return () => {};
  }),
  onOpenSettings: vi.fn(async () => () => {}),
}));
vi.mock("../utils/feedback", () => ({
  message: { error: vi.fn(), success: vi.fn(), warning: vi.fn(), info: vi.fn() },
}));

import * as api from "../api/app";
import * as appEvents from "../api/events";
import { useAppStore } from "../stores/appStore";
import type { AppSettings } from "../types/app";

const makeSettings = (theme: AppSettings["theme"] = "auto"): AppSettings => ({
  startMinimized: false,
  startInTray: false,
  closeToTray: true,
  autoStart: false,
  theme,
  logRetentionDays: 14,
  autoCheckUpdate: true,
});

describe("appStore", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
    localStorage.clear();
    for (const k of Object.keys(handlers)) delete handlers[k];
  });

  it("loadAppState 加载应用配置、lastModule 与重置提示", async () => {
    vi.mocked(api.getAppState).mockResolvedValue({
      config: { version: 1, lastModule: "workbench", settings: makeSettings("dark") },
      resetNotice: { reason: "parseFailed", backupPath: "C:/x/config.corrupt.1.json" },
      hotkeyErrors: [],
    });
    const app = useAppStore();
    await app.loadAppState();
    expect(app.loaded).toBe(true);
    expect(app.settings?.theme).toBe("dark");
    expect(app.lastModule).toBe("workbench");
    expect(app.resetNotice?.reason).toBe("parseFailed");
    expect(app.resolveInitialModuleId()).toBe("workbench");
  });

  it("setCurrentModule 记住上次模块并调用 set_last_module", () => {
    const app = useAppStore();
    app.setCurrentModule("workbench");
    expect(app.currentModuleId).toBe("workbench");
    expect(app.lastModule).toBe("workbench");
    expect(app.currentModule?.name).toBe("工作台");
  });

  it("updateSettings 失败时回滚应用设置", async () => {
    vi.mocked(api.getAppState).mockResolvedValue({
      config: { version: 1, lastModule: null, settings: makeSettings() },
      resetNotice: null,
      hotkeyErrors: [],
    });
    const app = useAppStore();
    await app.loadAppState();
    const prev = { ...app.settings! };
    vi.mocked(api.updateAppSettings).mockRejectedValue({ code: "CONFIG_WRITE_FAILED", message: "保存失败" });
    await app.updateSettings({ ...prev, theme: "dark" });
    expect(app.settings?.theme).toBe("auto");
  });

  it("bindEvents 只绑定一次，并接收 app://hotkey-errors 更新与按模块/对象过滤", async () => {
    const app = useAppStore();
    app.bindEvents();
    app.bindEvents();
    await Promise.resolve();
    expect(appEvents.onAppHotkeyErrors).toHaveBeenCalledTimes(1);

    handlers.hotkeyErrors?.({
      errors: [
        {
          module: "workbench",
          ownerId: "ws_1",
          ownerName: "编码",
          hotkey: "Ctrl+Alt+Digit1",
          code: "HOTKEY_DUPLICATE",
          message: "与「文档」重复",
        },
        {
          module: "launcher",
          ownerId: "global",
          ownerName: "快速启动器",
          hotkey: "Alt+Space",
          code: "HOTKEY_CONFLICT",
          message: "已被其他程序占用",
        },
      ],
    });
    expect(app.hotkeyErrors).toHaveLength(2);
    expect(app.hotkeyErrorsForWorkspace("ws_1")).toHaveLength(1);
    expect(app.hotkeyErrorsForWorkspace("ws_2")).toHaveLength(0);
    expect(app.hotkeyErrorsForModule("workbench")).toHaveLength(1);
    expect(app.hotkeyErrorsForModule("launcher")).toHaveLength(1);
  });

  it("忽略未注册的模块，resolveInitialModuleId 回退到第一个模块", () => {
    const app = useAppStore();
    app.setCurrentModule("unknown");
    expect(app.currentModuleId).toBe("");
    app.lastModule = "ghost";
    expect(app.resolveInitialModuleId()).toBe("workbench");
  });
});

import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";

vi.mock("../api/launcher", () => ({
  getLauncherConfig: vi.fn(),
  updateLauncherSettings: vi.fn(),
  launcherIndexStatus: vi.fn(),
  launcherRebuildIndex: vi.fn(),
  toApiError: (e: unknown) => e,
}));
vi.mock("../../../utils/feedback", () => ({
  message: { error: vi.fn(), success: vi.fn(), warning: vi.fn(), info: vi.fn() },
}));

import * as api from "../api/launcher";
import { useLauncherStore } from "../stores/launcherStore";
import type { LauncherConfig } from "../types/launcher";

const makeConfig = (): LauncherConfig => ({
  version: 1,
  settings: {
    hotkey: "Alt+Space",
    hideOnBlur: true,
    maxResults: 10,
    fileSearchEnabled: true,
    fileSearchRoots: ["%USERPROFILE%\\Desktop"],
    defaultEngineId: "bing",
    engines: [{ id: "bing", name: "必应", keyword: "bing", urlTemplate: "https://www.bing.com/search?q={query}" }],
    showRecentsOnEmpty: true,
  },
  usage: {},
});

describe("launcherStore", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
  });

  it("loadConfig 加载配置并清空重置提示", async () => {
    vi.mocked(api.getLauncherConfig).mockResolvedValue({
      config: makeConfig(),
      resetNotice: null,
    });
    const store = useLauncherStore();
    await store.loadConfig();
    expect(store.loaded).toBe(true);
    expect(store.settings?.hotkey).toBe("Alt+Space");
    expect(store.indexStatus.appsReady).toBe(false);
  });

  it("updateSettings 成功更新，失败时回滚", async () => {
    vi.mocked(api.getLauncherConfig).mockResolvedValue({ config: makeConfig(), resetNotice: null });
    const store = useLauncherStore();
    await store.loadConfig();
    const next = { ...store.settings!, hideOnBlur: false };
    vi.mocked(api.updateLauncherSettings).mockRejectedValue({ code: "CONFIG_WRITE_FAILED", message: "保存失败" });
    await store.updateSettings(next);
    expect(store.settings?.hideOnBlur).toBe(true);

    const ok = { ...store.settings!, hideOnBlur: false, maxResults: 12 };
    vi.mocked(api.updateLauncherSettings).mockResolvedValue(ok);
    await store.updateSettings(ok);
    expect(store.settings?.hideOnBlur).toBe(false);
    expect(store.settings?.maxResults).toBe(12);
  });

  it("refreshStatus 更新索引状态", async () => {
    vi.mocked(api.launcherIndexStatus).mockResolvedValue({
      appsReady: true,
      filesBuilding: false,
      filesIndexed: 42,
    });
    const store = useLauncherStore();
    await store.refreshStatus();
    expect(store.indexStatus.filesIndexed).toBe(42);
  });
});

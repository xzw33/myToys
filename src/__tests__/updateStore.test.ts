import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";

const { mockCheck, mockRelaunch, mockGetVersion, mockMessage } = vi.hoisted(() => ({
  mockCheck: vi.fn(),
  mockRelaunch: vi.fn(),
  mockGetVersion: vi.fn(),
  mockMessage: { success: vi.fn(), error: vi.fn(), warning: vi.fn(), info: vi.fn() },
}));

vi.mock("@tauri-apps/api/app", () => ({ getVersion: mockGetVersion }));
vi.mock("@tauri-apps/plugin-updater", () => ({ check: mockCheck }));
vi.mock("@tauri-apps/plugin-process", () => ({ relaunch: mockRelaunch }));
vi.mock("../utils/feedback", () => ({ message: mockMessage }));

import { useUpdateStore } from "../stores/updateStore";

function makeUpdate(overrides: Record<string, unknown> = {}) {
  return {
    version: "1.0.1",
    currentVersion: "1.0.0",
    date: "2026-12-20T10:00:00Z",
    body: "修复若干问题",
    close: vi.fn().mockResolvedValue(undefined),
    downloadAndInstall: vi.fn(),
    ...overrides,
  };
}

describe("updateStore", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
    mockGetVersion.mockResolvedValue("1.0.0");
    mockRelaunch.mockResolvedValue(undefined);
  });

  it("检测到新版本时缓存更新信息并弹出提示", async () => {
    mockCheck.mockResolvedValue(makeUpdate());
    const store = useUpdateStore();
    await store.checkForUpdate({ showModal: true });
    expect(store.currentVersion).toBe("1.0.0");
    expect(store.phase).toBe("available");
    expect(store.info?.version).toBe("1.0.1");
    expect(store.modalVisible).toBe(true);
  });

  it("无更新时提示已是最新，静默检查不弹提示", async () => {
    mockCheck.mockResolvedValue(null);
    const store = useUpdateStore();
    await store.checkForUpdate({ silent: true, showModal: true });
    expect(store.phase).toBe("upToDate");
    expect(mockMessage.success).not.toHaveBeenCalled();
    expect(store.modalVisible).toBe(false);

    await store.checkForUpdate({});
    expect(mockMessage.success).toHaveBeenCalledWith("当前已是最新版本");
  });

  it("检查失败时记录错误，手动检查弹出提示", async () => {
    mockCheck.mockRejectedValue("network error");
    const store = useUpdateStore();
    await store.checkForUpdate({});
    expect(store.phase).toBe("error");
    expect(store.error).toBe("network error");
    expect(mockMessage.error).toHaveBeenCalledWith("检查更新失败：network error");
  });

  it("下载安装时更新进度并在完成后重启", async () => {
    const update = makeUpdate({
      downloadAndInstall: vi.fn(async (onEvent: (e: unknown) => void) => {
        onEvent({ event: "Started", data: { contentLength: 100 } });
        onEvent({ event: "Progress", data: { chunkLength: 40 } });
        expect(store.progress).toBe(40);
        onEvent({ event: "Progress", data: { chunkLength: 60 } });
        onEvent({ event: "Finished" });
      }),
    });
    mockCheck.mockResolvedValue(update);
    const store = useUpdateStore();
    await store.checkForUpdate({ showModal: true });
    await store.downloadAndInstall();
    expect(update.downloadAndInstall).toHaveBeenCalledTimes(1);
    expect(store.progress).toBe(100);
    expect(store.phase).toBe("installing");
    expect(mockRelaunch).toHaveBeenCalledTimes(1);
  });

  it("未检测过更新时直接下载会先自动检查", async () => {
    const update = makeUpdate({
      downloadAndInstall: vi.fn().mockResolvedValue(undefined),
    });
    mockCheck.mockResolvedValue(update);
    const store = useUpdateStore();
    await store.downloadAndInstall();
    expect(mockCheck).toHaveBeenCalledTimes(1);
    expect(update.downloadAndInstall).toHaveBeenCalledTimes(1);
    expect(mockRelaunch).toHaveBeenCalledTimes(1);
  });
});

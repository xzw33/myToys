import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";

vi.mock("../api/paste", () => ({
  getPasteConfig: vi.fn(),
  updatePasteSettings: vi.fn(),
  pasteHistoryList: vi.fn(),
  pasteHistorySetSaved: vi.fn(),
  pasteHistoryDelete: vi.fn(),
  pasteHistoryClearUnsaved: vi.fn(),
  toApiError: (e: unknown) => e,
}));
vi.mock("../../../utils/feedback", () => ({
  message: { error: vi.fn(), success: vi.fn(), warning: vi.fn(), info: vi.fn() },
}));

import * as api from "../api/paste";
import { usePasteStore } from "../stores/pasteStore";
import type { HistoryItem, PasteConfig } from "../types/paste";

const makeConfig = (): PasteConfig => ({
  version: 1,
  settings: {
    autoPaste: true,
    jsonMode: "pretty2",
    trimTrailingSpaces: true,
    stripZeroWidth: true,
  },
});

const makeItem = (id: string, patch: Partial<HistoryItem> = {}): HistoryItem => ({
  id,
  sourceKind: "text",
  preview: `预览 ${id}`,
  previewTruncated: false,
  textLength: 10,
  htmlLength: 0,
  createdAt: 1000,
  saved: false,
  savedAt: null,
  ...patch,
});

describe("pasteStore", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
  });

  it("loadConfig 加载配置与重置提示", async () => {
    vi.mocked(api.getPasteConfig).mockResolvedValue({
      config: makeConfig(),
      resetNotice: { reason: "parseFailed", backupPath: "C:/x/modules/paste.corrupt.1.json" },
    });
    const store = usePasteStore();
    await store.loadConfig();
    expect(store.loaded).toBe(true);
    expect(store.settings?.autoPaste).toBe(true);
    expect(store.resetNotice?.reason).toBe("parseFailed");
  });

  it("updateSettings 失败时回滚，成功时更新", async () => {
    vi.mocked(api.getPasteConfig).mockResolvedValue({ config: makeConfig(), resetNotice: null });
    const store = usePasteStore();
    await store.loadConfig();

    const next = { ...store.settings!, autoPaste: false };
    vi.mocked(api.updatePasteSettings).mockRejectedValue({ code: "CONFIG_WRITE_FAILED", message: "保存失败" });
    expect(await store.updateSettings(next)).toBe(false);
    expect(store.settings?.autoPaste).toBe(true);

    const ok = { ...store.settings!, autoPaste: false, jsonMode: "minify" as const };
    vi.mocked(api.updatePasteSettings).mockResolvedValue(ok);
    expect(await store.updateSettings(ok)).toBe(true);
    expect(store.settings?.autoPaste).toBe(false);
    expect(store.settings?.jsonMode).toBe("minify");
  });

  it("loadHistory / setSaved / deleteItem / clearUnsaved 更新历史列表", async () => {
    vi.mocked(api.pasteHistoryList).mockResolvedValue([
      makeItem("a", { saved: true, savedAt: 2000 }),
      makeItem("b"),
      makeItem("c"),
    ]);
    const store = usePasteStore();
    await store.loadHistory();
    expect(store.history.map((i) => i.id)).toEqual(["a", "b", "c"]);

    const updated = makeItem("b", { saved: true, savedAt: 3000 });
    vi.mocked(api.pasteHistorySetSaved).mockResolvedValue(updated);
    await store.setSaved("b", true);
    expect(api.pasteHistorySetSaved).toHaveBeenCalledWith("b", true);
    expect(store.history.find((i) => i.id === "b")?.saved).toBe(true);

    vi.mocked(api.pasteHistoryDelete).mockResolvedValue(undefined);
    await store.deleteItem("c");
    expect(store.history.map((i) => i.id)).toEqual(["a", "b"]);

    vi.mocked(api.pasteHistoryClearUnsaved).mockResolvedValue(1);
    const removed = await store.clearUnsaved();
    expect(removed).toBe(1);
    expect(store.history.map((i) => i.id)).toEqual(["a", "b"]);
  });
});

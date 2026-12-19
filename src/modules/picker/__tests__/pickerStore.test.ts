import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";

vi.mock("../api/picker", () => ({
  getPickerConfig: vi.fn(),
  updatePickerSettings: vi.fn(),
  toApiError: (e: unknown) => e,
}));
vi.mock("../../../utils/feedback", () => ({
  message: { error: vi.fn(), success: vi.fn(), warning: vi.fn(), info: vi.fn() },
}));

import * as api from "../api/picker";
import { usePickerStore } from "../stores/pickerStore";
import type { PickerConfig } from "../types/picker";

const makeConfig = (): PickerConfig => ({
  version: 1,
  settings: { copyFormat: "hex", hexUpperCase: true, magnifierCells: 11 },
});

describe("pickerStore", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
  });

  it("loadConfig 加载配置并保留重置提示", async () => {
    vi.mocked(api.getPickerConfig).mockResolvedValue({
      config: makeConfig(),
      resetNotice: { reason: "parseFailed", backupPath: "C:/x/modules/picker.corrupt.1.json" },
    });
    const store = usePickerStore();
    await store.loadConfig();
    expect(store.loaded).toBe(true);
    expect(store.settings?.copyFormat).toBe("hex");
    expect(store.resetNotice?.reason).toBe("parseFailed");
  });

  it("updateSettings 失败时回滚，成功时更新", async () => {
    vi.mocked(api.getPickerConfig).mockResolvedValue({ config: makeConfig(), resetNotice: null });
    const store = usePickerStore();
    await store.loadConfig();

    const next = { ...store.settings!, copyFormat: "rgb" as const };
    vi.mocked(api.updatePickerSettings).mockRejectedValue({ code: "CONFIG_WRITE_FAILED", message: "保存失败" });
    await store.updateSettings(next);
    expect(store.settings?.copyFormat).toBe("hex");

    const ok = { ...store.settings!, copyFormat: "rgb" as const, magnifierCells: 15 };
    vi.mocked(api.updatePickerSettings).mockResolvedValue(ok);
    await store.updateSettings(ok);
    expect(store.settings?.copyFormat).toBe("rgb");
    expect(store.settings?.magnifierCells).toBe(15);
  });
});

import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";

vi.mock("../api/workbench", () => ({
  getConfig: vi.fn(),
  updateWorkbenchSettings: vi.fn(),
  saveWorkspace: vi.fn(),
  deleteWorkspace: vi.fn(),
  duplicateWorkspace: vi.fn(),
  addAction: vi.fn(),
  updateAction: vi.fn(),
  deleteAction: vi.fn(),
  reorderActions: vi.fn(),
  setActionEnabled: vi.fn(),
  listWorkspaces: vi.fn(),
  validateWorkspace: vi.fn(),
  exportConfig: vi.fn(),
  previewImport: vi.fn(),
  importConfig: vi.fn(),
  toApiError: (e: unknown) => e,
}));

vi.mock("../../../utils/feedback", () => ({
  message: { error: vi.fn(), success: vi.fn(), warning: vi.fn(), info: vi.fn() },
}));

import * as api from "../api/workbench";
import { message } from "../../../utils/feedback";
import { cloneActions, useWorkspaceStore } from "../stores/workspaceStore";
import type { Workspace, WorkspaceAction, WorkbenchConfig, WorkbenchSettings } from "../types/workspace";

function makeAction(id: string, extra: Partial<WorkspaceAction> = {}): WorkspaceAction {
  return {
    id,
    name: `动作 ${id}`,
    type: "url",
    enabled: true,
    target: "https://example.com",
    delayBeforeMs: 0,
    singleInstance: "focus",
    ...extra,
  };
}

function makeWs(id: string, name: string, actions: WorkspaceAction[] = [], extra: Partial<Workspace> = {}): Workspace {
  return { id, name, actions, createdAt: 1, updatedAt: 1, ...extra };
}

function makeConfig(workspaces: Workspace[], lastWorkspaceId?: string | null): WorkbenchConfig {
  return {
    version: 1,
    workspaces,
    settings: {
      continueOnError: true,
      showWindowOnHotkey: false,
      lastWorkspaceId: lastWorkspaceId ?? null,
    },
  };
}

const getConfig = vi.mocked(api.getConfig);
const validateWorkspace = vi.mocked(api.validateWorkspace);
const updateWorkbenchSettings = vi.mocked(api.updateWorkbenchSettings);
const reorderActions = vi.mocked(api.reorderActions);
const listWorkspaces = vi.mocked(api.listWorkspaces);
const setActionEnabled = vi.mocked(api.setActionEnabled);
const saveWorkspace = vi.mocked(api.saveWorkspace);
const importConfig = vi.mocked(api.importConfig);

describe("workspaceStore", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
    validateWorkspace.mockResolvedValue([]);
  });

  it("loadConfig 恢复上次选中的工作区并校验全部工作区", async () => {
    const ws1 = makeWs("ws_1", "一", [makeAction("a_1")]);
    const ws2 = makeWs("ws_2", "二", [makeAction("a_2")]);
    getConfig.mockResolvedValue({ config: makeConfig([ws1, ws2], "ws_2"), resetNotice: null });
    const store = useWorkspaceStore();
    await store.loadConfig();
    expect(store.currentWorkspaceId).toBe("ws_2");
    expect(validateWorkspace).toHaveBeenCalledWith("ws_1");
    expect(validateWorkspace).toHaveBeenCalledWith("ws_2");
  });

  it("lastWorkspaceId 失效时回退到第一个工作区", async () => {
    getConfig.mockResolvedValue({
      config: makeConfig([makeWs("ws_1", "一")], "ws_gone"),
      resetNotice: null,
    });
    const store = useWorkspaceStore();
    await store.loadConfig();
    expect(store.currentWorkspaceId).toBe("ws_1");
  });

  it("toggleAction 乐观更新，失败时回滚并提示", async () => {
    const action = makeAction("a_1", { enabled: true });
    getConfig.mockResolvedValue({ config: makeConfig([makeWs("ws_1", "一", [action])]), resetNotice: null });
    setActionEnabled.mockRejectedValue({ code: "CONFIG_WRITE_FAILED", message: "保存失败，请检查配置目录是否可写" });
    const store = useWorkspaceStore();
    await store.loadConfig();
    await store.toggleAction("ws_1", "a_1", false);
    expect(store.workspaces[0]?.actions[0]?.enabled).toBe(true);
    expect(message.error).toHaveBeenCalledWith("保存失败，请检查配置目录是否可写");
  });

  it("reorder 失败时回滚到拖拽前顺序", async () => {
    const a1 = makeAction("a_1");
    const a2 = makeAction("a_2");
    const a3 = makeAction("a_3");
    getConfig.mockResolvedValue({ config: makeConfig([makeWs("ws_1", "一", [a1, a2, a3])]), resetNotice: null });
    reorderActions.mockRejectedValue({ code: "CONFIG_WRITE_FAILED", message: "写盘失败" });
    const store = useWorkspaceStore();
    await store.loadConfig();
    const rollback = cloneActions(store.workspaces[0]!.actions);
    // 模拟拖拽后的内存顺序
    store.workspaces[0]!.actions = [a3, a1, a2];
    await store.reorder("ws_1", ["a_3", "a_1", "a_2"], rollback);
    expect(store.workspaces[0]?.actions.map((a) => a.id)).toEqual(["a_1", "a_2", "a_3"]);
    expect(message.error).toHaveBeenCalledWith("写盘失败");
  });

  it("reorder 收到 INVALID_ARGUMENT 时静默刷新列表", async () => {
    const ws1 = makeWs("ws_1", "一", [makeAction("a_1"), makeAction("a_2")]);
    getConfig.mockResolvedValue({ config: makeConfig([ws1]), resetNotice: null });
    reorderActions.mockRejectedValue({ code: "INVALID_ARGUMENT", message: "不匹配" });
    listWorkspaces.mockResolvedValue([makeWs("ws_1", "服务端顺序", [makeAction("a_2"), makeAction("a_1")])]);
    const store = useWorkspaceStore();
    await store.loadConfig();
    await store.reorder("ws_1", ["a_2", "a_1"], cloneActions(ws1.actions));
    expect(message.error).not.toHaveBeenCalled();
    expect(listWorkspaces).toHaveBeenCalled();
    expect(store.workspaces[0]?.actions.map((a) => a.id)).toEqual(["a_2", "a_1"]);
  });

  it("updateSettings 失败时回滚工作台设置", async () => {
    getConfig.mockResolvedValue({ config: makeConfig([makeWs("ws_1", "一")]), resetNotice: null });
    const store = useWorkspaceStore();
    await store.loadConfig();
    const prev = { ...store.settings! } as WorkbenchSettings;
    updateWorkbenchSettings.mockRejectedValue({ code: "CONFIG_WRITE_FAILED", message: "保存失败" });
    await store.updateSettings({ ...prev, showWindowOnHotkey: true });
    expect(store.settings?.showWindowOnHotkey).toBe(false);
    expect(message.error).toHaveBeenCalled();
  });

  it("应用内重复快捷键检测使用规范化后的字符串", async () => {
    const ws1 = makeWs("ws_1", "编码", [], { hotkey: "Ctrl+Alt+Digit1" });
    const ws2 = makeWs("ws_2", "文档", [], { hotkey: "shift+KeyQ" });
    getConfig.mockResolvedValue({ config: makeConfig([ws1, ws2]), resetNotice: null });
    const store = useWorkspaceStore();
    await store.loadConfig();
    expect(store.hotkeyDuplicateOf("ws_1", "shift+q")).toBe("文档");
    expect(store.hotkeyDuplicateOf("ws_2", "ctrl+alt+1")).toBe("编码");
    expect(store.hotkeyDuplicateOf("ws_1", "ctrl+alt+1")).toBeNull();
    expect(store.hotkeyDuplicateOf("ws_1", "Ctrl+Alt+2")).toBeNull();
  });

  it("createWorkspace 追加并选中新工作区", async () => {
    getConfig.mockResolvedValue({ config: makeConfig([]), resetNotice: null });
    saveWorkspace.mockImplementation(async (ws: Workspace) => ws);
    const store = useWorkspaceStore();
    await store.loadConfig();
    const created = await store.createWorkspace("编码工作区", "💻");
    expect(created.name).toBe("编码工作区");
    expect(created.id).toMatch(/^ws_[0-9A-Za-z]{10}$/);
    expect(store.workspaces).toHaveLength(1);
    expect(store.currentWorkspaceId).toBe(created.id);
  });

  it("importConfig 调用外壳导入命令并重新加载工作台配置", async () => {
    const importedWs = makeWs("ws_imp", "导入的");
    getConfig
      .mockResolvedValueOnce({ config: makeConfig([]), resetNotice: null })
      .mockResolvedValueOnce({ config: makeConfig([importedWs]), resetNotice: null });
    importConfig.mockResolvedValue({
      mode: "merge",
      scope: "all",
      backups: ["b"],
      modules: [{ moduleId: "workbench", added: 1, updated: 0, clearedHotkeys: [] }],
      ignoredModules: [],
    });
    const store = useWorkspaceStore();
    await store.loadConfig();
    const report = await store.importConfig("C:/x.json", "merge", "all");
    expect(report.modules[0]?.added).toBe(1);
    expect(importConfig).toHaveBeenCalledWith("C:/x.json", "merge", "all");
    expect(store.currentWorkspaceId).toBe("ws_imp");
    expect(validateWorkspace).toHaveBeenCalledWith("ws_imp");
  });
});

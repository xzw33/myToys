import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";

type Handler = (payload: unknown) => void;
const handlers: Record<string, Handler> = {};

vi.mock("../api/commands", () => ({
  runWorkspace: vi.fn(),
  cancelRun: vi.fn(),
  getActiveRuns: vi.fn(),
  toApiError: (e: unknown) => e,
}));

vi.mock("../api/events", () => ({
  onRunStarted: vi.fn(async (cb: Handler) => {
    handlers.started = cb;
    return () => {};
  }),
  onRunAction: vi.fn(async (cb: Handler) => {
    handlers.action = cb;
    return () => {};
  }),
  onRunFinished: vi.fn(async (cb: Handler) => {
    handlers.finished = cb;
    return () => {};
  }),
  onRunRejected: vi.fn(async (cb: Handler) => {
    handlers.rejected = cb;
    return () => {};
  }),
  onConfigChanged: vi.fn(async (cb: Handler) => {
    handlers.config = cb;
    return () => {};
  }),
  onHotkeyTriggered: vi.fn(async (cb: Handler) => {
    handlers.hotkey = cb;
    return () => {};
  }),
  onHotkeyErrors: vi.fn(async (cb: Handler) => {
    handlers.hotkeyErrors = cb;
    return () => {};
  }),
}));

vi.mock("../utils/feedback", () => ({
  message: { error: vi.fn(), success: vi.fn(), warning: vi.fn(), info: vi.fn() },
}));

import * as api from "../api/commands";
import { useRuntimeStore } from "../stores/runtimeStore";
import { useWorkspaceStore } from "../stores/workspaceStore";

describe("runtimeStore", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
    for (const k of Object.keys(handlers)) delete handlers[k];
  });

  it("同一 actionId 再次收到事件时覆盖状态，日志保留历史条目", async () => {
    const rt = useRuntimeStore();
    rt.bindEvents();
    await Promise.resolve();
    handlers.action?.({ runId: "r_1", actionId: "a_1", index: 0, status: "success", elapsedMs: 10 });
    handlers.action?.({ runId: "r_1", actionId: "a_1", index: 0, status: "failed", message: "异常退出", elapsedMs: 20 });
    expect(rt.statuses["a_1"]?.status).toBe("failed");
    expect(rt.statuses["a_1"]?.message).toBe("异常退出");
    expect(rt.logs.filter((l) => l.actionId === "a_1")).toHaveLength(2);
  });

  it("run finished 更新 running 与 summary，失败时自动展开日志面板", async () => {
    const rt = useRuntimeStore();
    rt.bindEvents();
    await Promise.resolve();
    handlers.started?.({ runId: "r_1", workspaceId: "ws_1", total: 2, startedAt: 1 });
    expect(rt.running).toBe(true);
    expect(rt.currentRunId).toBe("r_1");
    handlers.finished?.({
      runId: "r_1",
      workspaceId: "ws_1",
      startedAt: 1,
      finishedAt: 2,
      total: 2,
      succeeded: 1,
      failed: 1,
      skipped: 0,
      cancelled: 0,
      isCancelled: false,
    });
    expect(rt.running).toBe(false);
    expect(rt.currentRunId).toBeNull();
    expect(rt.summary?.failed).toBe(1);
    expect(rt.logPanelOpen).toBe(true);
  });

  it("hotkey://triggered 只切换工作区，不重复发起运行", async () => {
    const ws = useWorkspaceStore();
    ws.config = {
      version: 1,
      workspaces: [
        { id: "ws_1", name: "一", actions: [], createdAt: 1, updatedAt: 1 },
        { id: "ws_2", name: "二", actions: [], createdAt: 1, updatedAt: 1 },
      ],
      settings: {
        startMinimized: false,
        startInTray: false,
        closeToTray: true,
        autoStart: false,
        continueOnError: true,
        showWindowOnHotkey: false,
        theme: "auto",
        logRetentionDays: 14,
        lastWorkspaceId: "ws_1",
      },
    };
    ws.currentWorkspaceId = "ws_1";
    const rt = useRuntimeStore();
    rt.bindEvents();
    await Promise.resolve();
    handlers.hotkey?.({ workspaceId: "ws_2" });
    expect(ws.currentWorkspaceId).toBe("ws_2");
    expect(api.runWorkspace).not.toHaveBeenCalled();
  });

  it("日志最多保留 500 条", () => {
    const rt = useRuntimeStore();
    for (let i = 0; i < 520; i++) {
      rt.pushLog({ ts: i, actionName: "a", status: "success" });
    }
    expect(rt.logs).toHaveLength(500);
    expect(rt.logs[0]?.ts).toBe(20);
  });

  it("restoreActiveRuns 从后端恢复进行中的状态", async () => {
    vi.mocked(api.getActiveRuns).mockResolvedValue([
      {
        runId: "r_9",
        workspaceId: "ws_1",
        startedAt: 1,
        total: 2,
        statuses: [{ actionId: "a_1", status: "success", message: null }],
      },
    ]);
    const rt = useRuntimeStore();
    await rt.restoreActiveRuns();
    expect(rt.running).toBe(true);
    expect(rt.currentRunId).toBe("r_9");
    expect(rt.statuses["a_1"]?.status).toBe("success");
  });
});

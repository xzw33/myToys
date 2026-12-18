import { defineStore } from "pinia";
import * as api from "../api/commands";
import * as events from "../api/events";
import type { ActionRunStatus, RunActionPayload, RunSummary } from "../types/runtime";
import { message } from "../utils/feedback";
import { useWorkspaceStore } from "./workspaceStore";

export type LogStatus = "pending" | "waiting" | "running" | "success" | "focused" | "skipped" | "failed" | "cancelled" | "run";

export interface ActionStatusUi {
  status: ActionRunStatus;
  reason?: string;
  message?: string | null;
}

export interface LogEntry {
  seq: number;
  ts: number;
  actionId?: string;
  actionName: string;
  status: LogStatus;
  message?: string | null;
  elapsedMs?: number;
}

interface RuntimeState {
  running: boolean;
  currentRunId: string | null;
  currentWorkspaceId: string | null;
  statuses: Record<string, ActionStatusUi | undefined>;
  logs: LogEntry[];
  summary: RunSummary | null;
  eventsBound: boolean;
  logPanelOpen: boolean;
  logSeq: number;
}

const MAX_LOGS = 500;

export const useRuntimeStore = defineStore("runtime", {
  state: (): RuntimeState => ({
    running: false,
    currentRunId: null,
    currentWorkspaceId: null,
    statuses: {},
    logs: [],
    summary: null,
    eventsBound: false,
    logPanelOpen: false,
    logSeq: 0,
  }),
  actions: {
    pushLog(entry: Omit<LogEntry, "seq">): void {
      this.logSeq += 1;
      this.logs.push({ ...entry, seq: this.logSeq });
      if (this.logs.length > MAX_LOGS) {
        this.logs.splice(0, this.logs.length - MAX_LOGS);
      }
    },

    actionNameOf(workspaceId: string | null, actionId: string): string {
      const ws = useWorkspaceStore();
      const wsId = workspaceId ?? ws.currentWorkspaceId;
      const found = ws.config?.workspaces.find((w) => w.id === wsId)?.actions.find((a) => a.id === actionId);
      return found?.name ?? actionId;
    },

    handleActionPayload(p: RunActionPayload): void {
      this.statuses[p.actionId] = { status: p.status, reason: p.reason, message: p.message };
      this.pushLog({
        ts: Date.now(),
        actionId: p.actionId,
        actionName: this.actionNameOf(p.runId ? this.currentWorkspaceId : null, p.actionId),
        status: p.status,
        message: p.message,
        elapsedMs: p.elapsedMs,
      });
    },

    async runWorkspace(id: string): Promise<void> {
      try {
        const accepted = await api.runWorkspace(id);
        // run://started 事件会同步状态；这里兜底防止事件丢失时按钮状态不对
        if (!this.running) {
          this.currentRunId = accepted.runId;
          this.currentWorkspaceId = accepted.workspaceId;
          this.running = true;
        }
      } catch (e) {
        const err = api.toApiError(e);
        if (err.code === "RUN_IN_PROGRESS") {
          message.warning("已有工作区正在执行中");
        } else {
          message.error(err.message);
        }
      }
    },

    async cancelRun(): Promise<void> {
      if (!this.currentRunId) return;
      try {
        await api.cancelRun(this.currentRunId);
      } catch (e) {
        const err = api.toApiError(e);
        if (err.code !== "RUN_NOT_FOUND") {
          message.error(err.message);
        }
      }
    },

    bindEvents(): void {
      if (this.eventsBound) return;
      this.eventsBound = true;
      const ws = useWorkspaceStore();

      void events.onRunStarted((accepted) => {
        ws.selectWorkspace(accepted.workspaceId);
        this.statuses = {};
        this.running = true;
        this.currentRunId = accepted.runId;
        this.currentWorkspaceId = accepted.workspaceId;
      });

      void events.onRunAction((p) => {
        this.handleActionPayload(p);
      });

      void events.onRunFinished((summary) => {
        this.summary = summary;
        this.running = false;
        this.currentRunId = null;
        if (summary.failed > 0) this.logPanelOpen = true;
        const text = `完成：成功 ${summary.succeeded} / 跳过 ${summary.skipped} / 失败 ${summary.failed} / 取消 ${summary.cancelled}`;
        if (summary.failed > 0) message.warning(text);
        else if (summary.cancelled > 0) message.info(text);
        else message.success(text);
        this.pushLog({
          ts: Date.now(),
          actionName: "运行结束",
          status: "run",
          message: text,
        });
      });

      void events.onHotkeyTriggered((p) => {
        // 运行已由 Rust 侧发起，这里只切换界面，不再调用 runWorkspace
        ws.selectWorkspace(p.workspaceId);
      });

      void events.onHotkeyErrors((p) => {
        ws.setHotkeyErrors(p.errors);
      });

      void events.onConfigChanged((config) => {
        ws.applyConfigFromEvent(config);
      });

      void events.onRunRejected((err) => {
        message.warning(err.message);
      });
    },

    async restoreActiveRuns(): Promise<void> {
      try {
        const runs = await api.getActiveRuns();
        const first = runs[0];
        if (!first) return;
        this.currentRunId = first.runId;
        this.currentWorkspaceId = first.workspaceId;
        this.running = true;
        const next: Record<string, ActionStatusUi | undefined> = {};
        for (const s of first.statuses) {
          next[s.actionId] = { status: s.status as ActionRunStatus, message: s.message };
        }
        this.statuses = next;
      } catch {
        // 忽略恢复失败
      }
    },
  },
});

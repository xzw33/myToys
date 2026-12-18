import { defineStore } from "pinia";
import * as api from "../api/commands";
import type {
  ActionValidation,
  AppConfig,
  AppSettings,
  ConfigResetNotice,
  HotkeyError,
  ImportPreview,
  ImportReport,
  Workspace,
  WorkspaceAction,
} from "../types/workspace";
import { debounce } from "../utils/debounce";
import { message } from "../utils/feedback";
import { canonicalHotkey } from "../utils/hotkey";
import { newWorkspaceId } from "../utils/id";

interface WorkspaceState {
  config: AppConfig | null;
  currentWorkspaceId: string | null;
  resetNotice: ConfigResetNotice | null;
  hotkeyErrors: HotkeyError[];
  validations: Record<string, ActionValidation | undefined>;
  saving: boolean;
  dirty: boolean;
}

export function cloneActions(actions: WorkspaceAction[]): WorkspaceAction[] {
  return JSON.parse(JSON.stringify(actions)) as WorkspaceAction[];
}

const persistLastSelected = debounce((settings: AppSettings) => {
  api.updateSettings(settings).catch(() => {});
}, 1000);

export const useWorkspaceStore = defineStore("workspace", {
  state: (): WorkspaceState => ({
    config: null,
    currentWorkspaceId: null,
    resetNotice: null,
    hotkeyErrors: [],
    validations: {},
    saving: false,
    dirty: false,
  }),
  getters: {
    workspaces(state): Workspace[] {
      return state.config?.workspaces ?? [];
    },
    currentWorkspace(state): Workspace | null {
      return state.config?.workspaces.find((w) => w.id === state.currentWorkspaceId) ?? null;
    },
    currentActions(): WorkspaceAction[] {
      return this.currentWorkspace?.actions ?? [];
    },
    settings(state): AppSettings | null {
      return state.config?.settings ?? null;
    },
  },
  actions: {
    async loadConfig(): Promise<void> {
      const res = await api.getConfig();
      this.config = res.config;
      this.resetNotice = res.resetNotice;
      this.hotkeyErrors = res.hotkeyErrors;
      const list = this.config.workspaces;
      const last = this.config.settings.lastWorkspaceId ?? null;
      this.currentWorkspaceId = list.find((w) => w.id === last)?.id ?? list[0]?.id ?? null;
      await this.validateAll();
    },

    selectWorkspace(id: string): void {
      if (!this.config) return;
      if (!this.config.workspaces.some((w) => w.id === id)) return;
      this.currentWorkspaceId = id;
      this.config.settings.lastWorkspaceId = id;
      persistLastSelected({ ...this.config.settings });
      void this.validate(id);
    },

    replaceWorkspace(ws: Workspace): void {
      if (!this.config) return;
      const i = this.config.workspaces.findIndex((w) => w.id === ws.id);
      if (i >= 0) {
        this.config.workspaces[i] = ws;
      } else {
        this.config.workspaces.push(ws);
      }
    },

    async createWorkspace(name: string, icon?: string): Promise<Workspace> {
      const now = Date.now();
      const draft: Workspace = {
        id: newWorkspaceId(),
        name: name.trim() || "新工作区",
        icon: icon ?? "📁",
        actions: [],
        createdAt: now,
        updatedAt: now,
      };
      try {
        this.saving = true;
        const saved = await api.saveWorkspace(draft);
        if (this.config) {
          this.config.workspaces.push(saved);
          this.currentWorkspaceId = saved.id;
          this.config.settings.lastWorkspaceId = saved.id;
        }
        return saved;
      } catch (e) {
        message.error(api.toApiError(e).message);
        throw e;
      } finally {
        this.saving = false;
      }
    },

    async saveWorkspaceMeta(ws: Workspace): Promise<void> {
      try {
        this.saving = true;
        const saved = await api.saveWorkspace(ws);
        this.replaceWorkspace(saved);
      } catch (e) {
        message.error(api.toApiError(e).message);
        throw e;
      } finally {
        this.saving = false;
      }
    },

    async deleteWorkspace(id: string): Promise<void> {
      try {
        await api.deleteWorkspace(id);
        if (!this.config) return;
        const idx = this.config.workspaces.findIndex((w) => w.id === id);
        const removed = idx >= 0 ? this.config.workspaces.splice(idx, 1)[0] : undefined;
        removed?.actions.forEach((a) => {
          delete this.validations[a.id];
        });
        if (this.currentWorkspaceId === id) {
          const next = this.config.workspaces[Math.min(idx, this.config.workspaces.length - 1)];
          this.currentWorkspaceId = next?.id ?? null;
        }
      } catch (e) {
        message.error(api.toApiError(e).message);
        throw e;
      }
    },

    async duplicateWorkspace(id: string): Promise<void> {
      try {
        const created = await api.duplicateWorkspace(id);
        if (this.config) {
          const idx = this.config.workspaces.findIndex((w) => w.id === id);
          if (idx >= 0) this.config.workspaces.splice(idx + 1, 0, created);
          else this.config.workspaces.push(created);
        }
        this.selectWorkspace(created.id);
        await this.validate(created.id);
      } catch (e) {
        message.error(api.toApiError(e).message);
        throw e;
      }
    },

    async addAction(workspaceId: string, action: WorkspaceAction, index?: number): Promise<void> {
      try {
        this.saving = true;
        const ws = await api.addAction(workspaceId, action, index);
        this.replaceWorkspace(ws);
        await this.validate(workspaceId);
      } catch (e) {
        message.error(api.toApiError(e).message);
        throw e;
      } finally {
        this.saving = false;
      }
    },

    async updateAction(workspaceId: string, action: WorkspaceAction): Promise<void> {
      try {
        this.saving = true;
        const ws = await api.updateAction(workspaceId, action);
        this.replaceWorkspace(ws);
        await this.validate(workspaceId);
      } catch (e) {
        message.error(api.toApiError(e).message);
        throw e;
      } finally {
        this.saving = false;
      }
    },

    async removeAction(workspaceId: string, actionId: string): Promise<void> {
      try {
        const ws = await api.deleteAction(workspaceId, actionId);
        this.replaceWorkspace(ws);
        delete this.validations[actionId];
      } catch (e) {
        const err = api.toApiError(e);
        if (err.code === "ACTION_NOT_FOUND" || err.code === "WORKSPACE_NOT_FOUND") {
          await this.refreshWorkspaces();
        } else {
          message.error(err.message);
        }
        throw e;
      }
    },

    async reorder(workspaceId: string, orderedIds: string[], rollback: WorkspaceAction[]): Promise<void> {
      try {
        const ws = await api.reorderActions(workspaceId, orderedIds);
        this.replaceWorkspace(ws);
      } catch (e) {
        const err = api.toApiError(e);
        const ws = this.config?.workspaces.find((w) => w.id === workspaceId);
        if (ws) ws.actions = cloneActions(rollback);
        if (err.code === "INVALID_ARGUMENT") {
          // 排序列表与后端不匹配：静默刷新
          await this.refreshWorkspaces();
        } else {
          message.error(err.message);
        }
      }
    },

    async toggleAction(workspaceId: string, actionId: string, enabled: boolean): Promise<void> {
      const action = this.config?.workspaces.find((w) => w.id === workspaceId)?.actions.find((a) => a.id === actionId);
      if (action) action.enabled = enabled;
      try {
        const updated = await api.setActionEnabled(workspaceId, actionId, enabled);
        this.replaceWorkspace(updated);
      } catch (e) {
        const err = api.toApiError(e);
        const target = this.config?.workspaces
          .find((w) => w.id === workspaceId)
          ?.actions.find((a) => a.id === actionId);
        if (target) target.enabled = !enabled;
        if (err.code === "ACTION_NOT_FOUND" || err.code === "WORKSPACE_NOT_FOUND") {
          await this.refreshWorkspaces();
        } else {
          message.error(err.message);
        }
      }
    },

    async validate(workspaceId: string): Promise<void> {
      try {
        const list = await api.validateWorkspace(workspaceId);
        const ids = new Set(list.map((v) => v.actionId));
        const ws = this.config?.workspaces.find((w) => w.id === workspaceId);
        ws?.actions.forEach((a) => {
          if (!ids.has(a.id)) delete this.validations[a.id];
        });
        for (const v of list) {
          this.validations[v.actionId] = v;
        }
      } catch (e) {
        const err = api.toApiError(e);
        if (err.code === "WORKSPACE_NOT_FOUND") {
          await this.refreshWorkspaces();
        }
      }
    },

    async validateAll(): Promise<void> {
      if (!this.config) return;
      await Promise.all(this.config.workspaces.map((w) => this.validate(w.id)));
    },

    async refreshWorkspaces(): Promise<void> {
      try {
        const list = await api.listWorkspaces();
        if (!this.config) return;
        this.config.workspaces = list;
        if (!this.currentWorkspaceId || !list.some((w) => w.id === this.currentWorkspaceId)) {
          this.currentWorkspaceId = list[0]?.id ?? null;
        }
      } catch {
        // 静默失败
      }
    },

    async updateSettings(settings: AppSettings): Promise<void> {
      if (!this.config) return;
      const prev = { ...this.config.settings };
      this.config.settings = { ...this.config.settings, ...settings };
      try {
        const saved = await api.updateSettings(settings);
        if (this.config) this.config.settings = saved;
      } catch (e) {
        if (this.config) this.config.settings = prev;
        message.error(api.toApiError(e).message);
      }
    },

    async exportConfig(path: string): Promise<void> {
      try {
        await api.exportConfig(path);
      } catch (e) {
        message.error(api.toApiError(e).message);
        throw e;
      }
    },

    async previewImport(path: string): Promise<ImportPreview> {
      return api.previewImport(path);
    },

    async importConfig(path: string, mode: "replace" | "merge"): Promise<ImportReport> {
      const report = await api.importConfig(path, mode);
      this.config = report.config;
      const list = report.config.workspaces;
      if (!this.currentWorkspaceId || !list.some((w) => w.id === this.currentWorkspaceId)) {
        this.currentWorkspaceId = list[0]?.id ?? null;
      }
      await this.validateAll();
      return report;
    },

    applyConfigFromEvent(config: AppConfig): void {
      this.config = config;
      const list = config.workspaces;
      if (!this.currentWorkspaceId || !list.some((w) => w.id === this.currentWorkspaceId)) {
        this.currentWorkspaceId = list[0]?.id ?? null;
      }
      void this.validateAll();
    },

    setHotkeyErrors(errors: HotkeyError[]): void {
      this.hotkeyErrors = errors;
    },

    /** 应用内重复快捷键：返回与之重复的其他工作区名称，无重复返回 null */
    hotkeyDuplicateOf(workspaceId: string | null, hotkey: string | undefined): string | null {
      const canon = canonicalHotkey(hotkey);
      if (!canon) return null;
      const other = this.workspaces.find((w) => w.id !== workspaceId && canonicalHotkey(w.hotkey) === canon);
      return other?.name ?? null;
    },

    hotkeyErrorsFor(workspaceId: string): HotkeyError[] {
      return this.hotkeyErrors.filter((e) => e.workspaceId === workspaceId);
    },
  },
});

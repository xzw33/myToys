import { defineStore } from "pinia";
import * as api from "../api/launcher";
import type { ConfigResetNotice } from "../../../types/app";
import type { IndexStatus, LauncherConfig, LauncherSettings } from "../types/launcher";
import { message } from "../../../utils/feedback";

interface LauncherStateUi {
  config: LauncherConfig | null;
  resetNotice: ConfigResetNotice | null;
  indexStatus: IndexStatus;
  saving: boolean;
  loaded: boolean;
}

export const useLauncherStore = defineStore("launcher", {
  state: (): LauncherStateUi => ({
    config: null,
    resetNotice: null,
    indexStatus: { appsReady: false, filesBuilding: false, filesIndexed: 0 },
    saving: false,
    loaded: false,
  }),
  getters: {
    settings(state): LauncherSettings | null {
      return state.config?.settings ?? null;
    },
  },
  actions: {
    async loadConfig(): Promise<void> {
      const res = await api.getLauncherConfig();
      this.config = res.config;
      this.resetNotice = res.resetNotice;
      this.loaded = true;
    },
    async updateSettings(settings: LauncherSettings): Promise<void> {
      if (!this.config) return;
      const prev = { ...this.config.settings };
      this.config.settings = settings;
      this.saving = true;
      try {
        const saved = await api.updateLauncherSettings(settings);
        if (this.config) this.config.settings = saved;
      } catch (e) {
        if (this.config) this.config.settings = prev;
        message.error(api.toApiError(e).message);
      } finally {
        this.saving = false;
      }
    },
    async refreshStatus(): Promise<void> {
      try {
        this.indexStatus = await api.launcherIndexStatus();
      } catch {
        // 忽略状态刷新失败
      }
    },
    async rebuildIndex(): Promise<void> {
      await api.launcherRebuildIndex();
      await this.refreshStatus();
    },
  },
});

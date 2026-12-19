import { defineStore } from "pinia";
import * as api from "../api/paste";
import type { ConfigResetNotice } from "../../../types/app";
import type { HistoryItem, PasteConfig, PasteSettings } from "../types/paste";
import { message } from "../../../utils/feedback";

interface PasteUiState {
  config: PasteConfig | null;
  resetNotice: ConfigResetNotice | null;
  saving: boolean;
  loaded: boolean;
  history: HistoryItem[];
  historyLoading: boolean;
}

export const usePasteStore = defineStore("paste", {
  state: (): PasteUiState => ({
    config: null,
    resetNotice: null,
    saving: false,
    loaded: false,
    history: [],
    historyLoading: false,
  }),
  getters: {
    settings(state): PasteSettings | null {
      return state.config?.settings ?? null;
    },
  },
  actions: {
    async loadConfig(): Promise<void> {
      const res = await api.getPasteConfig();
      this.config = res.config;
      this.resetNotice = res.resetNotice;
      this.loaded = true;
    },
    async updateSettings(settings: PasteSettings): Promise<boolean> {
      if (!this.config) return false;
      const prev = { ...this.config.settings };
      this.config.settings = settings;
      this.saving = true;
      try {
        const saved = await api.updatePasteSettings(settings);
        if (this.config) this.config.settings = saved;
        return true;
      } catch (e) {
        if (this.config) this.config.settings = prev;
        message.error(api.toApiError(e).message);
        return false;
      } finally {
        this.saving = false;
      }
    },
    async loadHistory(): Promise<void> {
      this.historyLoading = true;
      try {
        this.history = await api.pasteHistoryList();
      } finally {
        this.historyLoading = false;
      }
    },
    async setSaved(id: string, saved: boolean): Promise<HistoryItem> {
      const updated = await api.pasteHistorySetSaved(id, saved);
      const idx = this.history.findIndex((item) => item.id === id);
      if (idx >= 0) this.history[idx] = updated;
      return updated;
    },
    async deleteItem(id: string): Promise<void> {
      await api.pasteHistoryDelete(id);
      this.history = this.history.filter((item) => item.id !== id);
    },
    async clearUnsaved(): Promise<number> {
      const removed = await api.pasteHistoryClearUnsaved();
      this.history = this.history.filter((item) => item.saved);
      return removed;
    },
  },
});

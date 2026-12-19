import { defineStore } from "pinia";
import * as api from "../api/picker";
import type { ConfigResetNotice } from "../../../types/app";
import type { PickerConfig, PickerSettings } from "../types/picker";
import { message } from "../../../utils/feedback";

interface PickerUiState {
  config: PickerConfig | null;
  resetNotice: ConfigResetNotice | null;
  saving: boolean;
  loaded: boolean;
}

export const usePickerStore = defineStore("picker", {
  state: (): PickerUiState => ({
    config: null,
    resetNotice: null,
    saving: false,
    loaded: false,
  }),
  getters: {
    settings(state): PickerSettings | null {
      return state.config?.settings ?? null;
    },
  },
  actions: {
    async loadConfig(): Promise<void> {
      const res = await api.getPickerConfig();
      this.config = res.config;
      this.resetNotice = res.resetNotice;
      this.loaded = true;
    },
    async updateSettings(settings: PickerSettings): Promise<void> {
      if (!this.config) return;
      const prev = { ...this.config.settings };
      this.config.settings = settings;
      this.saving = true;
      try {
        const saved = await api.updatePickerSettings(settings);
        if (this.config) this.config.settings = saved;
      } catch (e) {
        if (this.config) this.config.settings = prev;
        message.error(api.toApiError(e).message);
      } finally {
        this.saving = false;
      }
    },
  },
});

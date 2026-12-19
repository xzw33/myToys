import { defineStore } from "pinia";
import * as api from "../api/app";
import * as appEvents from "../api/events";
import type { AppConfig, AppSettings, ConfigResetNotice, HotkeyError } from "../types/app";
import { MODULES, MODULE_MAP, resolveInitialModuleId, sortedModules, type ToyModule } from "../modules/registry";
import { debounce } from "../utils/debounce";
import { message } from "../utils/feedback";

export const LAST_MODULE_KEY = "mytoys.lastModule";

function readLegacyLastModule(): string | null {
  try {
    return typeof localStorage === "undefined" ? null : localStorage.getItem(LAST_MODULE_KEY);
  } catch {
    return null;
  }
}

const persistLastModule = debounce((moduleId: string) => {
  api.setLastModule(moduleId).catch(() => {});
}, 1000);

/**
 * 应用外壳状态（M1：应用配置来自 config.json）。
 * lastModule 持久化由后端 set_last_module 完成；localStorage 仅作为加载前的临时兜底。
 */
export const useAppStore = defineStore("app", {
  state: () => ({
    appConfig: null as AppConfig | null,
    currentModuleId: "",
    lastModule: readLegacyLastModule() as string | null,
    resetNotice: null as ConfigResetNotice | null,
    hotkeyErrors: [] as HotkeyError[],
    loaded: false,
    eventsBound: false,
  }),
  getters: {
    modules: (): ToyModule[] => sortedModules(),
    settings(state): AppSettings | null {
      return state.appConfig?.settings ?? null;
    },
    currentModule(state): ToyModule | null {
      return MODULE_MAP[state.currentModuleId] ?? null;
    },
  },
  actions: {
    /** 启动时一次取齐：应用配置 + 应用级重置提示 + 热键错误 */
    async loadAppState(): Promise<void> {
      const res = await api.getAppState();
      this.appConfig = res.config;
      this.lastModule = res.config.lastModule ?? null;
      this.resetNotice = res.resetNotice;
      this.hotkeyErrors = res.hotkeyErrors;
      this.loaded = true;
      // 同步一份到 localStorage，供下次加载失败时兜底
      try {
        if (this.lastModule) localStorage.setItem(LAST_MODULE_KEY, this.lastModule);
      } catch {
        // 忽略存储不可用
      }
    },
    resolveInitialModuleId(): string {
      return resolveInitialModuleId(this.lastModule);
    },
    setCurrentModule(id: string): void {
      if (!MODULE_MAP[id]) return;
      this.currentModuleId = id;
      this.lastModule = id;
      if (this.appConfig) this.appConfig.lastModule = id;
      persistLastModule(id);
    },
    async updateSettings(settings: AppSettings): Promise<void> {
      if (!this.appConfig) return;
      const prev = { ...this.appConfig.settings };
      this.appConfig.settings = { ...this.appConfig.settings, ...settings };
      try {
        const saved = await api.updateAppSettings(settings);
        if (this.appConfig) this.appConfig.settings = saved;
      } catch (e) {
        if (this.appConfig) this.appConfig.settings = prev;
        message.error(api.toApiError(e).message);
      }
    },
    setResetNotice(notice: ConfigResetNotice | null): void {
      this.resetNotice = notice;
    },
    /** 应用级事件只绑定一次（App.vue onMounted 调用） */
    bindEvents(): void {
      if (this.eventsBound) return;
      this.eventsBound = true;
      void appEvents.onAppHotkeyErrors((p) => {
        this.hotkeyErrors = p.errors;
      });
    },
    hotkeyErrorsForWorkspace(workspaceId: string): HotkeyError[] {
      return this.hotkeyErrors.filter((e) => e.module === "workbench" && e.ownerId === workspaceId);
    },
    hotkeyErrorsForModule(module: string): HotkeyError[] {
      return this.hotkeyErrors.filter((e) => e.module === module);
    },
  },
});

export { MODULES };

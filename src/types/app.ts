export type ThemeMode = "light" | "dark" | "auto";

/** 应用级设置：只包含整个应用共享的项；模块专属设置在各自模块配置中 */
export interface AppSettings {
  startMinimized: boolean;
  startInTray: boolean;
  closeToTray: boolean;
  autoStart: boolean;
  theme: ThemeMode;
  logRetentionDays: number;
  autoCheckUpdate: boolean;
}

/** 应用配置文件 config.json 的结构 */
export interface AppConfig {
  version: number;
  lastModule: string | null;
  settings: AppSettings;
}

export interface ConfigResetNotice {
  reason: string;
  backupPath: string;
}

/** 热键错误归属模块 + 归属对象（见总体方案 5.1 / 7.3） */
export interface HotkeyError {
  module: string;
  ownerId: string;
  ownerName: string;
  hotkey: string;
  code: string;
  message: string;
}

export interface AppStateResult {
  config: AppConfig;
  resetNotice: ConfigResetNotice | null;
  hotkeyErrors: HotkeyError[];
}

/** 外壳级导入预览（总体方案 7.6） */
export interface ModuleImportBrief {
  moduleId: string;
  name: string;
  version: number;
  supported: boolean;
  /** 模块自定义摘要；工作台为 WorkbenchImportBrief */
  summary: unknown;
}

export interface ImportPreview {
  formatVersion: number;
  exportedAt: number;
  modules: ModuleImportBrief[];
}

export interface ModuleImportReport {
  moduleId: string;
  added: number;
  updated: number;
  clearedHotkeys: string[];
}

export interface ImportReport {
  mode: string;
  scope: string;
  backups: string[];
  modules: ModuleImportReport[];
  ignoredModules: string[];
}

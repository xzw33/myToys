export type ActionType = "app" | "url" | "folder" | "script";

export type SingleInstanceMode = "focus" | "skip" | "new";

export type WindowState = "normal" | "minimized" | "maximized";

export type ThemeMode = "light" | "dark" | "auto";

export interface WorkspaceAction {
  id: string;
  name: string;
  type: ActionType;
  enabled: boolean;
  note?: string;

  // --- type === 'app' ---
  exePath?: string;
  args?: string[];
  workingDir?: string;
  runAsAdmin?: boolean;
  windowState?: WindowState;
  processName?: string;

  // --- type === 'url' | 'folder' | 'script' ---
  target?: string;

  // --- type === 'script' ---
  scriptContent?: string;
  scriptTimeoutMs?: number;

  // --- 通用执行参数 ---
  delayBeforeMs: number;
  singleInstance: SingleInstanceMode;
}

export interface Workspace {
  id: string;
  name: string;
  icon?: string;
  color?: string;
  hotkey?: string;
  actions: WorkspaceAction[];
  createdAt: number;
  updatedAt: number;
}

export interface AppSettings {
  startMinimized: boolean;
  startInTray: boolean;
  closeToTray: boolean;
  autoStart: boolean;
  continueOnError: boolean;
  showWindowOnHotkey: boolean;
  theme: ThemeMode;
  logRetentionDays: number;
  lastWorkspaceId?: string | null;
}

export interface AppConfig {
  version: number;
  workspaces: Workspace[];
  settings: AppSettings;
}

export interface ActionValidation {
  actionId: string;
  ok: boolean;
  code?: string | null;
  message?: string | null;
}

export interface HotkeyError {
  workspaceId: string;
  workspaceName: string;
  hotkey: string;
  code: string;
  message: string;
}

export interface ConfigResetNotice {
  reason: string;
  backupPath: string;
}

export interface GetConfigResult {
  config: AppConfig;
  resetNotice: ConfigResetNotice | null;
  hotkeyErrors: HotkeyError[];
}

export interface ImportPreview {
  version: number;
  workspaceCount: number;
  actionCount: number;
  invalidActionCount: number;
  workspaces: ImportWorkspaceBrief[];
}

export interface ImportWorkspaceBrief {
  id: string;
  name: string;
  actionCount: number;
  scriptCount: number;
  scriptNames?: string[];
}

export interface ImportReport {
  config: AppConfig;
  mode: string;
  backupPath: string;
  added: number;
  updated: number;
  clearedHotkeys: string[];
}

import type { ConfigResetNotice, HotkeyError } from "../../../types/app";

export type { ConfigResetNotice, HotkeyError };

export type ActionType = "app" | "url" | "folder" | "script";

export type SingleInstanceMode = "focus" | "skip" | "new";

export type WindowState = "normal" | "minimized" | "maximized";

export interface WorkspaceAction {
  id: string;
  name: string;
  type: ActionType;
  enabled: boolean;
  note?: string;

  // --- type === 'app' ---
  exePath?: string;
  iconPath?: string;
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

/** 工作台模块专属设置 */
export interface WorkbenchSettings {
  continueOnError: boolean;
  showWindowOnHotkey: boolean;
  lastWorkspaceId?: string | null;
}

/** 工作台模块配置文件 modules/workbench.json 的结构 */
export interface WorkbenchConfig {
  version: number;
  settings: WorkbenchSettings;
  workspaces: Workspace[];
}

export interface ActionValidation {
  actionId: string;
  ok: boolean;
  code?: string | null;
  message?: string | null;
}

export interface GetWorkbenchConfigResult {
  config: WorkbenchConfig;
  resetNotice: ConfigResetNotice | null;
}

/** 工作台导入摘要（对应后端 WorkbenchImportBrief） */
export interface WorkbenchImportBrief {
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

/** 工作台选择应用弹窗中的应用条目（已安装应用或当前桌面活跃应用） */
export interface AppChoice {
  key: string;
  name: string;
  exePath: string;
  iconPath: string;
  processName: string | null;
  workingDir: string | null;
  subtitle: string;
  origin: "installed" | "active";
  pid: number | null;
  windowTitle: string | null;
}

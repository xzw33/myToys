import { invoke } from "@tauri-apps/api/core";
import type {
  ActionValidation,
  AppConfig,
  AppSettings,
  GetConfigResult,
  HotkeyError,
  ImportPreview,
  ImportReport,
  Workspace,
  WorkspaceAction,
} from "../types/workspace";
import type { ApiError, DetectResult, RunAccepted, RunSnapshot } from "../types/runtime";

export function isApiError(e: unknown): e is ApiError {
  return typeof e === "object" && e !== null && "code" in e && "message" in e;
}

export function toApiError(e: unknown): ApiError {
  if (isApiError(e)) return e;
  if (typeof e === "string") return { code: "UNKNOWN", message: e };
  if (e instanceof Error) return { code: "UNKNOWN", message: e.message };
  return { code: "UNKNOWN", message: String(e) };
}

export async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw toApiError(e);
  }
}

// 配置与设置
export const getConfig = () => call<GetConfigResult>("get_config");
export const getSettings = () => call<AppSettings>("get_settings");
export const updateSettings = (settings: AppSettings) => call<AppSettings>("update_settings", { settings });

// 工作区 CRUD
export const listWorkspaces = () => call<Workspace[]>("list_workspaces");
export const saveWorkspace = (workspace: Workspace) => call<Workspace>("save_workspace", { workspace });
export const deleteWorkspace = (id: string) => call<void>("delete_workspace", { id });
export const duplicateWorkspace = (id: string) => call<Workspace>("duplicate_workspace", { id });

// 动作级操作
export const addAction = (workspaceId: string, action: WorkspaceAction, index?: number) =>
  call<Workspace>("add_action", { workspaceId, action, index: index ?? null });
export const updateAction = (workspaceId: string, action: WorkspaceAction) =>
  call<Workspace>("update_action", { workspaceId, action });
export const deleteAction = (workspaceId: string, actionId: string) =>
  call<Workspace>("delete_action", { workspaceId, actionId });
export const reorderActions = (workspaceId: string, orderedIds: string[]) =>
  call<Workspace>("reorder_actions", { workspaceId, orderedIds });
export const setActionEnabled = (workspaceId: string, actionId: string, enabled: boolean) =>
  call<Workspace>("set_action_enabled", { workspaceId, actionId, enabled });

// 校验与探测
export const validateWorkspace = (workspaceId: string) =>
  call<ActionValidation[]>("validate_workspace", { workspaceId });
export const detectActionState = (workspaceId: string, actionId: string) =>
  call<DetectResult>("detect_action_state", { workspaceId, actionId });

// 执行
export const runWorkspace = (workspaceId: string) => call<RunAccepted>("run_workspace", { workspaceId });
export const cancelRun = (runId: string) => call<void>("cancel_run", { runId });
export const getActiveRuns = () => call<RunSnapshot[]>("get_active_runs");

// 对话框与目录
export const pickExecutable = () => call<string | null>("pick_executable");
export const pickFolder = () => call<string | null>("pick_folder");
export const pickSaveFile = (defaultName: string) => call<string | null>("pick_save_file", { defaultName });
export const pickImportFile = () => call<string | null>("pick_import_file");
export const openConfigDir = () => call<void>("open_config_dir");
export const openLogDir = () => call<void>("open_log_dir");

// 导入导出
export const exportConfig = (path: string) => call<void>("export_config", { path });
export const previewImport = (path: string) => call<ImportPreview>("preview_import", { path });
export const importConfig = (path: string, mode: "replace" | "merge") =>
  call<ImportReport>("import_config", { path, mode });

export type { HotkeyError, AppConfig };

import { call, isApiError, toApiError } from "../../../api/commands";
import type { ImportPreview, ImportReport } from "../../../types/app";
import type {
  ActionValidation,
  AppChoice,
  GetWorkbenchConfigResult,
  HotkeyError,
  Workspace,
  WorkspaceAction,
  WorkbenchConfig,
  WorkbenchSettings,
} from "../types/workspace";
import type { DetectResult, RunAccepted, RunSnapshot } from "../types/runtime";

export { isApiError, toApiError };

// 工作台模块配置与设置（M1：独立 modules/workbench.json）
export const getConfig = () => call<GetWorkbenchConfigResult>("get_workbench_config");
export const getWorkbenchSettings = () => call<WorkbenchSettings>("get_workbench_settings");
export const updateWorkbenchSettings = (settings: WorkbenchSettings) =>
  call<WorkbenchSettings>("update_workbench_settings", { settings });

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

// 选择应用：已安装应用 / 当前桌面激活的软件
export const listInstalledApps = () => call<AppChoice[]>("list_installed_apps");
export const listActiveDesktopApps = () => call<AppChoice[]>("list_active_desktop_apps");
export const getAppIcon = (path: string) => call<string | null>("get_app_icon", { path });

// 执行
export const runWorkspace = (workspaceId: string) => call<RunAccepted>("run_workspace", { workspaceId });
export const cancelRun = (runId: string) => call<void>("cancel_run", { runId });
export const getActiveRuns = () => call<RunSnapshot[]>("get_active_runs");

// 工作台数据导入导出（命令由外壳 transfer 提供，scope = "all" | "workbench"）
export const exportConfig = (path: string, scope = "all") => call<void>("export_config", { path, scope });
export const previewImport = (path: string) => call<ImportPreview>("preview_import", { path });
export const importConfig = (path: string, mode: "replace" | "merge", scope = "all") =>
  call<ImportReport>("import_config", { path, mode, scope });

export type { HotkeyError, WorkbenchConfig };

import { call, isApiError, toApiError } from "../../../api/commands";
import type {
  GetLauncherConfigResult,
  IndexStatus,
  LauncherSettings,
  SearchResult,
} from "../types/launcher";

export { isApiError, toApiError };

export const getLauncherConfig = () => call<GetLauncherConfigResult>("get_launcher_config");
export const updateLauncherSettings = (settings: LauncherSettings) =>
  call<LauncherSettings>("update_launcher_settings", { settings });

export const launcherToggle = () => call<void>("launcher_toggle");
export const launcherShow = () => call<void>("launcher_show");
export const launcherHide = () => call<void>("launcher_hide");

export const launcherQuery = (query: string, requestSeq: number) =>
  call<SearchResult[]>("launcher_query", { query, requestSeq });

export const launcherExecute = (result: SearchResult) => call<void>("launcher_execute", { result });

export const launcherIndexStatus = () => call<IndexStatus>("launcher_index_status");
export const launcherRebuildIndex = () => call<void>("launcher_rebuild_index");

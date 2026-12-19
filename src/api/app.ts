import { call, isApiError, toApiError } from "./commands";
import type { AppSettings, AppStateResult } from "../types/app";

export { isApiError, toApiError };

// 应用状态与设置
export const getAppState = () => call<AppStateResult>("get_app_state");
export const updateAppSettings = (settings: AppSettings) => call<AppSettings>("update_app_settings", { settings });
export const setLastModule = (moduleId: string) => call<void>("set_last_module", { moduleId });

// 对话框与目录（通用能力）
export const pickExecutable = () => call<string | null>("pick_executable");
export const pickFolder = () => call<string | null>("pick_folder");
export const pickSaveFile = (defaultName: string) => call<string | null>("pick_save_file", { defaultName });
export const pickImportFile = () => call<string | null>("pick_import_file");
export const openConfigDir = () => call<void>("open_config_dir");
export const openLogDir = () => call<void>("open_log_dir");

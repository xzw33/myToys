import { call, isApiError, toApiError } from "../../../api/commands";
import type {
  GetPasteConfigResult,
  HistoryDetail,
  HistoryItem,
  PasteApplyResult,
  PasteFormat,
  PasteSettings,
} from "../types/paste";

export { isApiError, toApiError };

export const getPasteConfig = () => call<GetPasteConfigResult>("get_paste_config");
export const updatePasteSettings = (settings: PasteSettings) =>
  call<PasteSettings>("update_paste_settings", { settings });

export const pasteOpenChooser = () => call<void>("paste_open_chooser");
export const pasteCancel = () => call<void>("paste_cancel");

export const pasteHistoryList = () => call<HistoryItem[]>("paste_history_list");
export const pasteHistoryDetail = (id: string) => call<HistoryDetail>("paste_history_detail", { id });
export const pasteHistorySetSaved = (id: string, saved: boolean) =>
  call<HistoryItem>("paste_history_set_saved", { id, saved });
export const pasteHistoryDelete = (id: string) => call<void>("paste_history_delete", { id });
export const pasteHistoryClearUnsaved = () => call<number>("paste_history_clear_unsaved");
export const pasteHistoryCopy = (id: string, format: PasteFormat | null = null) =>
  call<PasteApplyResult>("paste_history_copy", { id, format });
export const pasteHistoryApply = (id: string, format: PasteFormat | null = null) =>
  call<PasteApplyResult>("paste_history_apply", { id, format });

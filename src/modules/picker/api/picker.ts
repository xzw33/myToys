import { invoke } from "@tauri-apps/api/core";
import { call, isApiError, toApiError } from "../../../api/commands";
import type {
  CopyFormat,
  GetPickerConfigResult,
  PickResult,
  PickerSettings,
  SnapshotMeta,
} from "../types/picker";

export { isApiError, toApiError };

export const getPickerConfig = () => call<GetPickerConfigResult>("get_picker_config");
export const updatePickerSettings = (settings: PickerSettings) =>
  call<PickerSettings>("update_picker_settings", { settings });

export const pickerStart = () => call<void>("picker_start");
export const pickerCancel = () => call<void>("picker_cancel");
export const pickerSnapshotMeta = () => call<SnapshotMeta>("picker_snapshot_meta");

/** 快照 PNG 二进制（后端用 tauri::ipc::Response 返回 ArrayBuffer） */
export async function pickerSnapshotPng(): Promise<ArrayBuffer> {
  try {
    const data = await invoke<ArrayBuffer | Uint8Array | number[]>("picker_snapshot_png");
    if (data instanceof ArrayBuffer) return data;
    if (ArrayBuffer.isView(data)) {
      return data.buffer.slice(data.byteOffset, data.byteOffset + data.byteLength) as ArrayBuffer;
    }
    if (Array.isArray(data)) return new Uint8Array(data).buffer;
    throw new Error("快照数据为空");
  } catch (e) {
    throw toApiError(e);
  }
}

export const pickerPick = (x: number, y: number, format?: CopyFormat) =>
  call<PickResult>("picker_pick", { x, y, format: format ?? null });

import type { ConfigResetNotice } from "../../../types/app";

export type CopyFormat = "hex" | "rgb" | "hsl";

export interface PickerSettings {
  copyFormat: CopyFormat;
  hexUpperCase: boolean;
  magnifierCells: number;
}

export interface PickerConfig {
  version: number;
  settings: PickerSettings;
}

export interface GetPickerConfigResult {
  config: PickerConfig;
  resetNotice: ConfigResetNotice | null;
}

export interface SnapshotMeta {
  originX: number;
  originY: number;
  width: number;
  height: number;
}

export interface PickResult {
  hex: string;
  rgb: [number, number, number];
  hsl: [number, number, number];
  copiedText: string;
  format: CopyFormat;
}

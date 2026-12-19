import type { ConfigResetNotice } from "../../../types/app";

export type PasteFormat = "plain" | "markdown" | "json";
export type JsonMode = "pretty2" | "pretty4" | "minify";

export interface PasteSettings {
  autoPaste: boolean;
  jsonMode: JsonMode;
  trimTrailingSpaces: boolean;
  stripZeroWidth: boolean;
}

export interface PasteConfig {
  version: number;
  settings: PasteSettings;
}

export interface GetPasteConfigResult {
  config: PasteConfig;
  resetNotice: ConfigResetNotice | null;
}

export interface HistoryItem {
  id: string;
  sourceKind: "text" | "html" | "empty";
  preview: string;
  previewTruncated: boolean;
  textLength: number;
  htmlLength: number;
  createdAt: number;
  saved: boolean;
  savedAt: number | null;
}

export interface HistoryDetail {
  item: HistoryItem;
  text: string | null;
  html: string | null;
}

export interface PasteApplyResult {
  copied: boolean;
  pasted: boolean;
  message?: string | null;
}

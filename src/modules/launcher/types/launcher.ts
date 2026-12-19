import type { ConfigResetNotice } from "../../../types/app";

export interface WebEngine {
  id: string;
  name: string;
  keyword?: string;
  urlTemplate: string;
}

export interface LauncherSettings {
  hotkey: string;
  hideOnBlur: boolean;
  maxResults: number;
  fileSearchEnabled: boolean;
  fileSearchRoots: string[];
  defaultEngineId: string;
  engines: WebEngine[];
  showRecentsOnEmpty: boolean;
}

export interface UsageStat {
  count: number;
  lastUsedAt: number;
}

export interface LauncherConfig {
  version: number;
  settings: LauncherSettings;
  usage: Record<string, UsageStat>;
}

export interface GetLauncherConfigResult {
  config: LauncherConfig;
  resetNotice: ConfigResetNotice | null;
}

export type SearchResult =
  | { id: string; kind: "app"; title: string; subtitle: string; score: number; path: string; args?: string[] | null }
  | { id: string; kind: "file"; title: string; subtitle: string; score: number; path: string }
  | { id: string; kind: "command"; title: string; subtitle: string; score: number; actionId: string }
  | {
      id: string;
      kind: "moduleAction";
      title: string;
      subtitle: string;
      score: number;
      module: string;
      actionId: string;
    }
  | { id: string; kind: "web"; title: string; subtitle: string; score: number; url: string }
  | { id: string; kind: "url"; title: string; subtitle: string; score: number; url: string }
  | { id: string; kind: "calc"; title: string; subtitle: string; score: number; expression: string; value: string };

export interface IndexStatus {
  appsReady: boolean;
  filesBuilding: boolean;
  filesIndexed: number;
}

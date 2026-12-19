import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { WorkbenchConfig } from "../types/workspace";
import type { ApiError } from "../../../types/runtime";
import type { RunAccepted, RunActionPayload, RunSummary } from "../types/runtime";

export const onRunStarted = (cb: (p: RunAccepted) => void): Promise<UnlistenFn> =>
  listen<RunAccepted>("workbench://run/started", (e) => cb(e.payload));

export const onRunAction = (cb: (p: RunActionPayload) => void): Promise<UnlistenFn> =>
  listen<RunActionPayload>("workbench://run/action", (e) => cb(e.payload));

export const onRunFinished = (cb: (p: RunSummary) => void): Promise<UnlistenFn> =>
  listen<RunSummary>("workbench://run/finished", (e) => cb(e.payload));

export const onRunRejected = (cb: (p: ApiError) => void): Promise<UnlistenFn> =>
  listen<ApiError>("workbench://run/rejected", (e) => cb(e.payload));

export const onConfigChanged = (cb: (p: WorkbenchConfig) => void): Promise<UnlistenFn> =>
  listen<WorkbenchConfig>("workbench://config-changed", (e) => cb(e.payload));

export const onHotkeyTriggered = (cb: (p: { workspaceId: string }) => void): Promise<UnlistenFn> =>
  listen<{ workspaceId: string }>("workbench://hotkey-triggered", (e) => cb(e.payload));

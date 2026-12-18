import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { AppConfig, HotkeyError } from "../types/workspace";
import type { ApiError, RunAccepted, RunActionPayload, RunSummary } from "../types/runtime";

export const onRunStarted = (cb: (p: RunAccepted) => void): Promise<UnlistenFn> =>
  listen<RunAccepted>("run://started", (e) => cb(e.payload));

export const onRunAction = (cb: (p: RunActionPayload) => void): Promise<UnlistenFn> =>
  listen<RunActionPayload>("run://action", (e) => cb(e.payload));

export const onRunFinished = (cb: (p: RunSummary) => void): Promise<UnlistenFn> =>
  listen<RunSummary>("run://finished", (e) => cb(e.payload));

export const onRunRejected = (cb: (p: ApiError) => void): Promise<UnlistenFn> =>
  listen<ApiError>("run://rejected", (e) => cb(e.payload));

export const onConfigChanged = (cb: (p: AppConfig) => void): Promise<UnlistenFn> =>
  listen<AppConfig>("config://changed", (e) => cb(e.payload));

export const onHotkeyTriggered = (cb: (p: { workspaceId: string }) => void): Promise<UnlistenFn> =>
  listen<{ workspaceId: string }>("hotkey://triggered", (e) => cb(e.payload));

export const onHotkeyErrors = (cb: (p: { errors: HotkeyError[] }) => void): Promise<UnlistenFn> =>
  listen<{ errors: HotkeyError[] }>("hotkey://errors", (e) => cb(e.payload));

import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { IndexStatus } from "../types/launcher";

export const onLauncherShown = (cb: (p: { reset: boolean }) => void): Promise<UnlistenFn> =>
  listen<{ reset: boolean }>("launcher://shown", (e) => cb(e.payload));

export const onLauncherIndexStatus = (cb: (p: IndexStatus) => void): Promise<UnlistenFn> =>
  listen<IndexStatus>("launcher://index-status", (e) => cb(e.payload));

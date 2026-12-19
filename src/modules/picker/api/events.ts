import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { SnapshotMeta } from "../types/picker";

export const onPickerOpen = (cb: (meta: SnapshotMeta) => void): Promise<UnlistenFn> =>
  listen<SnapshotMeta>("picker://open", (e) => cb(e.payload));

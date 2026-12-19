import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface PasteOpenPayload {
  sessionId: string;
}

export const onPasteOpen = (cb: (p: PasteOpenPayload) => void): Promise<UnlistenFn> =>
  listen<PasteOpenPayload>("paste://open", (e) => cb(e.payload));

export const onPasteHistoryChanged = (cb: () => void): Promise<UnlistenFn> =>
  listen("paste://history-changed", () => cb());

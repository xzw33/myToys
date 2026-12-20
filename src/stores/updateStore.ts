import { defineStore } from "pinia";
import { getVersion } from "@tauri-apps/api/app";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { message } from "../utils/feedback";

export type UpdatePhase =
  | "idle"
  | "checking"
  | "available"
  | "downloading"
  | "installing"
  | "upToDate"
  | "error";

export interface UpdateInfo {
  version: string;
  currentVersion: string;
  date?: string;
  body?: string;
}

interface UpdateState {
  currentVersion: string;
  phase: UpdatePhase;
  info: UpdateInfo | null;
  progress: number | null;
  downloadedBytes: number;
  totalBytes: number | null;
  error: string;
  modalVisible: boolean;
  lastCheckedAt: number;
}

// Update 是非序列化的 Rust 资源句柄，不放进 Pinia state
let pendingUpdate: Update | null = null;
let busy = false;

function translateUpdaterMessage(raw: string): string {
  if (/could not fetch a valid release json from the remote/i.test(raw)) {
    return "无法获取更新信息（可能尚未发布版本或网络不可用）";
  }
  return raw;
}

function errorText(e: unknown): string {
  if (typeof e === "string") return translateUpdaterMessage(e);
  if (e instanceof Error) return translateUpdaterMessage(e.message);
  if (e && typeof e === "object" && "message" in e) {
    const msg = (e as { message?: unknown }).message;
    if (typeof msg === "string") return translateUpdaterMessage(msg);
  }
  return translateUpdaterMessage(String(e));
}

async function closePendingUpdate(): Promise<void> {
  if (!pendingUpdate) return;
  const old = pendingUpdate;
  pendingUpdate = null;
  try {
    await old.close();
  } catch {
    // 资源可能已被释放
  }
}

export const useUpdateStore = defineStore("update", {
  state: (): UpdateState => ({
    currentVersion: "",
    phase: "idle",
    info: null,
    progress: null,
    downloadedBytes: 0,
    totalBytes: null,
    error: "",
    modalVisible: false,
    lastCheckedAt: 0,
  }),
  getters: {
    busy(state): boolean {
      return state.phase === "checking" || state.phase === "downloading" || state.phase === "installing";
    },
  },
  actions: {
    async initVersion(): Promise<void> {
      if (this.currentVersion) return;
      try {
        this.currentVersion = await getVersion();
      } catch {
        this.currentVersion = "";
      }
    },

    async runCheck(silent: boolean, showModal: boolean): Promise<boolean> {
      this.phase = "checking";
      this.error = "";
      await this.initVersion();
      try {
        await closePendingUpdate();
        this.info = null;
        const found = await check({ timeout: 15000 });
        this.lastCheckedAt = Date.now();
        if (found) {
          pendingUpdate = found;
          this.info = {
            version: found.version,
            currentVersion: found.currentVersion,
            date: found.date,
            body: found.body,
          };
          this.phase = "available";
          this.progress = null;
          this.downloadedBytes = 0;
          this.totalBytes = null;
          if (showModal) this.modalVisible = true;
          return true;
        }
        this.phase = "upToDate";
        if (!silent) message.success("当前已是最新版本");
        return false;
      } catch (e) {
        this.phase = "error";
        this.error = errorText(e);
        this.lastCheckedAt = Date.now();
        if (!silent) message.error(`检查更新失败：${this.error}`);
        return false;
      }
    },

    /** 检查更新；silent=true 时不弹出成功/失败提示（用于启动自动检查） */
    async checkForUpdate(opts: { silent?: boolean; showModal?: boolean } = {}): Promise<void> {
      if (busy) return;
      busy = true;
      try {
        await this.runCheck(!!opts.silent, opts.showModal !== false);
      } finally {
        busy = false;
      }
    },

    showUpdateModal(): void {
      if (this.info) this.modalVisible = true;
    },

    closeUpdateModal(): void {
      if (this.busy) return;
      this.modalVisible = false;
    },

    /** 下载并启动安装程序（Windows 下安装完成后安装器会自动重启应用） */
    async downloadAndInstall(): Promise<void> {
      if (busy) return;
      busy = true;
      try {
        if (!pendingUpdate) {
          const found = await this.runCheck(true, false);
          if (!found || !pendingUpdate) return;
        }
        const update = pendingUpdate;
        this.phase = "downloading";
        this.error = "";
        this.progress = 0;
        this.downloadedBytes = 0;
        this.totalBytes = null;
        this.modalVisible = true;
        await update.downloadAndInstall(
          (event) => {
            if (event.event === "Started") {
              this.totalBytes = event.data.contentLength ?? null;
              this.downloadedBytes = 0;
              this.progress = this.totalBytes && this.totalBytes > 0 ? 0 : null;
            } else if (event.event === "Progress") {
              this.downloadedBytes += event.data.chunkLength;
              if (this.totalBytes && this.totalBytes > 0) {
                this.progress = Math.min(
                  100,
                  Math.round((this.downloadedBytes / this.totalBytes) * 100),
                );
              } else {
                this.progress = null;
              }
            } else if (event.event === "Finished") {
              this.progress = 100;
            }
          },
          { timeout: 30 * 60 * 1000, restartAfterInstall: true },
        );
        this.phase = "installing";
        this.progress = 100;
        await relaunch();
        await closePendingUpdate();
      } catch (e) {
        this.phase = "error";
        this.error = errorText(e);
        message.error(`更新失败：${this.error}`);
        await closePendingUpdate();
      } finally {
        busy = false;
      }
    },
  },
});

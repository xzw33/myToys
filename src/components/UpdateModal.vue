<script setup lang="ts">
import { computed } from "vue";
import { NButton, NModal } from "naive-ui";
import { useUpdateStore } from "../stores/updateStore";

const store = useUpdateStore();

const visible = computed(() => store.modalVisible && !!store.info);
const busy = computed(() => store.phase === "downloading" || store.phase === "installing");
const title = computed(() => {
  if (!store.info) return "发现新版本";
  if (store.phase === "downloading") return `正在下载 v${store.info.version}`;
  if (store.phase === "installing") return "正在安装更新";
  if (store.phase === "error") return "更新失败";
  return `发现新版本 v${store.info.version}`;
});
const buttonLabel = computed(() => {
  if (store.phase === "downloading") return "正在下载…";
  if (store.phase === "installing") return "正在安装…";
  if (store.phase === "error") return "重试更新";
  return "下载并安装";
});
const progressWidth = computed(() => {
  if (store.progress === null) return "35%";
  return `${Math.max(0, Math.min(100, store.progress))}%`;
});

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function formatDate(input?: string): string {
  if (!input) return "";
  const d = new Date(input);
  if (Number.isNaN(d.getTime())) return input;
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

function onShowChange(v: boolean): void {
  if (!v) store.closeUpdateModal();
}
</script>

<template>
  <n-modal
    :show="visible"
    preset="card"
    :title="title"
    style="width: 560px; max-width: 94vw"
    :bordered="false"
    :closable="!busy"
    :mask-closable="!busy"
    @update:show="onShowChange"
  >
    <div v-if="store.info" class="update-body">
      <div class="version-row">
        <span class="ver-badge current">当前 v{{ store.info.currentVersion || store.currentVersion }}</span>
        <span class="ver-arrow">→</span>
        <span class="ver-badge next">v{{ store.info.version }}</span>
      </div>
      <div v-if="store.info.date" class="date-line">发布日期：{{ formatDate(store.info.date) }}</div>
      <pre v-if="store.info.body" class="release-notes">{{ store.info.body }}</pre>
      <div v-else class="release-notes muted">该版本没有附加更新说明。</div>

      <div v-if="busy" class="progress-area">
        <div class="progress-track">
          <div
            class="progress-fill"
            :class="{ indeterminate: store.progress === null }"
            :style="{ width: progressWidth }"
          />
        </div>
        <div class="progress-text">
          <template v-if="store.phase === 'installing'">下载完成，正在启动安装程序…</template>
          <template v-else-if="store.progress === null">
            正在下载… {{ formatBytes(store.downloadedBytes) }}
          </template>
          <template v-else>
            正在下载 {{ store.progress }}%
            <template v-if="store.totalBytes">
              （{{ formatBytes(store.downloadedBytes) }} / {{ formatBytes(store.totalBytes) }}）
            </template>
          </template>
        </div>
      </div>

      <div v-if="store.error" class="error-line">更新失败：{{ store.error }}</div>

      <div class="update-hint">
        更新包会经过签名校验；安装时显示进度窗口，安装完成后应用会自动重启。也可以点击「稍后」从设置页再次更新。
      </div>
    </div>

    <template #footer>
      <div class="modal-footer">
        <n-button v-if="!busy" :focusable="false" @click="store.closeUpdateModal()">稍后</n-button>
        <n-button
          type="primary"
          :loading="busy"
          :disabled="busy"
          :focusable="false"
          @click="store.downloadAndInstall()"
        >
          {{ buttonLabel }}
        </n-button>
      </div>
    </template>
  </n-modal>
</template>

<style scoped>
.update-body {
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.version-row {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}
.ver-badge {
  display: inline-flex;
  align-items: center;
  height: 26px;
  padding: 0 10px;
  border-radius: 8px;
  font-size: 12.5px;
  font-weight: 700;
}
.ver-badge.current {
  background: var(--wb-surface);
  color: var(--wb-text-dim);
}
.ver-badge.next {
  background: var(--wb-accent-soft);
  color: var(--wb-accent);
}
.ver-arrow {
  color: var(--wb-text-dim);
}
.date-line {
  font-size: 12px;
  color: var(--wb-text-dim);
}
.release-notes {
  margin: 0;
  max-height: 180px;
  overflow-y: auto;
  padding: 10px 12px;
  border-radius: 10px;
  border: 1px solid var(--wb-border);
  background: var(--wb-surface);
  color: var(--wb-text-2);
  font-family: inherit;
  font-size: 12.5px;
  line-height: 1.6;
  white-space: pre-wrap;
  word-break: break-word;
}
.release-notes.muted {
  color: var(--wb-text-dim);
}
.progress-area {
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.progress-track {
  height: 8px;
  border-radius: 999px;
  background: var(--wb-surface);
  border: 1px solid var(--wb-border);
  overflow: hidden;
}
.progress-fill {
  height: 100%;
  border-radius: 999px;
  background: var(--wb-accent);
  transition: width 0.2s ease;
}
.progress-fill.indeterminate {
  opacity: 0.6;
}
.progress-text {
  font-size: 12px;
  color: var(--wb-text-2);
}
.error-line {
  font-size: 12px;
  line-height: 1.5;
  color: var(--wb-danger);
  background: var(--wb-danger-soft);
  border-radius: 9px;
  padding: 8px 10px;
  word-break: break-word;
}
.update-hint {
  font-size: 11.5px;
  line-height: 1.55;
  color: var(--wb-text-dim);
}
.modal-footer {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}
</style>

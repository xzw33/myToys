<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import * as api from "./api/paste";
import { onPasteHistoryChanged, onPasteOpen } from "./api/events";
import type { HistoryItem } from "./types/paste";
import { formatTime, itemCharCount, sourceText } from "./utils/format";

const history = ref<HistoryItem[]>([]);
const selected = ref(0);
const loading = ref(true);
const busy = ref(false);
const errorLine = ref("");
const listEl = ref<HTMLElement | null>(null);

let unlistenOpen: (() => void) | null = null;
let unlistenHistory: (() => void) | null = null;
let blurTimer: number | null = null;
let dragging = false;

const current = computed(() => history.value[selected.value] ?? null);

function setError(e: unknown): void {
  const err = api.toApiError(e);
  errorLine.value = err.detail ? `${err.message}：${err.detail}` : err.message;
}

async function scrollSelectedIntoView(): Promise<void> {
  await nextTick();
  const el = listEl.value?.querySelector(`[data-idx="${selected.value}"]`);
  el?.scrollIntoView({ block: "nearest" });
}

function selectRow(index: number, scroll = true): void {
  if (history.value.length === 0) {
    selected.value = 0;
    return;
  }
  const count = history.value.length;
  selected.value = ((index % count) + count) % count;
  if (scroll) void scrollSelectedIntoView();
}

async function refreshHistory(): Promise<void> {
  try {
    const list = await api.pasteHistoryList();
    history.value = list;
    if (selected.value >= list.length) {
      selected.value = Math.max(0, list.length - 1);
    }
    errorLine.value = "";
  } catch (e) {
    setError(e);
  } finally {
    loading.value = false;
  }
}

async function applyItem(item: HistoryItem): Promise<void> {
  if (busy.value) return;
  const idx = history.value.findIndex((h) => h.id === item.id);
  if (idx >= 0) selected.value = idx;
  busy.value = true;
  errorLine.value = "";
  try {
    await api.pasteHistoryApply(item.id, null);
    // 后端应用成功后会隐藏窗口，下次打开由 paste://open 重置状态
  } catch (e) {
    setError(e);
    busy.value = false;
  }
}

async function toggleSaved(item: HistoryItem): Promise<void> {
  if (busy.value) return;
  try {
    const updated = await api.pasteHistorySetSaved(item.id, !item.saved);
    const idx = history.value.findIndex((h) => h.id === item.id);
    if (idx >= 0) history.value[idx] = updated;
    errorLine.value = "";
  } catch (e) {
    setError(e);
  }
}

async function deleteItem(item: HistoryItem): Promise<void> {
  if (busy.value) return;
  try {
    await api.pasteHistoryDelete(item.id);
    const idx = history.value.findIndex((h) => h.id === item.id);
    if (idx >= 0) {
      history.value.splice(idx, 1);
      if (selected.value >= history.value.length) {
        selected.value = Math.max(0, history.value.length - 1);
      }
    }
    errorLine.value = "";
  } catch (e) {
    setError(e);
  }
}

async function cancel(): Promise<void> {
  if (busy.value) return;
  try {
    await api.pasteCancel();
  } catch {
    // 取消失败也忽略，窗口由后端隐藏
  }
}

async function startDrag(e: MouseEvent): Promise<void> {
  if (e.button !== 0) return;
  const target = e.target as HTMLElement | null;
  if (target?.closest("button")) return;
  dragging = true;
  try {
    await getCurrentWindow().startDragging();
  } catch {
    // 无拖动权限时忽略
  }
  window.setTimeout(() => {
    dragging = false;
  }, 300);
}

function onKeydown(e: KeyboardEvent): void {
  if (busy.value) return;
  if (e.key === "Escape") {
    e.preventDefault();
    void cancel();
    return;
  }
  if (e.key === "ArrowDown") {
    e.preventDefault();
    selectRow(selected.value + 1);
    return;
  }
  if (e.key === "ArrowUp") {
    e.preventDefault();
    selectRow(selected.value - 1);
    return;
  }
  if (e.key === "Enter") {
    e.preventDefault();
    const item = current.value;
    if (item) void applyItem(item);
    return;
  }
  if (e.key === "Delete") {
    e.preventDefault();
    const item = current.value;
    if (item) void deleteItem(item);
  }
}

/** 点击桌面或其他窗口导致选择器失焦时自动收起，避免面板一直悬浮 */
function onWindowBlur(): void {
  if (blurTimer !== null) window.clearTimeout(blurTimer);
  blurTimer = window.setTimeout(() => {
    blurTimer = null;
    if (busy.value || dragging) return;
    if (document.hasFocus()) return;
    void cancel();
  }, 120);
}

onMounted(async () => {
  unlistenHistory = await onPasteHistoryChanged(() => {
    void refreshHistory();
  });
  unlistenOpen = await onPasteOpen(() => {
    busy.value = false;
    errorLine.value = "";
    selected.value = 0;
    void refreshHistory();
  });
  window.addEventListener("keydown", onKeydown);
  window.addEventListener("blur", onWindowBlur);
  await refreshHistory();
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKeydown);
  window.removeEventListener("blur", onWindowBlur);
  if (blurTimer !== null) window.clearTimeout(blurTimer);
  if (unlistenOpen) unlistenOpen();
  if (unlistenHistory) unlistenHistory();
});
</script>

<template>
  <div class="paste-window">
    <header class="paste-head" title="按住拖动窗口" @mousedown="startDrag">
      <div class="head-main">
        <span class="paste-title">高级粘贴 · 中转站</span>
        <span class="count-badge">{{ history.length }} 条</span>
      </div>
      <button type="button" class="head-close" title="关闭" @click.stop="cancel">×</button>
    </header>

    <div ref="listEl" class="history-list" role="listbox" aria-label="剪贴板历史">
      <div v-if="loading && history.length === 0" class="empty-state">正在读取剪贴板记录…</div>
      <div v-else-if="history.length === 0" class="empty-state">
        还没有记录。复制文本或富文本内容后会自动出现在这里。
      </div>
      <div
        v-for="(item, i) in history"
        :key="item.id"
        :data-idx="i"
        class="history-row"
        :class="{ selected: i === selected }"
        role="option"
        :aria-selected="i === selected"
        @mouseenter="selectRow(i, false)"
        @click="applyItem(item)"
      >
        <span class="kind-badge" :class="item.sourceKind">{{ sourceText(item.sourceKind) }}</span>
        <div class="history-main">
          <div class="history-preview">{{ item.preview || "（空）" }}</div>
          <div class="history-meta">
            <span>{{ formatTime(item.createdAt) }}</span>
            <span>{{ itemCharCount(item) }} 字符</span>
            <span v-if="item.saved" class="saved-tag">已保存</span>
          </div>
        </div>
        <button
          type="button"
          class="row-btn star"
          :class="{ active: item.saved }"
          :title="item.saved ? '取消长期保存' : '长期保存（关闭软件后仍保留）'"
          @click.stop="toggleSaved(item)"
        >
          {{ item.saved ? "★" : "☆" }}
        </button>
        <button type="button" class="row-btn danger" title="删除这条记录" @click.stop="deleteItem(item)">
          ×
        </button>
      </div>
    </div>

    <div class="preview-box">
      <div class="preview-label">
        <span>预览</span>
        <span v-if="current" class="preview-meta">
          {{ current.saved ? "长期保存" : "关闭软件后清理" }} · {{ formatTime(current.createdAt) }}
        </span>
      </div>
      <div class="preview-body">
        <template v-if="current">
          <pre class="preview-text">{{ current.preview || "（空）" }}</pre>
          <div v-if="current.previewTruncated" class="preview-note">
            共 {{ itemCharCount(current) }} 字符，内容较长，完整内容可在「高级粘贴」页面查看
          </div>
        </template>
        <template v-else>暂无记录</template>
      </div>
    </div>

    <div v-if="errorLine" class="error-line">{{ errorLine }}</div>

    <footer class="paste-footer">
      <span>↑↓ 选择</span>
      <span>Enter / 点击 粘贴</span>
      <span>☆ 长期保存</span>
      <span>Delete 删除</span>
      <span>Esc 关闭</span>
    </footer>
  </div>
</template>

<style scoped>
.paste-window {
  height: 100vh;
  display: flex;
  flex-direction: column;
  background: var(--wb-panel);
  color: var(--wb-text);
  border: 1px solid var(--wb-border-strong);
  overflow: hidden;
  font-family: var(--wb-font-sans);
}
.paste-head {
  flex: none;
  height: 48px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 10px 0 16px;
  border-bottom: 1px solid var(--wb-border);
  cursor: move;
  user-select: none;
}
.head-main {
  display: flex;
  align-items: center;
  gap: 8px;
  pointer-events: none;
}
.paste-title {
  font-size: 14px;
  font-weight: 700;
}
.count-badge {
  font-size: 11px;
  color: var(--wb-text-dim);
  background: var(--wb-surface);
  border-radius: 999px;
  padding: 1px 8px;
}
.head-close {
  width: 28px;
  height: 28px;
  border: none;
  border-radius: 7px;
  background: transparent;
  color: var(--wb-text-dim);
  font-size: 18px;
  line-height: 1;
  cursor: pointer;
  flex: none;
}
.head-close:hover {
  background: var(--wb-surface);
  color: var(--wb-text);
}
.history-list {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 8px;
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.empty-state {
  margin: auto;
  padding: 24px 20px;
  text-align: center;
  font-size: 12.5px;
  color: var(--wb-text-dim);
  line-height: 1.6;
}
.history-row {
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 8px 8px 8px 10px;
  border-radius: 10px;
  border: 1px solid transparent;
  cursor: pointer;
  flex: none;
}
.history-row.selected {
  background: var(--wb-accent-soft);
  border-color: var(--wb-border);
}
.kind-badge {
  flex: none;
  min-width: 34px;
  text-align: center;
  font-size: 10.5px;
  font-weight: 700;
  padding: 2px 5px;
  border-radius: 5px;
  background: var(--wb-surface);
  color: var(--wb-text-dim);
}
.kind-badge.html {
  color: var(--wb-accent);
}
.history-main {
  flex: 1;
  min-width: 0;
}
.history-preview {
  font-size: 12.5px;
  line-height: 1.45;
  color: var(--wb-text);
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
  white-space: pre-wrap;
  word-break: break-word;
}
.history-meta {
  margin-top: 3px;
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 11px;
  color: var(--wb-text-dim);
}
.saved-tag {
  color: var(--wb-accent);
  font-weight: 600;
}
.row-btn {
  flex: none;
  width: 24px;
  height: 24px;
  border-radius: 6px;
  border: 1px solid transparent;
  background: transparent;
  color: var(--wb-text-dim);
  font-size: 14px;
  line-height: 1;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}
.row-btn:hover {
  background: var(--wb-surface);
  border-color: var(--wb-border);
  color: var(--wb-text);
}
.row-btn.star.active {
  color: #e6a23c;
}
.row-btn.danger:hover {
  color: var(--wb-danger);
}
.preview-box {
  flex: 0 0 138px;
  display: flex;
  flex-direction: column;
  margin: 2px 12px 10px;
  border: 1px solid var(--wb-border);
  border-radius: 10px;
  background: var(--wb-surface);
  overflow: hidden;
}
.preview-label {
  flex: none;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 6px 12px;
  font-size: 11px;
  font-weight: 700;
  letter-spacing: 0.4px;
  color: var(--wb-text-dim);
  border-bottom: 1px solid var(--wb-border);
}
.preview-meta {
  font-weight: 500;
  letter-spacing: 0;
}
.preview-body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 9px 12px;
  font-size: 12px;
  color: var(--wb-text-2);
}
.preview-text {
  margin: 0;
  white-space: pre-wrap;
  word-break: break-word;
  font-family: var(--wb-font-mono);
  font-size: 12px;
  line-height: 1.55;
}
.preview-note {
  margin-top: 6px;
  font-size: 11px;
  color: var(--wb-text-dim);
}
.error-line {
  flex: none;
  padding: 6px 16px;
  font-size: 12px;
  color: var(--wb-danger);
  background: var(--wb-danger-soft);
  border-top: 1px solid var(--wb-border);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.paste-footer {
  flex: none;
  height: 32px;
  display: flex;
  align-items: center;
  gap: 14px;
  padding: 0 16px;
  border-top: 1px solid var(--wb-border);
  background: var(--wb-surface);
  color: var(--wb-text-dim);
  font-size: 11.5px;
  white-space: nowrap;
  overflow: hidden;
}
</style>

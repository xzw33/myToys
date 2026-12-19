<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { NAlert, NRadioButton, NRadioGroup, NSwitch, useMessage } from "naive-ui";
import IconFiles from "~icons/ep/files";
import IconSetting from "~icons/ep/setting";
import IconMagicStick from "~icons/ep/magic-stick";
import * as api from "./api/paste";
import { onPasteHistoryChanged } from "./api/events";
import { usePasteStore } from "./stores/pasteStore";
import type { HistoryDetail, HistoryItem, JsonMode, PasteFormat, PasteSettings } from "./types/paste";
import { formatTime, itemCharCount, sourceText } from "./utils/format";

const paste = usePasteStore();
const message = useMessage();

const settings = computed<PasteSettings | null>(() => paste.settings);
const savedItems = computed(() => paste.history.filter((i) => i.saved));
const unsavedItems = computed(() => paste.history.filter((i) => !i.saved));

const groups = computed(() => [
  {
    key: "saved",
    title: "已保存（长期保留）",
    empty: "还没有长期保存的记录。在未保存列表或选择器中点击 ☆ 即可保存。",
    items: savedItems.value,
    showClear: false,
  },
  {
    key: "unsaved",
    title: "未保存（关闭软件后自动清理）",
    empty: "还没有记录。复制文本或富文本内容后会自动出现在这里。",
    items: unsavedItems.value,
    showClear: true,
  },
]);

const expandedId = ref<string | null>(null);
const detail = ref<HistoryDetail | null>(null);
const detailLoading = ref(false);
const busyId = ref<string | null>(null);

let unlistenHistory: (() => void) | null = null;

onMounted(async () => {
  try {
    await paste.loadConfig();
    await paste.loadHistory();
  } catch (e) {
    message.error(api.toApiError(e).message);
  }
  unlistenHistory = await onPasteHistoryChanged(() => {
    void reloadHistory();
  });
});

onBeforeUnmount(() => {
  if (unlistenHistory) unlistenHistory();
});

async function reloadHistory(): Promise<void> {
  try {
    await paste.loadHistory();
    if (expandedId.value) {
      if (paste.history.some((i) => i.id === expandedId.value)) {
        await loadDetail(expandedId.value, true);
      } else {
        expandedId.value = null;
        detail.value = null;
      }
    }
  } catch (e) {
    message.error(api.toApiError(e).message);
  }
}

async function patch(part: Partial<PasteSettings>): Promise<void> {
  const cur = paste.settings;
  if (!cur) return;
  await paste.updateSettings({ ...cur, ...part });
}

async function openChooser(): Promise<void> {
  try {
    await api.pasteOpenChooser();
  } catch (e) {
    message.error(api.toApiError(e).message);
  }
}

async function loadDetail(id: string, silent: boolean): Promise<void> {
  detailLoading.value = true;
  try {
    detail.value = await api.pasteHistoryDetail(id);
  } catch (e) {
    detail.value = null;
    if (!silent) message.error(api.toApiError(e).message);
    if (expandedId.value === id) {
      expandedId.value = null;
      detail.value = null;
    }
  } finally {
    detailLoading.value = false;
  }
}

async function toggleExpand(item: HistoryItem): Promise<void> {
  if (expandedId.value === item.id) {
    expandedId.value = null;
    detail.value = null;
    return;
  }
  expandedId.value = item.id;
  detail.value = null;
  await loadDetail(item.id, false);
}

async function copyItem(item: HistoryItem, format: PasteFormat | null = null): Promise<void> {
  if (busyId.value) return;
  busyId.value = item.id;
  try {
    await api.pasteHistoryCopy(item.id, format);
    const label =
      format === "plain"
        ? "纯文本"
        : format === "markdown"
          ? "Markdown"
          : format === "json"
            ? "JSON"
            : "原始内容";
    message.success(`已复制${label}到剪贴板`);
  } catch (e) {
    message.error(api.toApiError(e).message);
  } finally {
    busyId.value = null;
  }
}

async function toggleSaved(item: HistoryItem): Promise<void> {
  try {
    await paste.setSaved(item.id, !item.saved);
  } catch (e) {
    message.error(api.toApiError(e).message);
  }
}

async function deleteItem(item: HistoryItem): Promise<void> {
  try {
    await paste.deleteItem(item.id);
    if (expandedId.value === item.id) {
      expandedId.value = null;
      detail.value = null;
    }
  } catch (e) {
    message.error(api.toApiError(e).message);
  }
}

async function clearUnsaved(): Promise<void> {
  try {
    const removed = await paste.clearUnsaved();
    if (detail.value && !detail.value.item.saved) {
      expandedId.value = null;
      detail.value = null;
    }
    message.success(removed > 0 ? `已清理 ${removed} 条未保存记录` : "没有未保存记录");
  } catch (e) {
    message.error(api.toApiError(e).message);
  }
}
</script>

<template>
  <div class="page">
    <header class="page-head">
      <div class="page-head-main">
        <div class="page-icon"><IconFiles /></div>
        <div>
          <h1 class="page-title">高级粘贴</h1>
          <p class="page-desc">
            剪贴板中转站：自动记录复制的文本与 HTML，随时选择或回看；标记「存起来」的记录长期保留，未保存的内容在软件关闭时自动清理。
          </p>
        </div>
      </div>
      <button type="button" class="ghost-btn" @click="openChooser">打开中转站</button>
    </header>

    <div class="page-scroll">
      <div class="page-inner">
        <n-alert v-if="paste.resetNotice" type="warning" closable @close="paste.resetNotice = null">
          高级粘贴配置无法读取，已使用默认配置。原文件已另存为：{{ paste.resetNotice.backupPath }}
        </n-alert>

        <section v-for="g in groups" :key="g.key" class="card">
          <h2 class="card-title">
            <IconMagicStick v-if="g.key === 'saved'" />
            <IconFiles v-else />
            {{ g.title }}
            <span class="count-pill">{{ g.items.length }}</span>
            <button
              v-if="g.showClear && g.items.length > 0"
              type="button"
              class="card-action"
              @click="clearUnsaved"
            >
              清空未保存
            </button>
          </h2>
          <div v-if="g.items.length === 0" class="empty-line">{{ g.empty }}</div>
          <div v-for="item in g.items" :key="item.id" class="entry">
            <div class="entry-head">
              <div class="entry-main" @click="toggleExpand(item)">
                <span class="kind-badge" :class="item.sourceKind">{{ sourceText(item.sourceKind) }}</span>
                <div class="entry-text">
                  <div class="entry-preview">{{ item.preview || "（空）" }}</div>
                  <div class="entry-meta">
                    <span>{{ formatTime(item.createdAt) }}</span>
                    <span>{{ itemCharCount(item) }} 字符</span>
                    <span v-if="item.saved" class="saved-tag">已保存</span>
                  </div>
                </div>
              </div>
              <div class="entry-actions">
                <button
                  type="button"
                  class="act-btn primary"
                  :disabled="busyId === item.id"
                  @click="copyItem(item)"
                >
                  复制
                </button>
                <button type="button" class="act-btn" @click="toggleSaved(item)">
                  {{ item.saved ? "取消保存" : "存起来" }}
                </button>
                <button type="button" class="act-btn" @click="toggleExpand(item)">
                  {{ expandedId === item.id ? "收起" : "查看" }}
                </button>
                <button type="button" class="act-btn danger" @click="deleteItem(item)">删除</button>
              </div>
            </div>
            <div v-if="expandedId === item.id" class="entry-detail">
              <div v-if="detailLoading" class="detail-hint">正在加载…</div>
              <template v-else-if="detail && detail.item.id === item.id">
                <pre class="detail-text">{{ detail.text ?? "（仅包含 HTML 内容，复制时会自动提取文本）" }}</pre>
                <div class="detail-actions">
                  <span class="detail-label">转换并复制：</span>
                  <button type="button" class="chip" :disabled="busyId === item.id" @click="copyItem(item, 'plain')">
                    纯文本
                  </button>
                  <button type="button" class="chip" :disabled="busyId === item.id" @click="copyItem(item, 'markdown')">
                    Markdown
                  </button>
                  <button type="button" class="chip" :disabled="busyId === item.id" @click="copyItem(item, 'json')">
                    JSON
                  </button>
                </div>
              </template>
              <div v-else class="detail-hint">无法读取该记录的详情</div>
            </div>
          </div>
        </section>

        <section v-if="settings" class="card">
          <h2 class="card-title"><IconSetting /> 粘贴与转换行为</h2>
          <div class="row">
            <div class="row-text">
              <div class="row-label">粘贴后自动 Ctrl+V</div>
              <div class="row-desc">在中转站选择记录后，自动粘贴到打开面板前的窗口；关闭时只写入剪贴板，由你手动粘贴</div>
            </div>
            <n-switch
              :value="settings.autoPaste"
              :focusable="false"
              @update:value="(v: boolean) => patch({ autoPaste: v })"
            />
          </div>
          <div class="row">
            <div class="row-text">
              <div class="row-label">JSON 输出格式</div>
              <div class="row-desc">对记录使用「复制为 JSON」时采用的缩进或压缩方式</div>
            </div>
            <n-radio-group
              :value="settings.jsonMode"
              size="small"
              @update:value="(v: JsonMode) => patch({ jsonMode: v })"
            >
              <n-radio-button value="pretty2">2 空格缩进</n-radio-button>
              <n-radio-button value="pretty4">4 空格缩进</n-radio-button>
              <n-radio-button value="minify">压缩</n-radio-button>
            </n-radio-group>
          </div>
          <div class="row">
            <div class="row-text">
              <div class="row-label">转换时去除行尾空白</div>
              <div class="row-desc">纯文本 / Markdown / JSON 转换结果去掉每行末尾多余空格</div>
            </div>
            <n-switch
              :value="settings.trimTrailingSpaces"
              :focusable="false"
              @update:value="(v: boolean) => patch({ trimTrailingSpaces: v })"
            />
          </div>
          <div class="row">
            <div class="row-text">
              <div class="row-label">转换时去除零宽字符</div>
              <div class="row-desc">清理网页复制内容中看不见的零宽字符</div>
            </div>
            <n-switch
              :value="settings.stripZeroWidth"
              :focusable="false"
              @update:value="(v: boolean) => patch({ stripZeroWidth: v })"
            />
          </div>
        </section>
      </div>
    </div>
  </div>
</template>

<style scoped>
.page {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  width: 100%;
  max-width: 1240px;
  margin: 0 auto;
}
.page-head {
  flex: none;
  padding: 28px 36px 16px;
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
}
.page-head-main {
  display: flex;
  align-items: flex-start;
  gap: 14px;
  min-width: 0;
}
.page-icon {
  width: 42px;
  height: 42px;
  border-radius: 11px;
  background: var(--wb-accent-soft);
  color: var(--wb-accent);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 21px;
  flex: none;
}
.page-title {
  margin: 0;
  font-size: 24px;
  line-height: 1.25;
  font-weight: 700;
  letter-spacing: -0.3px;
}
.page-desc {
  margin: 4px 0 0;
  font-size: 13px;
  color: var(--wb-text-dim);
  line-height: 1.55;
}
.ghost-btn {
  height: 34px;
  padding: 0 14px;
  border: 1px solid var(--wb-border);
  border-radius: 9px;
  background: var(--wb-panel);
  color: var(--wb-text-2);
  font-family: inherit;
  font-size: 12.5px;
  font-weight: 600;
  cursor: pointer;
  flex: none;
  box-shadow: var(--wb-shadow-xs);
}
.ghost-btn:hover {
  border-color: var(--wb-border-strong);
  color: var(--wb-text);
}
.page-scroll {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 0 36px 32px;
}
.page-inner {
  max-width: 860px;
  margin: 0 auto;
  display: flex;
  flex-direction: column;
  gap: 16px;
}
.card {
  background: var(--wb-panel);
  border: 1px solid var(--wb-border);
  border-radius: 14px;
  padding: 6px 20px 10px;
  box-shadow: var(--wb-shadow-xs);
}
.card-title {
  display: flex;
  align-items: center;
  gap: 7px;
  margin: 14px 0 8px;
  font-size: 13px;
  font-weight: 700;
  color: var(--wb-text-2);
}
.card-title svg {
  color: var(--wb-text-dim);
  font-size: 14px;
}
.count-pill {
  font-size: 11px;
  font-weight: 600;
  color: var(--wb-text-dim);
  background: var(--wb-surface);
  border-radius: 999px;
  padding: 1px 7px;
}
.card-action {
  margin-left: auto;
  height: 24px;
  padding: 0 9px;
  border-radius: 7px;
  border: 1px solid var(--wb-border);
  background: var(--wb-surface);
  color: var(--wb-text-2);
  font-family: inherit;
  font-size: 11.5px;
  font-weight: 600;
  cursor: pointer;
}
.card-action:hover {
  border-color: var(--wb-border-strong);
  color: var(--wb-text);
}
.empty-line {
  padding: 14px 4px 18px;
  font-size: 12.5px;
  color: var(--wb-text-dim);
  border-top: 1px solid var(--wb-border);
  line-height: 1.6;
}
.entry {
  border-top: 1px solid var(--wb-border);
  padding: 10px 4px;
}
.entry-head {
  display: flex;
  align-items: center;
  gap: 14px;
}
.entry-main {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: flex-start;
  gap: 10px;
  cursor: pointer;
}
.kind-badge {
  flex: none;
  min-width: 36px;
  text-align: center;
  font-size: 10.5px;
  font-weight: 700;
  padding: 2px 5px;
  border-radius: 5px;
  background: var(--wb-surface);
  color: var(--wb-text-dim);
  margin-top: 1px;
}
.kind-badge.html {
  color: var(--wb-accent);
}
.entry-text {
  flex: 1;
  min-width: 0;
}
.entry-preview {
  font-size: 13px;
  line-height: 1.5;
  color: var(--wb-text);
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
  white-space: pre-wrap;
  word-break: break-word;
}
.entry-meta {
  margin-top: 4px;
  display: flex;
  align-items: center;
  gap: 10px;
  font-size: 11.5px;
  color: var(--wb-text-dim);
}
.saved-tag {
  color: var(--wb-accent);
  font-weight: 600;
}
.entry-actions {
  flex: none;
  display: flex;
  align-items: center;
  gap: 5px;
  flex-wrap: wrap;
  justify-content: flex-end;
  max-width: 250px;
}
.act-btn {
  height: 26px;
  padding: 0 9px;
  border-radius: 7px;
  border: 1px solid var(--wb-border);
  background: var(--wb-panel);
  color: var(--wb-text-2);
  font-family: inherit;
  font-size: 11.5px;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
}
.act-btn:hover:not(:disabled) {
  border-color: var(--wb-border-strong);
  color: var(--wb-text);
}
.act-btn.primary {
  background: var(--wb-accent);
  border-color: var(--wb-accent);
  color: #fff;
}
.act-btn.primary:hover:not(:disabled) {
  color: #fff;
  opacity: 0.9;
}
.act-btn.danger:hover:not(:disabled) {
  color: var(--wb-danger);
  border-color: var(--wb-danger);
}
.act-btn:disabled {
  opacity: 0.55;
  cursor: default;
}
.entry-detail {
  margin: 8px 0 2px 46px;
  padding: 10px 12px;
  border: 1px solid var(--wb-border);
  border-radius: 10px;
  background: var(--wb-surface);
}
.detail-hint {
  font-size: 12px;
  color: var(--wb-text-dim);
}
.detail-text {
  margin: 0;
  max-height: 240px;
  overflow: auto;
  white-space: pre-wrap;
  word-break: break-word;
  font-family: var(--wb-font-mono);
  font-size: 12px;
  line-height: 1.55;
  color: var(--wb-text-2);
}
.detail-actions {
  margin-top: 10px;
  padding-top: 9px;
  border-top: 1px solid var(--wb-border);
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}
.detail-label {
  font-size: 11.5px;
  color: var(--wb-text-dim);
  margin-right: 2px;
}
.chip {
  height: 25px;
  padding: 0 9px;
  border-radius: 7px;
  border: 1px solid var(--wb-border);
  background: var(--wb-panel);
  color: var(--wb-text-2);
  font-family: inherit;
  font-size: 11.5px;
  font-weight: 600;
  cursor: pointer;
}
.chip:hover:not(:disabled) {
  border-color: var(--wb-accent);
  color: var(--wb-text);
}
.chip:disabled {
  opacity: 0.55;
  cursor: default;
}
.row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 24px;
  padding: 14px 4px;
  border-top: 1px solid var(--wb-border);
}
.card-title + .row {
  border-top: none;
}
.row-text {
  min-width: 0;
  flex: 1;
}
.row-label {
  font-size: 13.5px;
  font-weight: 600;
}
.row-desc {
  margin-top: 3px;
  font-size: 12px;
  color: var(--wb-text-dim);
  line-height: 1.5;
}
</style>

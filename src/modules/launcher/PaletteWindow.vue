<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import * as api from "./api/launcher";
import { onLauncherIndexStatus, onLauncherShown } from "./api/events";
import { useLauncherStore } from "./stores/launcherStore";
import type { SearchResult } from "./types/launcher";

const store = useLauncherStore();
const settings = computed(() => store.settings);

const query = ref("");
const results = ref<SearchResult[]>([]);
const selected = ref(0);
const errorLine = ref("");
const composing = ref(false);
const inputRef = ref<HTMLInputElement | null>(null);
const listRef = ref<HTMLElement | null>(null);

let requestSeq = 0;
let queryTimer: number | null = null;
let hideTimer: number | null = null;
let unlistenShown: (() => void) | null = null;
let unlistenStatus: (() => void) | null = null;

function glyph(kind: SearchResult["kind"]): string {
  switch (kind) {
    case "app":
      return "▣";
    case "file":
      return "▤";
    case "command":
      return "⌘";
    case "moduleAction":
      return "▶";
    case "web":
      return "◐";
    case "url":
      return "↗";
    case "calc":
      return "=";
    default:
      return "•";
  }
}

async function runQuery(keepSelection = false): Promise<void> {
  const mySeq = ++requestSeq;
  const q = query.value;
  try {
    const res = await api.launcherQuery(q, mySeq);
    if (mySeq !== requestSeq) return;
    results.value = res;
    errorLine.value = "";
    if (keepSelection) {
      selected.value = Math.min(selected.value, Math.max(0, res.length - 1));
    } else {
      selected.value = 0;
    }
  } catch (e) {
    if (mySeq !== requestSeq) return;
    const err = api.toApiError(e);
    errorLine.value = err.message;
    results.value = [];
  }
}

function scheduleQuery(keepSelection = false): void {
  if (queryTimer !== null) window.clearTimeout(queryTimer);
  queryTimer = window.setTimeout(() => {
    queryTimer = null;
    void runQuery(keepSelection);
  }, 60);
}

watch(query, () => scheduleQuery(false));

function scrollSelectedIntoView(): void {
  void nextTick(() => {
    const el = listRef.value?.querySelector(".result.selected");
    if (el instanceof HTMLElement) el.scrollIntoView({ block: "nearest" });
  });
}

function moveSelection(delta: number): void {
  const n = results.value.length;
  if (n === 0) return;
  selected.value = (selected.value + delta + n) % n;
  scrollSelectedIntoView();
}

async function execute(target?: SearchResult): Promise<void> {
  const item = target ?? results.value[selected.value];
  if (!item) return;
  errorLine.value = "";
  try {
    await api.launcherExecute(item);
  } catch (e) {
    const err = api.toApiError(e);
    errorLine.value = err.detail ? `${err.message}：${err.detail}` : err.message;
  }
}

function resetPanel(): void {
  query.value = "";
  results.value = [];
  selected.value = 0;
  errorLine.value = "";
  void store.refreshStatus();
  void runQuery();
  void nextTick(() => inputRef.value?.focus());
}

function onKeydown(e: KeyboardEvent): void {
  if (e.isComposing || composing.value) return;
  if (e.key === "ArrowDown") {
    e.preventDefault();
    moveSelection(1);
  } else if (e.key === "ArrowUp") {
    e.preventDefault();
    moveSelection(-1);
  } else if (e.key === "Enter") {
    e.preventDefault();
    void execute();
  } else if (e.key === "Escape") {
    e.preventDefault();
    void api.launcherHide().catch(() => {});
  }
}

function onCompositionStart(): void {
  composing.value = true;
}

function onCompositionEnd(): void {
  composing.value = false;
  scheduleQuery(false);
}

function onWindowBlur(): void {
  if (hideTimer !== null) window.clearTimeout(hideTimer);
  hideTimer = window.setTimeout(() => {
    hideTimer = null;
    if (!settings.value?.hideOnBlur) return;
    if (document.hasFocus()) return;
    void api.launcherHide().catch(() => {});
  }, 80);
}

const footerStatus = computed(() => {
  const st = store.indexStatus;
  if (st.filesBuilding) return "索引构建中…";
  if (!st.appsReady) return "正在加载应用…";
  return `应用就绪 · 文件 ${st.filesIndexed}`;
});

onMounted(async () => {
  try {
    await store.loadConfig();
  } catch {
    // 配置读取失败时仍允许使用内置默认行为
  }
  unlistenShown = await onLauncherShown(() => resetPanel());
  unlistenStatus = await onLauncherIndexStatus((s) => {
    store.indexStatus = s;
  });
  window.addEventListener("blur", onWindowBlur);
  resetPanel();
});

onBeforeUnmount(() => {
  if (queryTimer !== null) window.clearTimeout(queryTimer);
  if (hideTimer !== null) window.clearTimeout(hideTimer);
  window.removeEventListener("blur", onWindowBlur);
  if (unlistenShown) unlistenShown();
  if (unlistenStatus) unlistenStatus();
});
</script>

<template>
  <div class="palette">
    <div class="search-row">
      <span class="search-mark">⌕</span>
      <input
        ref="inputRef"
        v-model="query"
        class="search-input"
        type="text"
        spellcheck="false"
        autocomplete="off"
        placeholder="搜索应用、文件、命令，> 命令  = 计算  ? 网页"
        @keydown="onKeydown"
        @compositionstart="onCompositionStart"
        @compositionend="onCompositionEnd"
      />
    </div>

    <div ref="listRef" class="results" role="listbox">
      <div v-if="results.length === 0" class="empty">
        {{ query.trim() ? "没有找到结果" : "输入关键词开始搜索" }}
      </div>
      <div
        v-for="(r, i) in results"
        :key="r.id + '-' + i"
        class="result"
        :class="{ selected: i === selected }"
        role="option"
        :aria-selected="i === selected"
        @mouseenter="selected = i"
        @click="execute(r)"
      >
        <span class="result-icon" :class="'k-' + r.kind">{{ glyph(r.kind) }}</span>
        <div class="result-text">
          <div class="result-title">{{ r.title }}</div>
          <div class="result-sub">{{ r.subtitle }}</div>
        </div>
        <span v-if="r.kind === 'moduleAction'" class="kind-badge">动作</span>
        <span v-else-if="r.kind === 'command'" class="kind-badge">命令</span>
      </div>
    </div>

    <div v-if="errorLine" class="error-line">{{ errorLine }}</div>

    <footer class="palette-footer">
      <span>↑↓ 选择</span>
      <span>Enter 打开</span>
      <span>Esc 关闭</span>
      <span class="footer-right">{{ footerStatus }}</span>
    </footer>
  </div>
</template>

<style scoped>
.palette {
  height: 100vh;
  display: flex;
  flex-direction: column;
  background: var(--wb-panel);
  color: var(--wb-text);
  border: 1px solid var(--wb-border-strong);
  overflow: hidden;
  font-family: var(--wb-font-sans);
}
.search-row {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 14px 18px;
  border-bottom: 1px solid var(--wb-border);
  flex: none;
}
.search-mark {
  font-size: 20px;
  color: var(--wb-accent);
  flex: none;
  line-height: 1;
}
.search-input {
  flex: 1;
  min-width: 0;
  height: 32px;
  border: none;
  outline: none;
  background: transparent;
  color: var(--wb-text);
  font-family: inherit;
  font-size: 16px;
}
.search-input::placeholder {
  color: var(--wb-text-dim);
  font-size: 13.5px;
}
.results {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 8px;
}
.empty {
  padding: 36px 16px;
  text-align: center;
  font-size: 12.5px;
  color: var(--wb-text-dim);
}
.result {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 9px 10px;
  border-radius: 10px;
  cursor: pointer;
  border: 1px solid transparent;
}
.result.selected {
  background: var(--wb-accent-soft);
  border-color: var(--wb-border);
}
.result-icon {
  width: 30px;
  height: 30px;
  border-radius: 8px;
  background: var(--wb-surface);
  color: var(--wb-text-2);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 14px;
  font-weight: 700;
  flex: none;
}
.result.selected .result-icon {
  background: var(--wb-accent);
  color: #fff;
}
.result-text {
  flex: 1;
  min-width: 0;
}
.result-title {
  font-size: 13.5px;
  font-weight: 600;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.result-sub {
  margin-top: 2px;
  font-size: 11.5px;
  color: var(--wb-text-dim);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.kind-badge {
  font-size: 10.5px;
  font-weight: 600;
  color: var(--wb-text-dim);
  background: var(--wb-surface);
  border-radius: 999px;
  padding: 1px 7px;
  flex: none;
}
.error-line {
  flex: none;
  padding: 7px 16px;
  font-size: 12px;
  color: var(--wb-danger);
  background: var(--wb-danger-soft);
  border-top: 1px solid var(--wb-border);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.palette-footer {
  flex: none;
  height: 34px;
  display: flex;
  align-items: center;
  gap: 14px;
  padding: 0 16px;
  border-top: 1px solid var(--wb-border);
  background: var(--wb-surface);
  color: var(--wb-text-dim);
  font-size: 11.5px;
}
.footer-right {
  margin-left: auto;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
</style>

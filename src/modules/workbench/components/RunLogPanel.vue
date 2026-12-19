<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import IconArrowDown from "~icons/ep/arrow-down";
import { useRuntimeStore } from "../stores/runtimeStore";

const rt = useRuntimeStore();
const bodyRef = ref<HTMLElement | null>(null);

const summaryChips = computed(() => {
  const s = rt.summary;
  if (!s) return [];
  return [
    { key: "ok", label: "成功", value: s.succeeded, cls: "ok" },
    { key: "skip", label: "跳过", value: s.skipped, cls: "skip" },
    { key: "fail", label: "失败", value: s.failed, cls: "fail" },
    { key: "cancel", label: "取消", value: s.cancelled, cls: "cancel" },
  ];
});

const statusLabel: Record<string, string> = {
  pending: "就绪",
  waiting: "等待",
  running: "执行中",
  success: "成功",
  focused: "已聚焦",
  skipped: "跳过",
  failed: "失败",
  cancelled: "已取消",
  run: "完成",
};

function fmtTime(ts: number): string {
  const d = new Date(ts);
  const p = (n: number) => String(n).padStart(2, "0");
  return `${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`;
}

function fmtElapsed(ms?: number | null): string {
  if (ms === undefined || ms === null) return "";
  if (ms < 1000) return `${ms}ms`;
  return `${(ms / 1000).toFixed(1)}s`;
}

async function scrollToBottom() {
  await nextTick();
  if (bodyRef.value) bodyRef.value.scrollTop = bodyRef.value.scrollHeight;
}

watch(() => rt.logs.length, scrollToBottom);
watch(() => rt.logPanelOpen, scrollToBottom);
</script>

<template>
  <section class="log-panel" :class="{ collapsed: !rt.logPanelOpen }">
    <header class="log-header" @click="rt.logPanelOpen = !rt.logPanelOpen">
      <div class="log-head-left">
        <span class="log-live" :class="{ on: rt.running }" />
        <span class="log-title">执行日志</span>
        <div v-if="summaryChips.length" class="log-chips">
          <span v-for="c in summaryChips" :key="c.key" class="log-chip" :class="c.cls">
            {{ c.label }} {{ c.value }}
          </span>
        </div>
        <span v-else-if="rt.logs.length === 0" class="log-hint">运行工作区后在这里查看逐条状态</span>
      </div>
      <span class="log-toggle" :class="{ open: rt.logPanelOpen }"><IconArrowDown /></span>
    </header>
    <div v-show="rt.logPanelOpen" ref="bodyRef" class="log-body">
      <div v-if="rt.logs.length === 0" class="log-empty">尚无执行记录</div>
      <div
        v-for="entry in rt.logs"
        :key="entry.seq"
        class="log-line"
        :class="entry.status"
        :title="entry.message ?? ''"
      >
        <span class="log-dot" />
        <span class="log-time">{{ fmtTime(entry.ts) }}</span>
        <span class="log-name">{{ entry.actionName }}</span>
        <span class="log-status">{{ statusLabel[entry.status] ?? entry.status }}</span>
        <span class="log-elapsed">{{ fmtElapsed(entry.elapsedMs) }}</span>
        <span v-if="entry.message" class="log-message">{{ entry.message }}</span>
      </div>
    </div>
  </section>
</template>

<style scoped>
.log-panel {
  display: flex;
  flex-direction: column;
  border-top: 1px solid var(--wb-border);
  background: var(--wb-panel);
  height: var(--wb-log-height);
  flex: none;
  position: relative;
  z-index: 3;
}
.log-panel.collapsed {
  height: 42px;
}
.log-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  height: 42px;
  padding: 0 24px;
  cursor: pointer;
  user-select: none;
  flex: none;
}
.log-head-left {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}
.log-live {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--wb-text-dim);
  opacity: 0.4;
  flex: none;
}
.log-live.on {
  background: var(--wb-accent);
  opacity: 1;
  animation: wb-breathe 1.3s ease-in-out infinite;
}
.log-title {
  font-size: 12px;
  font-weight: 700;
  color: var(--wb-text-dim);
  letter-spacing: 0.5px;
  flex: none;
}
.log-chips {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  overflow: hidden;
}
.log-chip {
  display: inline-flex;
  align-items: center;
  height: 22px;
  padding: 0 8px;
  border-radius: 999px;
  font-size: 11px;
  font-weight: 600;
  background: var(--wb-surface);
  color: var(--wb-text-dim);
  white-space: nowrap;
}
.log-chip.ok {
  background: var(--wb-success-soft);
  color: var(--wb-success);
}
.log-chip.fail {
  background: var(--wb-danger-soft);
  color: var(--wb-danger);
}
.log-chip.cancel {
  background: var(--wb-warn-soft);
  color: var(--wb-warn);
}
.log-hint {
  font-size: 11.5px;
  color: var(--wb-text-dim);
  opacity: 0.8;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.log-toggle {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 26px;
  height: 26px;
  border-radius: 8px;
  color: var(--wb-text-dim);
  font-size: 14px;
  transition: transform 0.18s ease, background 0.15s ease;
  flex: none;
}
.log-header:hover .log-toggle {
  background: var(--wb-surface);
  color: var(--wb-text);
}
.log-toggle.open {
  transform: rotate(180deg);
}
.log-body {
  flex: 1;
  overflow-y: auto;
  padding: 6px 18px 12px;
  background: var(--wb-surface);
  border-top: 1px solid var(--wb-border);
  font-size: 12px;
  line-height: 1.7;
  min-height: 0;
}
.log-empty {
  color: var(--wb-text-dim);
  padding: 12px 10px;
  font-size: 12px;
}
.log-line {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 3px 10px;
  border-radius: 7px;
  white-space: nowrap;
  overflow: hidden;
}
.log-line:hover {
  background: var(--wb-panel);
}
.log-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  flex: none;
  background: var(--wb-text-dim);
  opacity: 0.6;
}
.log-line.success .log-dot,
.log-line.focused .log-dot {
  background: var(--wb-success);
  opacity: 1;
}
.log-line.failed .log-dot {
  background: var(--wb-danger);
  opacity: 1;
}
.log-line.running .log-dot,
.log-line.run .log-dot {
  background: var(--wb-accent);
  opacity: 1;
}
.log-line.waiting .log-dot {
  background: var(--wb-warn);
  opacity: 1;
}
.log-time {
  color: var(--wb-text-dim);
  font-family: var(--wb-font-mono);
  font-size: 11.5px;
  flex: none;
}
.log-name {
  font-weight: 600;
  color: var(--wb-text-2);
  max-width: 220px;
  overflow: hidden;
  text-overflow: ellipsis;
  flex: none;
}
.log-status {
  font-weight: 600;
  width: 46px;
  flex: none;
  color: var(--wb-text-dim);
}
.log-line.success .log-status,
.log-line.focused .log-status {
  color: var(--wb-success);
}
.log-line.failed .log-status {
  color: var(--wb-danger);
}
.log-line.running .log-status,
.log-line.run .log-status {
  color: var(--wb-accent);
}
.log-line.waiting .log-status {
  color: var(--wb-warn);
}
.log-elapsed {
  width: 50px;
  text-align: right;
  font-family: var(--wb-font-mono);
  font-size: 11.5px;
  color: var(--wb-text-dim);
  flex: none;
}
.log-message {
  color: var(--wb-text-dim);
  overflow: hidden;
  text-overflow: ellipsis;
  flex: 1;
  min-width: 0;
}
</style>

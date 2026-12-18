<script setup lang="ts">
import { computed } from "vue";
import IconSetting from "~icons/ep/setting";
import IconPlay from "~icons/ep/video-play";
import IconStop from "~icons/ep/video-pause";
import Keycaps from "./Keycaps.vue";
import { useWorkspaceStore } from "../stores/workspaceStore";
import { useRuntimeStore } from "../stores/runtimeStore";
import { hexToRgba } from "../utils/color";

const emit = defineEmits<{ (e: "open-settings"): void }>();
const ws = useWorkspaceStore();
const rt = useRuntimeStore();

const current = computed(() => ws.currentWorkspace);
const totalCount = computed(() => current.value?.actions.length ?? 0);
const enabledCount = computed(() => current.value?.actions.filter((a) => a.enabled).length ?? 0);
const badgeStyle = computed(() => {
  const c = current.value?.color;
  const bg = hexToRgba(c, 0.16);
  if (bg && c) return { background: bg, color: c };
  return undefined;
});

async function onRunClick() {
  if (rt.running) {
    await rt.cancelRun();
    return;
  }
  if (!ws.currentWorkspaceId) return;
  await rt.runWorkspace(ws.currentWorkspaceId);
}
</script>

<template>
  <header class="toolbar">
    <div class="toolbar-main">
      <div v-if="current" class="ws-badge" :style="badgeStyle">{{ current.icon || "📁" }}</div>
      <div class="toolbar-titles">
        <div class="toolbar-name">{{ current ? current.name : "工作台" }}</div>
        <div class="toolbar-meta">
          <template v-if="current">
            <span>{{ enabledCount }}/{{ totalCount }} 个动作已启用</span>
            <template v-if="current.hotkey">
              <span class="dot-sep">·</span>
              <Keycaps :hotkey="current.hotkey" size="sm" />
            </template>
          </template>
          <span v-else>选择或新建一个工作区开始编排</span>
        </div>
      </div>
    </div>

    <div class="toolbar-actions">
      <span v-if="rt.running" class="running-pill">
        <span class="running-dot" />
        运行中
      </span>
      <button class="ghost-btn" title="设置" @click="emit('open-settings')">
        <IconSetting />
        <span>设置</span>
      </button>
      <button v-if="rt.running" class="run-btn stop" @click="onRunClick">
        <IconStop />
        <span>停止</span>
      </button>
      <button v-else class="run-btn" :disabled="!current" @click="onRunClick">
        <IconPlay />
        <span>运行</span>
      </button>
    </div>
  </header>
</template>

<style scoped>
.toolbar {
  height: var(--wb-topbar-height);
  flex: none;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 0 24px;
  background: var(--wb-panel-translucent);
  backdrop-filter: blur(14px);
  border-bottom: 1px solid var(--wb-border);
  position: relative;
  z-index: 4;
}
.toolbar-main {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
}
.ws-badge {
  width: 40px;
  height: 40px;
  border-radius: 12px;
  background: var(--wb-accent-soft);
  color: var(--wb-accent);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 21px;
  line-height: 1;
  flex: none;
}
.toolbar-titles {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 3px;
}
.toolbar-name {
  font-size: 16.5px;
  font-weight: 700;
  letter-spacing: -0.2px;
  line-height: 1.2;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.toolbar-meta {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: var(--wb-text-dim);
  white-space: nowrap;
  overflow: hidden;
  min-width: 0;
}
.dot-sep {
  opacity: 0.6;
}
.toolbar-actions {
  display: flex;
  align-items: center;
  gap: 10px;
  flex: none;
}
.ghost-btn {
  height: 36px;
  padding: 0 13px;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  border-radius: 10px;
  border: 1px solid var(--wb-border);
  background: var(--wb-panel);
  color: var(--wb-text-2);
  font-size: 13px;
  font-weight: 600;
  font-family: inherit;
  cursor: pointer;
  box-shadow: var(--wb-shadow-xs);
  transition: all 0.15s ease;
}
.ghost-btn:hover {
  color: var(--wb-text);
  border-color: var(--wb-border-strong);
  background: var(--wb-surface);
}
.ghost-btn svg {
  font-size: 15px;
}
.run-btn {
  height: 36px;
  padding: 0 18px;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  border-radius: 10px;
  border: none;
  background: var(--wb-gradient-primary);
  color: #fff;
  font-size: 13px;
  font-weight: 700;
  font-family: inherit;
  cursor: pointer;
  box-shadow: 0 8px 18px -8px var(--wb-accent-glow);
  transition: filter 0.15s ease, transform 0.1s ease, opacity 0.15s ease, background 0.15s ease;
}
.run-btn:hover {
  filter: brightness(1.07);
}
.run-btn:active {
  transform: translateY(1px);
}
.run-btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
  box-shadow: none;
  filter: none;
}
.run-btn svg {
  font-size: 15px;
}
.run-btn.stop {
  background: var(--wb-panel);
  color: var(--wb-danger);
  border: 1px solid var(--wb-danger-border);
  box-shadow: none;
}
.run-btn.stop:hover {
  background: var(--wb-danger-soft);
  filter: none;
}
.running-pill {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  height: 28px;
  padding: 0 11px;
  border-radius: 999px;
  background: var(--wb-accent-softer);
  color: var(--wb-accent);
  font-size: 12px;
  font-weight: 600;
}
.running-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--wb-accent);
  animation: wb-breathe 1.4s ease-in-out infinite;
}
</style>

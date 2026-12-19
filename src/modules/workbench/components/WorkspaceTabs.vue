<script setup lang="ts">
import { NDropdown, useDialog, useMessage } from "naive-ui";
import IconPlus from "~icons/ep/plus";
import IconMoreFilled from "~icons/ep/more-filled";
import IconWarningFilled from "~icons/ep/warning-filled";
import Keycaps from "../../../components/Keycaps.vue";
import { useWorkspaceStore } from "../stores/workspaceStore";
import { useAppStore } from "../../../stores/appStore";
import { hexToRgba } from "../../../utils/color";
import type { Workspace } from "../types/workspace";

const emit = defineEmits<{ (e: "edit", ws: Workspace): void }>();
const ws = useWorkspaceStore();
const appStore = useAppStore();
const dialog = useDialog();
const message = useMessage();

const options = [
  { label: "编辑", key: "edit" },
  { label: "复制", key: "duplicate" },
  { type: "divider", key: "d1" },
  { label: "删除", key: "delete" },
];

async function onMenu(key: string, target: Workspace) {
  if (key === "edit") {
    emit("edit", target);
  } else if (key === "duplicate") {
    try {
      await ws.duplicateWorkspace(target.id);
    } catch {
      // 错误已在 store 中提示
    }
  } else if (key === "delete") {
    confirmDelete(target);
  }
}

function confirmDelete(target: Workspace) {
  dialog.warning({
    title: "删除工作区",
    content:
      `确定删除「${target.name}」吗？其中的 ${target.actions.length} 个动作会一并删除。` +
      (ws.currentWorkspaceId === target.id ? "正在进行的运行会继续，直到结束。" : ""),
    positiveText: "删除",
    negativeText: "取消",
    onPositiveClick: async () => {
      try {
        await ws.deleteWorkspace(target.id);
        message.success("已删除工作区");
      } catch {
        // 错误已在 store 中提示
      }
    },
  });
}

async function createNew() {
  try {
    const created = await ws.createWorkspace(`工作区 ${ws.workspaces.length + 1}`);
    emit("edit", created);
  } catch {
    // 错误已在 store 中提示
  }
}

function iconOf(w: Workspace): string {
  return w.icon || "📁";
}

function iconStyle(w: Workspace): Record<string, string> {
  const bg = hexToRgba(w.color, 0.16);
  if (bg && w.color) return { background: bg, color: w.color };
  return { background: "var(--wb-accent-soft)", color: "var(--wb-accent)" };
}

function hasHotkeyError(w: Workspace): boolean {
  return appStore.hotkeyErrorsForWorkspace(w.id).length > 0;
}
</script>

<template>
  <div class="tabs" role="tablist" aria-label="工作区">
    <div
      v-for="w in ws.workspaces"
      :key="w.id"
      class="ws-tab"
      :class="{ active: w.id === ws.currentWorkspaceId }"
      role="tab"
      :aria-selected="w.id === ws.currentWorkspaceId"
      :title="w.name"
      :data-workspace="w.id"
      @click="ws.selectWorkspace(w.id)"
    >
      <span class="ws-tab-icon" :style="iconStyle(w)">{{ iconOf(w) }}</span>
      <span class="ws-tab-name">{{ w.name }}</span>
      <span v-if="w.hotkey" class="ws-tab-hotkey"><Keycaps :hotkey="w.hotkey" size="sm" /></span>
      <span v-if="hasHotkeyError(w)" class="ws-tab-warn" title="快捷键存在问题"><IconWarningFilled /></span>
      <n-dropdown trigger="click" placement="bottom-start" :options="options" @select="(k: string | number) => onMenu(String(k), w)">
        <button class="tab-more" title="更多操作" @click.stop><IconMoreFilled /></button>
      </n-dropdown>
    </div>

    <button type="button" class="add-tab" title="新建工作区" @click="createNew">
      <IconPlus />
      <span>新建工作区</span>
    </button>
  </div>
</template>

<style scoped>
.tabs {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  min-width: 0;
}
.ws-tab {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  height: 38px;
  max-width: 240px;
  padding: 0 4px 0 5px;
  border: 1px solid transparent;
  border-radius: 10px;
  background: transparent;
  color: var(--wb-text-2);
  cursor: pointer;
  transition: background 0.12s ease, border-color 0.12s ease, color 0.12s ease;
}
.ws-tab:hover {
  background: var(--wb-surface);
  color: var(--wb-text);
}
.ws-tab.active {
  background: var(--wb-panel);
  border-color: var(--wb-border-strong);
  color: var(--wb-text);
  box-shadow: var(--wb-shadow-xs);
}
.ws-tab-icon {
  width: 28px;
  height: 28px;
  border-radius: 8px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 15px;
  line-height: 1;
  flex: none;
}
.ws-tab-name {
  font-size: 13px;
  font-weight: 600;
  max-width: 130px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.ws-tab.active .ws-tab-name {
  color: var(--wb-accent);
}
.ws-tab-hotkey {
  display: inline-flex;
  align-items: center;
  opacity: 0.85;
  flex: none;
}
.ws-tab-warn {
  display: inline-flex;
  color: var(--wb-danger);
  font-size: 13px;
  flex: none;
}
.tab-more {
  width: 24px;
  height: 24px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 0;
  border: none;
  border-radius: 7px;
  background: transparent;
  color: var(--wb-text-dim);
  cursor: pointer;
  opacity: 0.45;
  font-size: 14px;
  flex: none;
}
.ws-tab:hover .tab-more,
.ws-tab.active .tab-more {
  opacity: 1;
}
.tab-more:hover {
  background: var(--wb-surface-2);
  color: var(--wb-text);
}
.add-tab {
  height: 38px;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 0 12px;
  border: 1px dashed var(--wb-border-strong);
  border-radius: 10px;
  background: transparent;
  color: var(--wb-text-2);
  font-family: inherit;
  font-size: 12.5px;
  font-weight: 600;
  cursor: pointer;
  transition: all 0.12s ease;
  flex: none;
}
.add-tab:hover {
  border-color: var(--wb-accent);
  border-style: solid;
  color: var(--wb-accent);
  background: var(--wb-accent-softer);
}
.add-tab svg {
  font-size: 14px;
}
</style>

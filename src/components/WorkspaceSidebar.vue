<script setup lang="ts">
import { ref } from "vue";
import { NDropdown, useDialog, useMessage } from "naive-ui";
import IconGrid from "~icons/ep/grid";
import IconPlus from "~icons/ep/plus";
import IconMoreFilled from "~icons/ep/more-filled";
import IconFold from "~icons/ep/fold";
import IconExpand from "~icons/ep/expand";
import IconWarningFilled from "~icons/ep/warning-filled";
import Keycaps from "./Keycaps.vue";
import { useWorkspaceStore } from "../stores/workspaceStore";
import { hexToRgba } from "../utils/color";
import type { Workspace } from "../types/workspace";

const emit = defineEmits<{ (e: "edit", ws: Workspace): void }>();
const ws = useWorkspaceStore();
const dialog = useDialog();
const message = useMessage();
const collapsed = ref(false);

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
  if (bg && w.color) {
    return { background: bg, color: w.color };
  }
  return { background: "var(--wb-accent-soft)", color: "var(--wb-accent)" };
}

function hasHotkeyError(w: Workspace): boolean {
  return ws.hotkeyErrorsFor(w.id).length > 0;
}

function onContextMenu(e: MouseEvent, target: Workspace) {
  e.preventDefault();
  ws.selectWorkspace(target.id);
}
</script>

<template>
  <aside class="sidebar" :class="{ collapsed }">
    <div class="brand">
      <div class="brand-logo"><IconGrid /></div>
      <div v-if="!collapsed" class="brand-text">
        <div class="brand-name">Workbench</div>
        <div class="brand-sub">个人工作区编排器</div>
      </div>
      <button
        class="icon-btn brand-toggle"
        :title="collapsed ? '展开侧栏' : '折叠侧栏'"
        @click="collapsed = !collapsed"
      >
        <component :is="collapsed ? IconExpand : IconFold" />
      </button>
    </div>

    <div v-if="!collapsed" class="section-head">
      <span class="section-label">工作区</span>
      <span class="section-count">{{ ws.workspaces.length }}</span>
    </div>

    <div class="sidebar-list">
      <div v-if="ws.workspaces.length === 0 && !collapsed" class="sidebar-empty">
        <div class="sidebar-empty-icon">📁</div>
        <div>还没有工作区</div>
        <div class="sidebar-empty-sub">点击下方按钮新建一个</div>
      </div>
      <div
        v-for="w in ws.workspaces"
        :key="w.id"
        class="ws-item"
        :class="{ active: w.id === ws.currentWorkspaceId, collapsed }"
        :title="collapsed ? w.name : undefined"
        @click="ws.selectWorkspace(w.id)"
        @contextmenu="onContextMenu($event, w)"
      >
        <span class="ws-icon" :style="iconStyle(w)">{{ iconOf(w) }}</span>
        <template v-if="!collapsed">
          <div class="ws-info">
            <span class="ws-name">{{ w.name }}</span>
            <div class="ws-sub">
              <Keycaps v-if="w.hotkey" :hotkey="w.hotkey" size="sm" />
              <span v-else class="ws-count">{{ w.actions.length }} 个动作</span>
            </div>
          </div>
          <span v-if="hasHotkeyError(w)" class="ws-warn" title="快捷键存在问题">
            <IconWarningFilled />
          </span>
          <n-dropdown
            trigger="click"
            placement="bottom-end"
            :options="options"
            @select="(k: string | number) => onMenu(String(k), w)"
          >
            <button class="icon-btn ws-more" title="更多操作" @click.stop>
              <IconMoreFilled />
            </button>
          </n-dropdown>
        </template>
        <span v-else-if="hasHotkeyError(w)" class="ws-warn-dot" title="快捷键存在问题" />
      </div>
    </div>

    <div class="sidebar-foot">
      <button
        class="new-btn"
        :class="{ iconOnly: collapsed }"
        :title="collapsed ? '新建工作区' : undefined"
        @click="createNew"
      >
        <IconPlus />
        <span v-if="!collapsed">新建工作区</span>
      </button>
    </div>
  </aside>
</template>

<style scoped>
.sidebar {
  display: flex;
  flex-direction: column;
  width: var(--wb-sidebar-width);
  flex: none;
  background: var(--wb-sidebar);
  border-right: 1px solid var(--wb-border);
  min-height: 0;
  transition: width 0.18s ease;
  position: relative;
  z-index: 6;
}
.sidebar.collapsed {
  width: var(--wb-sidebar-collapsed);
}
.brand {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 15px 12px 14px 16px;
  min-height: var(--wb-topbar-height);
  flex: none;
}
.sidebar.collapsed .brand {
  flex-direction: column;
  justify-content: center;
  gap: 8px;
  padding: 12px 0 8px;
  min-height: 0;
}
.brand-logo {
  width: 34px;
  height: 34px;
  border-radius: 10px;
  background: var(--wb-gradient-primary);
  color: #fff;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 18px;
  flex: none;
  box-shadow: 0 8px 18px -8px var(--wb-accent-glow);
}
.brand-text {
  flex: 1;
  min-width: 0;
}
.brand-name {
  font-size: 15px;
  font-weight: 700;
  letter-spacing: -0.2px;
  line-height: 1.2;
}
.brand-sub {
  font-size: 11px;
  color: var(--wb-text-dim);
  margin-top: 2px;
  white-space: nowrap;
}
.icon-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  border-radius: 8px;
  border: none;
  background: transparent;
  color: var(--wb-text-dim);
  cursor: pointer;
  padding: 0;
  font-size: 15px;
  transition: background 0.15s ease, color 0.15s ease;
  flex: none;
}
.icon-btn:hover {
  background: var(--wb-surface-2);
  color: var(--wb-text);
}
.brand-toggle {
  margin-left: auto;
}
.sidebar.collapsed .brand-toggle {
  margin-left: 0;
}
.section-head {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 6px 18px 8px;
  flex: none;
}
.section-label {
  font-size: 11.5px;
  font-weight: 700;
  letter-spacing: 0.5px;
  color: var(--wb-text-dim);
}
.section-count {
  font-size: 10.5px;
  font-weight: 700;
  color: var(--wb-text-dim);
  background: var(--wb-surface-2);
  border-radius: 999px;
  padding: 1px 6px;
  line-height: 1.5;
}
.sidebar-list {
  flex: 1;
  overflow-y: auto;
  padding: 2px 10px 8px;
  min-height: 0;
}
.sidebar.collapsed .sidebar-list {
  padding: 4px 10px 8px;
}
.sidebar-empty {
  text-align: center;
  padding: 28px 12px;
  color: var(--wb-text-dim);
  font-size: 12.5px;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 4px;
}
.sidebar-empty-icon {
  font-size: 28px;
  opacity: 0.75;
  margin-bottom: 4px;
}
.sidebar-empty-sub {
  font-size: 11.5px;
  opacity: 0.8;
}
.ws-item {
  position: relative;
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: 54px;
  padding: 8px 6px 8px 10px;
  border-radius: 12px;
  cursor: pointer;
  margin-bottom: 4px;
  border: 1px solid transparent;
}
.ws-item:hover {
  background: var(--wb-surface);
}
.ws-item.active {
  background: var(--wb-panel);
  border-color: var(--wb-border);
  box-shadow: var(--wb-shadow-xs);
}
.ws-item.active::before {
  content: "";
  position: absolute;
  left: -1px;
  top: 14px;
  bottom: 14px;
  width: 3px;
  border-radius: 0 3px 3px 0;
  background: var(--wb-gradient-primary);
}
.ws-item.collapsed {
  justify-content: center;
  padding: 8px 0;
  min-height: 50px;
}
.ws-icon {
  width: 34px;
  height: 34px;
  border-radius: 10px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 18px;
  line-height: 1;
  flex: none;
}
.ws-info {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 3px;
}
.ws-name {
  font-size: 13.5px;
  font-weight: 600;
  color: var(--wb-text-2);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  line-height: 1.3;
}
.ws-item.active .ws-name {
  color: var(--wb-text);
}
.ws-sub {
  display: flex;
  align-items: center;
  min-width: 0;
}
.ws-count {
  font-size: 11px;
  color: var(--wb-text-dim);
}
.ws-warn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 18px;
  height: 18px;
  border-radius: 50%;
  background: var(--wb-danger-soft);
  color: var(--wb-danger);
  font-size: 12px;
  flex: none;
}
.ws-warn-dot {
  position: absolute;
  top: 6px;
  right: 12px;
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--wb-danger);
  box-shadow: 0 0 0 2px var(--wb-sidebar);
}
.ws-more {
  width: 26px;
  height: 26px;
  opacity: 0;
}
.ws-item:hover .ws-more,
.ws-item.active .ws-more {
  opacity: 1;
}
.sidebar-foot {
  padding: 10px 12px 16px;
  flex: none;
}
.sidebar.collapsed .sidebar-foot {
  padding: 10px 10px 14px;
}
.new-btn {
  width: 100%;
  height: 40px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  border-radius: 11px;
  border: 1.5px dashed var(--wb-border-strong);
  background: transparent;
  color: var(--wb-text-2);
  font-size: 13px;
  font-weight: 600;
  font-family: inherit;
  cursor: pointer;
  transition: all 0.15s ease;
}
.new-btn:hover {
  border-color: var(--wb-accent);
  border-style: solid;
  color: var(--wb-accent);
  background: var(--wb-accent-softer);
}
.new-btn svg {
  font-size: 15px;
}
.new-btn.iconOnly {
  padding: 0;
}
</style>

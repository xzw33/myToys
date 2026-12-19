<script setup lang="ts">
import { computed } from "vue";
import { NDropdown, NSwitch, NTooltip } from "naive-ui";
import IconRank from "~icons/ep/rank";
import IconMonitor from "~icons/ep/monitor";
import IconLink from "~icons/ep/link";
import IconFolder from "~icons/ep/folder";
import IconDocument from "~icons/ep/document";
import IconWarning from "~icons/ep/warning-filled";
import IconLock from "~icons/ep/lock";
import IconTimer from "~icons/ep/timer";
import IconMoreFilled from "~icons/ep/more-filled";
import AppIcon from "./AppIcon.vue";
import type { ActionValidation, WorkspaceAction } from "../types/workspace";
import type { ActionStatusUi } from "../stores/runtimeStore";

const props = defineProps<{
  action: WorkspaceAction;
  validation?: ActionValidation;
  status?: ActionStatusUi;
}>();

const emit = defineEmits<{
  (e: "toggle", v: boolean): void;
  (e: "edit"): void;
  (e: "duplicate"): void;
  (e: "remove"): void;
}>();

const menuOptions = [
  { label: "编辑", key: "edit" },
  { label: "复制", key: "duplicate" },
  { type: "divider", key: "d1" },
  { label: "删除", key: "delete" },
];

function onMenu(key: string | number) {
  const k = String(key);
  if (k === "edit") emit("edit");
  else if (k === "duplicate") emit("duplicate");
  else if (k === "remove" || k === "delete") emit("remove");
}

const typeIcon = computed(() => {
  switch (props.action.type) {
    case "app":
      return IconMonitor;
    case "url":
      return IconLink;
    case "folder":
      return IconFolder;
    case "script":
      return IconDocument;
    default:
      return IconWarning;
  }
});

const typeClass = computed(() => {
  switch (props.action.type) {
    case "app":
    case "url":
    case "folder":
    case "script":
      return `type-${props.action.type}`;
    default:
      return "type-unknown";
  }
});

const subtitle = computed(() => {
  const a = props.action;
  switch (a.type) {
    case "app":
      return a.exePath || "未选择可执行文件";
    case "url":
      return a.target || "未填写网址";
    case "folder":
      return a.target || "未选择文件夹";
    case "script": {
      const first = (a.scriptContent ?? "").split(/\r?\n/).find((l) => l.trim().length > 0);
      return first ? first.trim() : "空脚本";
    }
    default:
      return "未知类型";
  }
});

const hasDelay = computed(() => (props.action.delayBeforeMs ?? 0) > 0);
const delayText = computed(() => {
  const ms = props.action.delayBeforeMs ?? 0;
  if (!ms) return "—";
  if (ms % 1000 === 0) return `${ms / 1000}s`;
  return `${(ms / 1000).toFixed(1)}s`;
});

const isActive = computed(() => props.status?.status === "waiting" || props.status?.status === "running");
const isFailed = computed(() => props.status?.status === "failed" && props.action.enabled);

const statusInfo = computed<{ label: string; kind: string; tooltip: string }>(() => {
  const a = props.action;
  const st = props.status;
  if (!a.enabled) {
    return { label: "已禁用", kind: "disabled", tooltip: "已禁用，运行时跳过" };
  }
  if (!st) {
    return { label: "就绪", kind: "ready", tooltip: "" };
  }
  const reasonLabel: Record<string, string> = {
    disabled: "已禁用",
    alreadyRunning: "已在运行",
    afterError: "前一动作失败",
    unknownType: "未知类型",
    userCancel: "用户取消",
  };
  const labels: Record<string, string> = {
    pending: "等待",
    waiting: "等待",
    running: "执行中",
    success: "成功",
    focused: "已聚焦",
    skipped: "跳过",
    failed: "失败",
    cancelled: "已取消",
  };
  const label = labels[st.status] ?? st.status;
  let tooltip = st.message ?? "";
  if (st.status === "skipped" && st.reason) {
    const r = reasonLabel[st.reason] ?? st.reason;
    tooltip = st.message ? `${r} · ${st.message}` : r;
  }
  let kind: string = st.status;
  if (st.status === "skipped") kind = "skipped";
  else if (st.status === "pending" || st.status === "waiting") kind = "waiting";
  return { label, kind, tooltip };
});

const subLabel = computed(() => {
  const st = props.status;
  if (st?.status === "skipped" && st.reason) {
    const map: Record<string, string> = {
      disabled: "已禁用",
      alreadyRunning: "已在运行",
      afterError: "前一动作失败",
      unknownType: "未知类型",
    };
    return map[st.reason] ?? "";
  }
  return "";
});

const invalidMessage = computed(() => {
  if (props.validation && !props.validation.ok) return props.validation.message || "配置无效";
  return "";
});
</script>

<template>
  <div
    class="action-row"
    :class="{ disabled: !action.enabled, invalid: !!invalidMessage, 'row-active': isActive, 'row-failed': isFailed }"
  >
    <span class="drag-handle" title="拖拽调整顺序"><IconRank /></span>
    <span class="switch-wrap">
      <n-switch
        size="small"
        :value="action.enabled"
        :focusable="false"
        @update:value="(v: boolean) => emit('toggle', v)"
      />
    </span>
    <span v-if="action.type === 'app'" class="type-tile type-app app-icon-wrap">
      <AppIcon
        :path="action.iconPath || action.exePath || ''"
        :fallback="(action.name || '应').trim().charAt(0)"
      />
    </span>
    <span v-else class="type-tile" :class="typeClass"><component :is="typeIcon" /></span>
    <div class="row-main" @click="emit('edit')">
      <div class="row-title">
        <span class="row-name">{{ action.name || "未命名动作" }}</span>
        <n-tooltip v-if="invalidMessage" trigger="hover">
          <template #trigger>
            <span class="badge-icon danger" @click.stop="emit('edit')"><IconWarning /></span>
          </template>
          {{ invalidMessage }}
        </n-tooltip>
        <n-tooltip v-if="action.runAsAdmin" trigger="hover">
          <template #trigger>
            <span class="badge-icon lock"><IconLock /></span>
          </template>
          V1 不支持自动提权，此标记仅作提示
        </n-tooltip>
        <span
          v-if="action.type === 'app' && action.singleInstance && action.singleInstance !== 'focus'"
          class="mini-tag"
        >
          {{ action.singleInstance === "skip" ? "跳过已运行" : "强制新开" }}
        </span>
      </div>
      <div class="row-sub">{{ subtitle }}</div>
    </div>
    <span class="row-delay">
      <span v-if="hasDelay" class="delay-pill"><IconTimer />{{ delayText }}</span>
      <span v-else class="delay-none">—</span>
    </span>
    <span class="row-status">
      <n-tooltip :disabled="!statusInfo.tooltip" trigger="hover">
        <template #trigger>
          <span class="status-badge" :class="statusInfo.kind">
            <span class="status-dot" />
            <span class="status-text">{{ statusInfo.label }}<template v-if="subLabel"> · {{ subLabel }}</template></span>
          </span>
        </template>
        {{ statusInfo.tooltip }}
      </n-tooltip>
    </span>
    <span class="row-actions" @click.stop>
      <n-dropdown trigger="click" placement="bottom-end" :options="menuOptions" @select="onMenu">
        <button class="more-btn" title="更多操作"><IconMoreFilled /></button>
      </n-dropdown>
    </span>
  </div>
</template>

<style scoped>
.action-row {
  display: flex;
  align-items: center;
  gap: 12px;
  height: var(--wb-row-height);
  padding: 0 12px 0 8px;
  margin-bottom: 8px;
  background: var(--wb-panel);
  border: 1px solid var(--wb-border);
  border-radius: 14px;
  box-shadow: var(--wb-shadow-xs);
  user-select: none;
  position: relative;
}
.action-row:hover {
  border-color: var(--wb-border-strong);
  box-shadow: var(--wb-shadow-sm);
}
.action-row.disabled {
  opacity: 0.55;
}
.action-row.invalid {
  border-color: var(--wb-danger-border);
}
.action-row.row-active {
  border-color: var(--wb-accent);
  box-shadow: 0 0 0 3px var(--wb-accent-softer), var(--wb-shadow-xs);
}
.action-row.row-failed {
  border-color: var(--wb-danger-border);
}
.drag-handle {
  width: 26px;
  height: 36px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: 8px;
  color: var(--wb-text-dim);
  font-size: 16px;
  flex: none;
  cursor: grab;
  opacity: 0.65;
}
.drag-handle:hover {
  background: var(--wb-surface);
  color: var(--wb-text-2);
  opacity: 1;
}
.drag-handle:active {
  cursor: grabbing;
}
.switch-wrap {
  width: 40px;
  display: inline-flex;
  justify-content: center;
  flex: none;
}
.type-tile {
  width: 34px;
  height: 34px;
  border-radius: 10px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 17px;
  flex: none;
}
.type-app {
  background: var(--wb-accent-soft);
  color: var(--wb-accent);
}
.type-url {
  background: var(--wb-cyan-soft);
  color: var(--wb-cyan);
}
.type-folder {
  background: var(--wb-warn-soft);
  color: var(--wb-warn);
}
.type-script {
  background: var(--wb-violet-soft);
  color: var(--wb-violet);
}
.app-icon-wrap :deep(.app-avatar) {
  width: 34px;
  height: 34px;
  border-radius: 10px;
  background: transparent;
  font-size: 15px;
}
.type-unknown {
  background: var(--wb-surface);
  color: var(--wb-text-dim);
}
.row-main {
  flex: 1;
  min-width: 0;
  cursor: pointer;
  display: flex;
  flex-direction: column;
  gap: 3px;
}
.row-title {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}
.row-name {
  font-size: 14px;
  font-weight: 600;
  letter-spacing: -0.1px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.badge-icon {
  display: inline-flex;
  align-items: center;
  font-size: 15px;
  flex: none;
}
.badge-icon.danger {
  color: var(--wb-danger);
  cursor: pointer;
}
.badge-icon.lock {
  color: var(--wb-warn);
}
.mini-tag {
  font-size: 10.5px;
  font-weight: 600;
  color: var(--wb-text-dim);
  background: var(--wb-surface);
  border: 1px solid var(--wb-border);
  border-radius: 6px;
  padding: 1px 6px;
  flex: none;
  white-space: nowrap;
}
.row-sub {
  font-size: 12px;
  color: var(--wb-text-dim);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.row-delay {
  width: 68px;
  flex: none;
  display: flex;
  justify-content: center;
}
.delay-pill {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-family: var(--wb-font-mono);
  font-size: 11.5px;
  font-weight: 600;
  color: var(--wb-text-2);
  background: var(--wb-surface);
  border: 1px solid var(--wb-border);
  border-radius: 7px;
  padding: 3px 7px;
  white-space: nowrap;
}
.delay-pill svg {
  font-size: 12px;
  color: var(--wb-text-dim);
}
.delay-none {
  font-size: 12px;
  color: var(--wb-text-dim);
  opacity: 0.55;
}
.row-status {
  flex: none;
  min-width: 96px;
  display: flex;
  justify-content: center;
}
.status-badge {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 11.5px;
  font-weight: 600;
  border-radius: 999px;
  padding: 4px 9px;
  white-space: nowrap;
  background: var(--wb-surface);
  color: var(--wb-text-dim);
  max-width: 140px;
}
.status-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: currentColor;
  flex: none;
}
.status-text {
  overflow: hidden;
  text-overflow: ellipsis;
}
.status-badge.waiting {
  color: var(--wb-warn);
  background: var(--wb-warn-soft);
}
.status-badge.running {
  color: var(--wb-accent);
  background: var(--wb-accent-soft);
}
.status-badge.running .status-dot {
  animation: wb-breathe 1.2s ease-in-out infinite;
}
.status-badge.success,
.status-badge.focused {
  color: var(--wb-success);
  background: var(--wb-success-soft);
}
.status-badge.failed {
  color: var(--wb-danger);
  background: var(--wb-danger-soft);
}
.status-badge.skipped,
.status-badge.cancelled {
  color: var(--wb-text-dim);
  background: var(--wb-surface);
}
.row-actions {
  width: 40px;
  flex: none;
  display: flex;
  justify-content: flex-end;
}
.more-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 30px;
  height: 30px;
  border: none;
  background: transparent;
  color: var(--wb-text-dim);
  border-radius: 8px;
  cursor: pointer;
  font-size: 16px;
  padding: 0;
  opacity: 0.75;
  transition: background 0.15s ease, color 0.15s ease, opacity 0.15s ease;
}
.more-btn:hover {
  background: var(--wb-surface);
  color: var(--wb-text);
  opacity: 1;
}
</style>

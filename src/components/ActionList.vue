<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from "vue";
import { NDropdown, useDialog } from "naive-ui";
import { VueDraggable } from "vue-draggable-plus";
import IconPlus from "~icons/ep/plus";
import IconRank from "~icons/ep/rank";
import ActionRow from "./ActionRow.vue";
import ActionEditorDrawer from "./ActionEditorDrawer.vue";
import EmptyState from "./EmptyState.vue";
import { cloneActions, useWorkspaceStore } from "../stores/workspaceStore";
import { useRuntimeStore } from "../stores/runtimeStore";
import * as api from "../api/commands";
import { message } from "../utils/feedback";
import { newActionId } from "../utils/id";
import type { ActionType, WorkspaceAction } from "../types/workspace";

const ws = useWorkspaceStore();
const rt = useRuntimeStore();
const dialog = useDialog();

const actions = computed<WorkspaceAction[]>({
  get: () => ws.currentWorkspace?.actions ?? [],
  set: (v) => {
    if (ws.currentWorkspace) ws.currentWorkspace.actions = v;
  },
});

const addOptions = [
  { label: "应用", key: "app" },
  { label: "网址", key: "url" },
  { label: "文件夹", key: "folder" },
  { label: "脚本 (PowerShell)", key: "script" },
];

// ---------- 拖拽排序：松手后 300ms 防抖持久化，失败回滚 ----------
let snapshot: WorkspaceAction[] = [];
let reorderTimer: ReturnType<typeof setTimeout> | null = null;

function onDragStart() {
  if (reorderTimer === null) {
    snapshot = cloneActions(ws.currentWorkspace?.actions ?? []);
  }
}

function onDragEnd() {
  const workspaceId = ws.currentWorkspaceId;
  if (!workspaceId) return;
  const rollback = snapshot.length > 0 ? snapshot : cloneActions(ws.currentWorkspace?.actions ?? []);
  const orderedIds = (ws.currentWorkspace?.actions ?? []).map((a) => a.id);
  const beforeIds = rollback.map((a) => a.id);
  if (orderedIds.join(",") === beforeIds.join(",")) return;
  if (reorderTimer !== null) clearTimeout(reorderTimer);
  reorderTimer = setTimeout(() => {
    reorderTimer = null;
    snapshot = [];
    void ws.reorder(workspaceId, orderedIds, rollback);
  }, 300);
}

onBeforeUnmount(() => {
  if (reorderTimer !== null) clearTimeout(reorderTimer);
});

// ---------- 编辑抽屉 ----------
const editorOpen = ref(false);
const editingAction = ref<WorkspaceAction | null>(null);
const editingIsNew = ref(false);

function openEdit(action: WorkspaceAction) {
  editingAction.value = action;
  editingIsNew.value = false;
  editorOpen.value = true;
}

function openDraft(draft: WorkspaceAction) {
  editingAction.value = draft;
  editingIsNew.value = true;
  editorOpen.value = true;
}

async function toggle(action: WorkspaceAction, enabled: boolean) {
  const wsId = ws.currentWorkspaceId;
  if (!wsId) return;
  await ws.toggleAction(wsId, action.id, enabled);
}

async function duplicate(action: WorkspaceAction) {
  const wsId = ws.currentWorkspaceId;
  if (!wsId) return;
  const idx = actions.value.findIndex((a) => a.id === action.id);
  const copy = {
    ...(JSON.parse(JSON.stringify(action)) as WorkspaceAction),
    id: newActionId(),
    name: `${action.name} 副本`,
  };
  try {
    await ws.addAction(wsId, copy, idx >= 0 ? idx + 1 : undefined);
  } catch {
    // store 已提示
  }
}

function confirmRemove(action: WorkspaceAction) {
  const wsId = ws.currentWorkspaceId;
  if (!wsId) return;
  dialog.warning({
    title: "删除动作",
    content: `确定删除「${action.name || "未命名动作"}」吗？`,
    positiveText: "删除",
    negativeText: "取消",
    onPositiveClick: async () => {
      try {
        await ws.removeAction(wsId, action.id);
        if (editingAction.value?.id === action.id) editorOpen.value = false;
      } catch {
        // store 已提示
      }
    },
  });
}

function baseName(p: string): string {
  const parts = p.replace(/[\\/]+$/, "").split(/[\\/]/);
  return parts[parts.length - 1] ?? p;
}
function fileStem(p: string): string {
  const n = baseName(p);
  const i = n.lastIndexOf(".");
  return i > 0 ? n.slice(0, i) : n;
}
function extOf(p: string): string {
  const n = baseName(p);
  const i = n.lastIndexOf(".");
  return i >= 0 ? n.slice(i + 1).toLowerCase() : "";
}
function parentDir(p: string): string {
  const norm = p.replace(/[\\/]+$/, "");
  const i = Math.max(norm.lastIndexOf("\\"), norm.lastIndexOf("/"));
  return i > 0 ? norm.slice(0, i) : "";
}

async function onAddType(key: string | number) {
  const wsId = ws.currentWorkspaceId;
  if (!wsId) return;
  const type = String(key) as ActionType;
  const base: WorkspaceAction = {
    id: newActionId(),
    name: "",
    type,
    enabled: true,
    delayBeforeMs: 0,
    singleInstance: "focus",
  };
  try {
    if (type === "app") {
      const p = await api.pickExecutable();
      if (!p) return;
      const stem = fileStem(p);
      const ext = extOf(p);
      openDraft({
        ...base,
        name: stem,
        exePath: p,
        workingDir: parentDir(p),
        processName: ["exe", "bat", "cmd", "com"].includes(ext) ? stem : undefined,
        args: [],
        runAsAdmin: false,
        windowState: "normal",
      });
    } else if (type === "folder") {
      const p = await api.pickFolder();
      if (!p) return;
      openDraft({ ...base, name: baseName(p), target: p });
    } else if (type === "url") {
      openDraft({ ...base, target: "" });
    } else if (type === "script") {
      openDraft({ ...base, scriptContent: "", scriptTimeoutMs: 60000 });
    }
  } catch (e) {
    message.error(api.toApiError(e).message);
  }
}
</script>

<template>
  <div class="action-area">
    <div class="action-list-wrap">
      <div class="list-scroll">
        <div class="list-inner">
          <div class="list-head">
            <div class="list-head-left">
              <span class="list-title">动作清单</span>
              <span class="list-count">{{ actions.length }} 项</span>
            </div>
            <div v-if="actions.length > 1" class="list-hint">
              <IconRank />
              <span>拖拽调整执行顺序</span>
            </div>
          </div>

          <EmptyState
            v-if="actions.length === 0"
            title="这个工作区还没有动作"
            description="点击下方「添加动作」，把软件、网页、目录或脚本按执行顺序加进来。"
            compact
          />
          <VueDraggable
            v-else
            v-model="actions"
            :animation="150"
            handle=".drag-handle"
            ghost-class="drag-ghost"
            drag-class="drag-active"
            :force-fallback="false"
            @start="onDragStart"
            @end="onDragEnd"
          >
            <ActionRow
              v-for="a in actions"
              :key="a.id"
              :action="a"
              :validation="ws.validations[a.id]"
              :status="rt.statuses[a.id]"
              @toggle="(v: boolean) => toggle(a, v)"
              @edit="openEdit(a)"
              @duplicate="duplicate(a)"
              @remove="confirmRemove(a)"
            />
          </VueDraggable>
        </div>
      </div>
      <div class="list-footer">
        <div class="list-footer-inner">
          <n-dropdown trigger="click" :options="addOptions" @select="onAddType">
            <button class="add-btn">
              <IconPlus />
              <span>添加动作</span>
            </button>
          </n-dropdown>
        </div>
      </div>
    </div>

    <ActionEditorDrawer
      v-model:show="editorOpen"
      :workspace-id="ws.currentWorkspaceId ?? ''"
      :initial="editingAction"
      :is-new="editingIsNew"
    />
  </div>
</template>

<style scoped>
.action-area {
  display: flex;
  flex: 1;
  min-height: 0;
  position: relative;
}
.action-list-wrap {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  min-height: 0;
}
.list-scroll {
  flex: 1;
  overflow-y: auto;
  padding: 20px 24px 6px;
  min-height: 0;
}
.list-inner {
  max-width: 940px;
  margin: 0 auto;
}
.list-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 12px;
  padding: 0 4px;
  min-height: 24px;
}
.list-head-left {
  display: flex;
  align-items: center;
  gap: 8px;
}
.list-title {
  font-size: 12px;
  font-weight: 700;
  letter-spacing: 0.5px;
  color: var(--wb-text-dim);
}
.list-count {
  font-size: 10.5px;
  font-weight: 700;
  color: var(--wb-text-dim);
  background: var(--wb-panel);
  border: 1px solid var(--wb-border);
  border-radius: 999px;
  padding: 1px 7px;
  line-height: 1.6;
}
.list-hint {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-size: 11.5px;
  color: var(--wb-text-dim);
}
.list-hint svg {
  font-size: 13px;
}
.list-footer {
  flex: none;
  padding: 8px 24px 18px;
}
.list-footer-inner {
  max-width: 940px;
  margin: 0 auto;
}
.add-btn {
  width: 100%;
  height: 46px;
  border-radius: 13px;
  border: 1.5px dashed var(--wb-border-strong);
  background: transparent;
  color: var(--wb-text-2);
  font-size: 13.5px;
  font-weight: 600;
  font-family: inherit;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 7px;
  cursor: pointer;
  transition: all 0.15s ease;
}
.add-btn:hover {
  border-color: var(--wb-accent);
  border-style: solid;
  color: var(--wb-accent);
  background: var(--wb-accent-softer);
}
.add-btn svg {
  font-size: 15px;
}
</style>

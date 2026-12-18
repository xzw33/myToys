<script setup lang="ts">
import { computed, ref } from "vue";
import { NAlert } from "naive-ui";
import IconGrid from "~icons/ep/grid";
import IconPlus from "~icons/ep/plus";
import WorkspaceSidebar from "../components/WorkspaceSidebar.vue";
import WorkspaceToolbar from "../components/WorkspaceToolbar.vue";
import WorkspaceEditDialog from "../components/WorkspaceEditDialog.vue";
import SettingsDrawer from "../components/SettingsDrawer.vue";
import ActionList from "../components/ActionList.vue";
import EmptyState from "../components/EmptyState.vue";
import RunLogPanel from "../components/RunLogPanel.vue";
import { useWorkspaceStore } from "../stores/workspaceStore";
import type { Workspace } from "../types/workspace";

const ws = useWorkspaceStore();
const settingsShow = ref(false);
const editShow = ref(false);
const editTarget = ref<Workspace | null>(null);

function openEdit(target: Workspace) {
  editTarget.value = target;
  editShow.value = true;
}

async function createFirst() {
  try {
    const created = await ws.createWorkspace("编码工作区");
    openEdit(created);
  } catch {
    // store 已提示
  }
}

const resetText = computed(() => {
  const n = ws.resetNotice;
  if (!n) return "";
  const prefix =
    n.reason === "newerVersion"
      ? "配置来自更新版本的工作台，请先升级工作台"
      : "配置文件无法读取，已使用默认配置";
  return `${prefix}。原文件已另存为：${n.backupPath}`;
});
</script>

<template>
  <div class="workbench">
    <WorkspaceSidebar @edit="openEdit" />

    <div class="main-col">
      <n-alert
        v-if="ws.resetNotice"
        type="warning"
        closable
        class="reset-alert"
        @close="ws.resetNotice = null"
      >
        {{ resetText }}
      </n-alert>

      <WorkspaceToolbar @open-settings="settingsShow = true" />

      <main class="content">
        <template v-if="ws.currentWorkspace">
          <ActionList />
        </template>
        <EmptyState
          v-else
          class="content-empty"
          title="还没有工作区"
          description="还没有工作区。先建一个『编码工作区』，把常用软件按顺序拖进去。"
        >
          <template #icon><IconGrid /></template>
          <button class="cta-btn" @click="createFirst">
            <IconPlus />
            <span>新建「编码工作区」</span>
          </button>
        </EmptyState>
        <RunLogPanel />
      </main>
    </div>

    <WorkspaceEditDialog v-model:show="editShow" :workspace="editTarget" />
    <SettingsDrawer v-model:show="settingsShow" @edit-workspace="openEdit" />
  </div>
</template>

<style scoped>
.workbench {
  display: flex;
  height: 100vh;
  background: var(--wb-bg);
  overflow: hidden;
}
.main-col {
  position: relative;
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  min-height: 0;
  background:
    radial-gradient(1100px 520px at 88% -12%, var(--wb-bg-glow-1), transparent 62%),
    radial-gradient(900px 520px at -8% 112%, var(--wb-bg-glow-2), transparent 60%),
    var(--wb-bg);
}
.reset-alert {
  border-radius: 0;
  flex: none;
}
.content {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
}
.content-empty {
  flex: 1;
}
.cta-btn {
  height: 40px;
  padding: 0 18px;
  display: inline-flex;
  align-items: center;
  gap: 7px;
  border: none;
  border-radius: 11px;
  background: var(--wb-gradient-primary);
  color: #fff;
  font-size: 13.5px;
  font-weight: 700;
  font-family: inherit;
  cursor: pointer;
  box-shadow: 0 10px 22px -10px var(--wb-accent-glow);
  transition: filter 0.15s ease, transform 0.1s ease;
}
.cta-btn:hover {
  filter: brightness(1.07);
}
.cta-btn:active {
  transform: translateY(1px);
}
.cta-btn svg {
  font-size: 15px;
}
</style>

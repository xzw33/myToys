<script setup lang="ts">
import { computed, ref } from "vue";
import { NAlert } from "naive-ui";
import IconGrid from "~icons/ep/grid";
import IconPlus from "~icons/ep/plus";
import IconSetting from "~icons/ep/setting";
import IconPlay from "~icons/ep/video-play";
import IconStop from "~icons/ep/video-pause";
import WorkspaceTabs from "./components/WorkspaceTabs.vue";
import WorkspaceEditDialog from "./components/WorkspaceEditDialog.vue";
import WorkbenchSettingsModal from "./components/WorkbenchSettingsModal.vue";
import ActionList from "./components/ActionList.vue";
import EmptyState from "../../components/EmptyState.vue";
import RunLogPanel from "./components/RunLogPanel.vue";
import { useWorkspaceStore } from "./stores/workspaceStore";
import { useRuntimeStore } from "./stores/runtimeStore";
import type { Workspace } from "./types/workspace";

const ws = useWorkspaceStore();
const rt = useRuntimeStore();
const editShow = ref(false);
const editTarget = ref<Workspace | null>(null);
const settingsShow = ref(false);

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

async function onRunClick() {
  if (rt.running) {
    await rt.cancelRun();
    return;
  }
  if (!ws.currentWorkspaceId) return;
  await rt.runWorkspace(ws.currentWorkspaceId);
}

const resetText = computed(() => {
  const n = ws.resetNotice;
  if (!n) return "";
  const prefix =
    n.reason === "newerVersion"
      ? "配置来自更新版本的工作台，请先升级工作台"
      : "配置文件无法读取，已使用默认配置";
  return prefix + "。原文件已另存为：" + n.backupPath;
});
</script>

<template>
  <div class="page">
    <header class="page-head">
      <div class="page-head-main">
        <div class="page-icon"><IconGrid /></div>
        <div>
          <h1 class="page-title">工作台</h1>
          <p class="page-desc">按工作区一键有序启动一组应用、网页、目录与脚本，快速恢复工作环境。</p>
        </div>
      </div>
      <button type="button" class="ghost-btn" @click="settingsShow = true">
        <IconSetting />
        <span>工作台设置</span>
      </button>
    </header>

    <div class="page-body">
      <n-alert v-if="ws.resetNotice" type="warning" closable class="reset-alert" @close="ws.resetNotice = null">
        {{ resetText }}
      </n-alert>

      <template v-if="ws.workspaces.length > 0">
        <div class="workspace-bar">
          <WorkspaceTabs class="workspace-tabs" @edit="openEdit" />
          <div class="bar-actions">
            <span v-if="rt.running" class="running-pill"><span class="running-dot" />运行中</span>
            <button v-if="rt.running" type="button" class="run-btn stop" @click="onRunClick">
              <IconStop />
              <span>停止</span>
            </button>
            <button v-else type="button" class="run-btn" :disabled="!ws.currentWorkspace" @click="onRunClick">
              <IconPlay />
              <span>运行</span>
            </button>
          </div>
        </div>

        <section class="workbench-card">
          <ActionList />
          <RunLogPanel />
        </section>
      </template>

      <section v-else class="empty-card">
        <EmptyState
          title="还没有工作区"
          description="先建一个『编码工作区』，把常用软件按顺序放进来；不同场景可以建多个工作区。"
        >
          <template #icon><IconGrid /></template>
          <button type="button" class="cta-btn" @click="createFirst">
            <IconPlus />
            <span>新建「编码工作区」</span>
          </button>
        </EmptyState>
      </section>
    </div>

    <WorkspaceEditDialog v-model:show="editShow" :workspace="editTarget" />
    <WorkbenchSettingsModal v-model:show="settingsShow" @edit="openEdit" />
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
}
.ghost-btn {
  height: 34px;
  padding: 0 12px;
  display: inline-flex;
  align-items: center;
  gap: 6px;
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
.ghost-btn svg {
  font-size: 15px;
}
.page-body {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  padding: 0 36px 24px;
}
.reset-alert {
  flex: none;
  margin-bottom: 12px;
  border-radius: 10px;
}
.workspace-bar {
  flex: none;
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
  margin-bottom: 14px;
}
.workspace-tabs {
  flex: 1;
  min-width: 0;
}
.bar-actions {
  display: flex;
  align-items: center;
  gap: 10px;
  flex: none;
  padding-top: 0;
}
.running-pill {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 30px;
  padding: 0 10px;
  border-radius: 999px;
  background: var(--wb-accent-soft);
  color: var(--wb-accent);
  font-size: 12px;
  font-weight: 600;
}
.running-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--wb-accent);
  animation: wb-breathe 1.3s ease-in-out infinite;
}
.run-btn {
  height: 38px;
  min-width: 96px;
  padding: 0 18px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 7px;
  border: none;
  border-radius: 10px;
  background: var(--wb-gradient-primary);
  color: #fff;
  font-family: inherit;
  font-size: 13.5px;
  font-weight: 700;
  cursor: pointer;
  box-shadow: 0 8px 18px -8px var(--wb-accent-glow);
  transition: filter 0.15s ease, transform 0.1s ease;
}
.run-btn:hover:not(:disabled) {
  filter: brightness(1.07);
}
.run-btn:active:not(:disabled) {
  transform: translateY(1px);
}
.run-btn:disabled {
  opacity: 0.45;
  cursor: default;
  box-shadow: none;
}
.run-btn.stop {
  background: var(--wb-danger-soft);
  color: var(--wb-danger);
  border: 1px solid var(--wb-danger-border);
  box-shadow: none;
}
.run-btn svg {
  font-size: 15px;
}
.workbench-card {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--wb-panel);
  border: 1px solid var(--wb-border);
  border-radius: 14px;
  box-shadow: var(--wb-shadow-sm);
  overflow: hidden;
  position: relative;
}
.empty-card {
  flex: 1;
  min-height: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--wb-panel);
  border: 1px solid var(--wb-border);
  border-radius: 14px;
  box-shadow: var(--wb-shadow-xs);
  padding: 32px;
}
.cta-btn {
  height: 40px;
  padding: 0 18px;
  display: inline-flex;
  align-items: center;
  gap: 7px;
  border: none;
  border-radius: 10px;
  background: var(--wb-gradient-primary);
  color: #fff;
  font-size: 13.5px;
  font-weight: 700;
  font-family: inherit;
  cursor: pointer;
  box-shadow: 0 10px 22px -10px var(--wb-accent-glow);
}
.cta-btn:hover {
  filter: brightness(1.07);
}
.cta-btn svg {
  font-size: 15px;
}
</style>

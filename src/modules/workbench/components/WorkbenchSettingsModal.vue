<script setup lang="ts">
import { computed } from "vue";
import { NModal, NSwitch, NButton } from "naive-ui";
import IconSetting from "~icons/ep/setting";
import IconKey from "~icons/ep/key";
import Keycaps from "../../../components/Keycaps.vue";
import { useWorkspaceStore } from "../stores/workspaceStore";
import { useAppStore } from "../../../stores/appStore";
import type { WorkbenchSettings, Workspace } from "../types/workspace";

const props = defineProps<{ show: boolean }>();
const emit = defineEmits<{
  (e: "update:show", v: boolean): void;
  (e: "edit", ws: Workspace): void;
}>();

const store = useWorkspaceStore();
const appStore = useAppStore();
const settings = computed<WorkbenchSettings | null>(() => store.settings);
const hotkeyErrors = computed(() => appStore.hotkeyErrorsForModule("workbench"));

async function patch(part: Partial<WorkbenchSettings>) {
  const cur = store.settings;
  if (!cur) return;
  await store.updateSettings({ ...cur, ...part });
}

function fixHotkey(workspaceId: string) {
  const target = store.workspaces.find((w) => w.id === workspaceId);
  if (!target) return;
  emit("update:show", false);
  emit("edit", target);
}
</script>

<template>
  <n-modal
    :show="props.show"
    preset="card"
    title="工作台设置"
    style="width: 540px; max-width: 94vw"
    :bordered="false"
    @update:show="(v: boolean) => emit('update:show', v)"
  >
    <div v-if="settings" class="wb-settings">
      <section class="group">
        <h3 class="group-title"><IconSetting /> 行为</h3>
        <div class="row">
          <div class="row-text">
            <div class="row-label">某动作失败后继续执行</div>
            <div class="row-desc">关闭后失败动作之后的剩余动作会标记为跳过</div>
          </div>
          <n-switch :value="settings.continueOnError" :focusable="false" @update:value="(v: boolean) => patch({ continueOnError: v })" />
        </div>
        <div class="row">
          <div class="row-text">
            <div class="row-label">快捷键触发时显示主窗口</div>
            <div class="row-desc">默认关闭，热键在后台直接启动工作区</div>
          </div>
          <n-switch :value="settings.showWindowOnHotkey" :focusable="false" @update:value="(v: boolean) => patch({ showWindowOnHotkey: v })" />
        </div>
      </section>

      <section class="group">
        <h3 class="group-title"><IconKey /> 快捷键冲突</h3>
        <div v-if="hotkeyErrors.length === 0" class="empty-line">暂无快捷键冲突，所有已设置的快捷键均注册成功</div>
        <div v-for="(err, i) in hotkeyErrors" :key="err.ownerId + '-' + i" class="conflict-row">
          <span class="conflict-dot" />
          <div class="conflict-info">
            <div class="conflict-ws">{{ err.ownerName }}</div>
            <div class="conflict-detail">
              <Keycaps :hotkey="err.hotkey" size="sm" />
              <span class="invalid-text">{{ err.message }}</span>
            </div>
          </div>
          <n-button size="tiny" secondary :focusable="false" @click="fixHotkey(err.ownerId)">去修改</n-button>
        </div>
      </section>
    </div>
  </n-modal>
</template>

<style scoped>
.wb-settings {
  display: flex;
  flex-direction: column;
  gap: 18px;
}
.group-title {
  display: flex;
  align-items: center;
  gap: 7px;
  margin: 0 0 6px;
  font-size: 12.5px;
  font-weight: 700;
  color: var(--wb-text-2);
}
.group-title svg {
  color: var(--wb-text-dim);
  font-size: 14px;
}
.row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 20px;
  padding: 12px 2px;
  border-top: 1px solid var(--wb-border);
}
.row-text {
  min-width: 0;
  flex: 1;
}
.row-label {
  font-size: 13px;
  font-weight: 600;
}
.row-desc {
  margin-top: 2px;
  font-size: 11.5px;
  color: var(--wb-text-dim);
}
.empty-line {
  padding: 10px 2px;
  font-size: 12px;
  color: var(--wb-text-dim);
  border-top: 1px solid var(--wb-border);
}
.conflict-row {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 9px 2px;
  border-top: 1px solid var(--wb-border);
}
.conflict-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--wb-danger);
  flex: none;
}
.conflict-info {
  flex: 1;
  min-width: 0;
}
.conflict-ws {
  font-size: 12.5px;
  font-weight: 600;
}
.conflict-detail {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 3px;
}
</style>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import {
  NInput,
  NInputNumber,
  NSelect,
  NSwitch,
  NButton,
  NAlert,
  useMessage,
} from "naive-ui";
import IconSearch from "~icons/ep/search";
import IconSetting from "~icons/ep/setting";
import IconFolder from "~icons/ep/folder";
import IconLink from "~icons/ep/link";
import IconPlus from "~icons/ep/plus";
import HotkeyRecorder from "../../components/HotkeyRecorder.vue";
import { pickFolder } from "../../api/app";
import { useAppStore } from "../../stores/appStore";
import { useLauncherStore } from "./stores/launcherStore";
import * as api from "./api/launcher";
import type { LauncherSettings, WebEngine } from "./types/launcher";

const launcher = useLauncherStore();
const appStore = useAppStore();
const message = useMessage();

const settings = computed<LauncherSettings | null>(() => launcher.settings);
const hotkeyErrors = computed(() => appStore.hotkeyErrorsForModule("launcher"));
const hotkeyInvalid = computed(() => hotkeyErrors.value.some((e) => e.code === "HOTKEY_INVALID" || e.code === "HOTKEY_CONFLICT"));
const hotkeyErrorMessage = computed(() => hotkeyErrors.value[0]?.message ?? "");

const engineDraft = ref<WebEngine[]>([]);
watch(
  () => launcher.settings?.engines,
  (list) => {
    if (list) engineDraft.value = JSON.parse(JSON.stringify(list)) as WebEngine[];
  },
  { immediate: true, deep: true },
);

const engineOptions = computed(() =>
  (launcher.settings?.engines ?? []).map((e) => ({ label: e.name, value: e.id })),
);

let statusTimer: number | null = null;

onMounted(async () => {
  try {
    await launcher.loadConfig();
  } catch (e) {
    message.error(api.toApiError(e).message);
  }
  await launcher.refreshStatus();
  statusTimer = window.setInterval(() => {
    if (launcher.indexStatus.filesBuilding || !launcher.indexStatus.appsReady) void launcher.refreshStatus();
  }, 1500);
});

onBeforeUnmount(() => {
  if (statusTimer !== null) window.clearInterval(statusTimer);
});

async function patch(part: Partial<LauncherSettings>): Promise<void> {
  const cur = launcher.settings;
  if (!cur) return;
  await launcher.updateSettings({ ...cur, ...part });
}

async function onHotkeyChange(v: string | undefined): Promise<void> {
  if (!v) {
    message.warning("请设置一个呼出快捷键");
    return;
  }
  await patch({ hotkey: v });
}

async function saveEngines(): Promise<void> {
  const cur = launcher.settings;
  if (!cur) return;
  await launcher.updateSettings({ ...cur, engines: engineDraft.value });
}

function addEngine(): void {
  const id = `custom-${Date.now()}`;
  engineDraft.value.push({
    id,
    name: "自定义引擎",
    keyword: "",
    urlTemplate: "https://example.com/search?q={query}",
  });
  void saveEngines();
}

function removeEngine(index: number): void {
  engineDraft.value.splice(index, 1);
  void saveEngines();
}

const roots = computed(() => launcher.settings?.fileSearchRoots ?? []);

async function addRoot(): Promise<void> {
  const path = await pickFolder();
  if (!path) return;
  if (roots.value.includes(path)) return;
  await patch({ fileSearchRoots: [...roots.value, path] });
}

async function removeRoot(index: number): Promise<void> {
  const next = [...roots.value];
  next.splice(index, 1);
  await patch({ fileSearchRoots: next });
}

async function rebuildIndex(): Promise<void> {
  await launcher.rebuildIndex();
  message.success("已开始重建搜索索引");
}

async function openPalette(): Promise<void> {
  try {
    await api.launcherShow();
  } catch (e) {
    message.error(api.toApiError(e).message);
  }
}

const indexStatusText = computed(() => {
  const st = launcher.indexStatus;
  if (st.filesBuilding) return "文件索引构建中…";
  if (!st.appsReady) return "正在加载应用…";
  return `应用索引就绪，文件索引 ${st.filesIndexed} 项`;
});
</script>

<template>
  <div class="page">
    <header class="page-head">
      <div class="page-head-main">
        <div class="page-icon"><IconSearch /></div>
        <div>
          <h1 class="page-title">快捷启动器</h1>
          <p class="page-desc">一个快捷键呼出浮动面板：搜索并启动应用、查找文件、执行命令、网页搜索，并调用其他工具的动作。</p>
        </div>
      </div>
      <button type="button" class="ghost-btn" @click="openPalette">打开启动器</button>
    </header>

    <div class="page-scroll">
      <div class="page-inner">
        <n-alert v-if="launcher.resetNotice" type="warning" closable @close="launcher.resetNotice = null">
          快捷启动器配置无法读取，已使用默认配置。原文件已另存为：{{ launcher.resetNotice.backupPath }}
        </n-alert>

        <template v-if="settings">
          <section class="card">
            <h2 class="card-title"><IconSetting /> 呼出与行为</h2>
            <div class="row">
              <div class="row-text">
                <div class="row-label">呼出快捷键</div>
                <div class="row-desc">默认 Alt+Space（可能与 PowerToys 冲突，冲突时可改键）</div>
              </div>
              <div class="hotkey-box">
                <HotkeyRecorder
                  :model-value="settings.hotkey"
                  :invalid="hotkeyInvalid"
                  @update:model-value="onHotkeyChange"
                />
                <div v-if="hotkeyErrorMessage" class="invalid-text">{{ hotkeyErrorMessage }}</div>
              </div>
            </div>
            <div class="row">
              <div class="row-text">
                <div class="row-label">失焦时自动隐藏</div>
                <div class="row-desc">点击其他窗口后浮动面板自动收起</div>
              </div>
              <n-switch :value="settings.hideOnBlur" :focusable="false" @update:value="(v: boolean) => patch({ hideOnBlur: v })" />
            </div>
            <div class="row">
              <div class="row-text">
                <div class="row-label">最大结果数</div>
                <div class="row-desc">5 ~ 20，默认 10</div>
              </div>
              <n-input-number
                :value="settings.maxResults"
                :min="5"
                :max="20"
                size="small"
                style="width: 110px"
                @update:value="(v: number | null) => v && patch({ maxResults: v })"
              />
            </div>
            <div class="row">
              <div class="row-text">
                <div class="row-label">空查询显示最近使用</div>
                <div class="row-desc">面板打开时展示最近使用条目、最近文件与常用动作</div>
              </div>
              <n-switch :value="settings.showRecentsOnEmpty" :focusable="false" @update:value="(v: boolean) => patch({ showRecentsOnEmpty: v })" />
            </div>
          </section>

          <section class="card">
            <h2 class="card-title"><IconFolder /> 文件搜索</h2>
            <div class="row">
              <div class="row-text">
                <div class="row-label">启用文件搜索</div>
                <div class="row-desc">后台扫描搜索目录的文件名（不读取文件内容）</div>
              </div>
              <n-switch :value="settings.fileSearchEnabled" :focusable="false" @update:value="(v: boolean) => patch({ fileSearchEnabled: v })" />
            </div>
            <div class="row">
              <div class="row-text">
                <div class="row-label">搜索目录</div>
                <div class="row-desc">支持环境变量；目录不存在时索引会跳过</div>
              </div>
              <div class="roots-box">
                <div v-for="(root, i) in roots" :key="root + i" class="root-row">
                  <span class="root-path" :title="root">{{ root }}</span>
                  <n-button size="tiny" quaternary :focusable="false" @click="removeRoot(i)">移除</n-button>
                </div>
                <div v-if="roots.length === 0" class="empty-line">尚未配置搜索目录</div>
                <n-button size="small" secondary :focusable="false" @click="addRoot">
                  <template #icon><IconPlus /></template>
                  添加目录
                </n-button>
              </div>
            </div>
            <div class="row">
              <div class="row-text">
                <div class="row-label">搜索索引</div>
                <div class="row-desc">{{ indexStatusText }}</div>
              </div>
              <n-button size="small" secondary :focusable="false" @click="rebuildIndex">重建索引</n-button>
            </div>
          </section>

          <section class="card">
            <h2 class="card-title"><IconLink /> 网页搜索</h2>
            <div class="row">
              <div class="row-text">
                <div class="row-label">默认搜索引擎</div>
                <div class="row-desc">输入以 ? 开头时使用该引擎</div>
              </div>
              <n-select
                :value="settings.defaultEngineId"
                :options="engineOptions"
                size="small"
                style="width: 180px"
                @update:value="(v: string) => patch({ defaultEngineId: v })"
              />
            </div>
            <div class="engines-box">
              <div v-for="(e, i) in engineDraft" :key="e.id + '-' + i" class="engine-row">
                <n-input v-model:value="e.name" size="small" placeholder="名称" style="width: 120px" @blur="saveEngines" />
                <n-input v-model:value="e.keyword" size="small" placeholder="关键字（可空）" style="width: 130px" @blur="saveEngines" />
                <n-input
                  v-model:value="e.urlTemplate"
                  size="small"
                  placeholder="URL 模板（必须含 {query}）"
                  @blur="saveEngines"
                />
                <n-button size="tiny" quaternary :focusable="false" :disabled="engineDraft.length <= 1" @click="removeEngine(i)">
                  删除
                </n-button>
              </div>
            </div>
            <div class="row engine-add-row">
              <div class="row-text">
                <div class="row-desc">URL 模板必须包含 {query} 占位符，例如 https://www.bing.com/search?q={query}</div>
              </div>
              <n-button size="small" secondary :focusable="false" @click="addEngine">
                <template #icon><IconPlus /></template>
                添加引擎
              </n-button>
            </div>
          </section>
        </template>
      </div>
    </div>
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
  padding: 0 14px;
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
.page-scroll {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 0 36px 32px;
}
.page-inner {
  max-width: 860px;
  margin: 0 auto;
  display: flex;
  flex-direction: column;
  gap: 16px;
}
.card {
  background: var(--wb-panel);
  border: 1px solid var(--wb-border);
  border-radius: 14px;
  padding: 6px 20px 8px;
  box-shadow: var(--wb-shadow-xs);
}
.card-title {
  display: flex;
  align-items: center;
  gap: 7px;
  margin: 14px 0 6px;
  font-size: 13px;
  font-weight: 700;
  color: var(--wb-text-2);
}
.card-title svg {
  color: var(--wb-text-dim);
  font-size: 14px;
}
.row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 24px;
  padding: 14px 4px;
  border-top: 1px solid var(--wb-border);
}
.card-title + .row {
  border-top: none;
}
.row-text {
  min-width: 0;
  flex: 1;
}
.row-label {
  font-size: 13.5px;
  font-weight: 600;
}
.row-desc {
  margin-top: 3px;
  font-size: 12px;
  color: var(--wb-text-dim);
}
.hotkey-box {
  display: flex;
  flex-direction: column;
  gap: 4px;
  align-items: flex-end;
  flex: none;
}
.roots-box {
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  gap: 6px;
  max-width: 420px;
  flex: none;
}
.root-row {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  justify-content: flex-end;
}
.root-path {
  font-size: 12px;
  color: var(--wb-text-2);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 340px;
}
.empty-line {
  font-size: 12px;
  color: var(--wb-text-dim);
}
.engines-box {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 12px 4px;
  border-top: 1px solid var(--wb-border);
}
.engine-row {
  display: flex;
  align-items: center;
  gap: 8px;
}
.engine-add-row {
  border-top: 1px solid var(--wb-border);
}
</style>

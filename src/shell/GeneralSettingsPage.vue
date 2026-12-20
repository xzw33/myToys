<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import {
  NButton,
  NInputNumber,
  NModal,
  NRadio,
  NRadioButton,
  NRadioGroup,
  NSwitch,
  useMessage,
} from "naive-ui";
import IconSetting from "~icons/ep/setting";
import IconMagicStick from "~icons/ep/magic-stick";
import IconLightning from "~icons/ep/lightning";
import IconFiles from "~icons/ep/files";
import IconDownload from "~icons/ep/download";
import IconUpload from "~icons/ep/upload";
import IconFolderOpened from "~icons/ep/folder-opened";
import IconDocument from "~icons/ep/document";
import IconWarning from "~icons/ep/warning-filled";
import IconInfoFilled from "~icons/ep/info-filled";
import IconRefresh from "~icons/ep/refresh";
import * as api from "../api/app";
import { useAppStore } from "../stores/appStore";
import { useUpdateStore } from "../stores/updateStore";
import { useWorkspaceStore } from "../modules/workbench/stores/workspaceStore";
import type { AppSettings, ImportPreview, ThemeMode } from "../types/app";
import type { WorkbenchImportBrief } from "../modules/workbench/types/workspace";

const wsStore = useWorkspaceStore();
const appStore = useAppStore();
const updateStore = useUpdateStore();
const message = useMessage();
const settings = computed<AppSettings | null>(() => appStore.settings);

onMounted(() => {
  void updateStore.initVersion();
});

const updateBusy = computed(
  () =>
    updateStore.phase === "checking" ||
    updateStore.phase === "downloading" ||
    updateStore.phase === "installing",
);

const updateStatusText = computed(() => {
  switch (updateStore.phase) {
    case "checking":
      return "正在检查更新…";
    case "available":
      return updateStore.info
        ? `发现新版本 v${updateStore.info.version}（当前 v${updateStore.info.currentVersion}）`
        : "发现新版本";
    case "downloading":
      return updateStore.progress === null
        ? "正在下载更新…"
        : `正在下载更新 ${updateStore.progress}%`;
    case "installing":
      return "下载完成，正在启动安装程序…";
    case "upToDate":
      return "当前已是最新版本";
    case "error":
      return `更新失败：${updateStore.error}`;
    default:
      return "尚未检查更新";
  }
});

async function patch(part: Partial<AppSettings>) {
  const cur = appStore.settings;
  if (!cur) return;
  await appStore.updateSettings({ ...cur, ...part });
}

const exportBusy = ref(false);
const importBusy = ref(false);
const importPath = ref("");
const preview = ref<ImportPreview | null>(null);
const importMode = ref<"merge" | "replace">("merge");
const confirmShow = ref(false);

// 提取工作台模块摘要（导入预览按模块组织，未知模块仅提示忽略）
const wbBrief = computed<WorkbenchImportBrief | null>(() => {
  const mod = preview.value?.modules.find((m) => m.moduleId === "workbench" && m.supported);
  if (!mod || !mod.summary) return null;
  return mod.summary as WorkbenchImportBrief;
});
const ignoredModules = computed(() => preview.value?.modules.filter((m) => !m.supported) ?? []);

async function onExport() {
  try {
    const path = await api.pickSaveFile("mytoys-export.json");
    if (!path) return;
    exportBusy.value = true;
    await wsStore.exportConfig(path, "all");
    message.success("配置已导出");
  } catch (e) {
    if (!api.isApiError(e)) message.error(api.toApiError(e).message);
  } finally {
    exportBusy.value = false;
  }
}

async function onPickImport() {
  try {
    const path = await api.pickImportFile();
    if (!path) return;
    importBusy.value = true;
    const p = await wsStore.previewImport(path);
    importPath.value = path;
    preview.value = p;
    importMode.value = "merge";
    confirmShow.value = true;
  } catch (e) {
    const err = api.toApiError(e);
    message.error(err.detail ? `${err.message}：${err.detail}` : err.message);
  } finally {
    importBusy.value = false;
  }
}

async function confirmImport() {
  if (!importPath.value) return;
  importBusy.value = true;
  try {
    const report = await wsStore.importConfig(importPath.value, importMode.value, "all");
    const added = report.modules.reduce((n, m) => n + m.added, 0);
    const updated = report.modules.reduce((n, m) => n + m.updated, 0);
    const cleared = report.modules.reduce((n, m) => n + m.clearedHotkeys.length, 0);
    message.success(`导入完成：新增 ${added} 个工作区，更新 ${updated} 个工作区`);
    if (cleared > 0) {
      message.warning(`有 ${cleared} 个工作区的快捷键因重复被清空`);
    }
    if (report.ignoredModules.length > 0) {
      message.info(`已忽略不支持的模块：${report.ignoredModules.join("、")}`);
    }
    confirmShow.value = false;
    preview.value = null;
    importPath.value = "";
  } catch (e) {
    const err = api.toApiError(e);
    message.error(err.detail ? `${err.message}：${err.detail}` : err.message);
  } finally {
    importBusy.value = false;
  }
}

function openDir(kind: "config" | "log") {
  const fn = kind === "config" ? api.openConfigDir : api.openLogDir;
  fn().catch((e) => message.error(api.toApiError(e).message));
}

function scriptNamesOf(names?: string[]): string {
  if (!names || names.length === 0) return "（未命名脚本）";
  return names.join("、");
}
</script>

<template>
  <div class="page">
    <header class="page-head">
      <div class="page-head-main">
        <div class="page-icon"><IconSetting /></div>
        <div>
          <h1 class="page-title">常规设置</h1>
          <p class="page-desc">管理 myToys 的启动行为、外观与系统集成。</p>
        </div>
      </div>
    </header>

    <div class="page-scroll">
      <div v-if="settings" class="page-inner">
        <section class="card">
          <h2 class="card-title">启动与托盘</h2>
          <div class="row">
            <div class="row-text">
              <div class="row-label">关闭窗口时隐藏到托盘</div>
              <div class="row-desc">开启后点击关闭按钮只隐藏窗口，托盘图标仍在</div>
            </div>
            <n-switch :value="settings.closeToTray" :focusable="false" @update:value="(v: boolean) => patch({ closeToTray: v })" />
          </div>
          <div class="row">
            <div class="row-text">
              <div class="row-label">启动时隐藏到托盘</div>
              <div class="row-desc">开启后启动不显示主窗口；托盘中可随时打开</div>
            </div>
            <n-switch :value="settings.startInTray" :focusable="false" @update:value="(v: boolean) => patch({ startInTray: v })" />
          </div>
          <div class="row" :class="{ dimmed: settings.startInTray }">
            <div class="row-text">
              <div class="row-label">启动时最小化</div>
              <div class="row-desc">启动后主窗口最小化；隐藏到托盘时此项不生效</div>
            </div>
            <n-switch
              :value="settings.startMinimized"
              :disabled="settings.startInTray"
              :focusable="false"
              @update:value="(v: boolean) => patch({ startMinimized: v })"
            />
          </div>
        </section>

        <section class="card">
          <h2 class="card-title"><IconMagicStick /> 外观</h2>
          <div class="row">
            <div class="row-text">
              <div class="row-label">主题</div>
              <div class="row-desc">浅色、深色或跟随系统</div>
            </div>
            <n-radio-group :value="settings.theme" size="small" @update:value="(v: ThemeMode) => patch({ theme: v })">
              <n-radio-button value="light">浅色</n-radio-button>
              <n-radio-button value="dark">深色</n-radio-button>
              <n-radio-button value="auto">跟随系统</n-radio-button>
            </n-radio-group>
          </div>
        </section>

        <section class="card">
          <h2 class="card-title"><IconLightning /> 系统</h2>
          <div class="row">
            <div class="row-text">
              <div class="row-label">开机自启</div>
              <div class="row-desc">以本项配置为准与系统注册表状态同步；同步失败时仅记录日志</div>
            </div>
            <n-switch :value="settings.autoStart" :focusable="false" @update:value="(v: boolean) => patch({ autoStart: v })" />
          </div>
          <div class="row">
            <div class="row-text">
              <div class="row-label">日志保留天数</div>
              <div class="row-desc">超期日志文件会在启动或修改时清理（1~365）</div>
            </div>
            <n-input-number
              :value="settings.logRetentionDays"
              :min="1"
              :max="365"
              size="small"
              style="width: 110px"
              @update:value="(v: number | null) => v && patch({ logRetentionDays: v })"
            />
          </div>
        </section>

        <section class="card">
          <h2 class="card-title"><IconFiles /> 数据与目录</h2>
          <div class="row">
            <div class="row-text">
              <div class="row-label">备份与迁移</div>
              <div class="row-desc">导出为 JSON 文件；导入前先预览并确认，自动备份当前配置</div>
            </div>
            <div class="btn-row">
              <n-button size="small" :loading="exportBusy" :focusable="false" @click="onExport">
                <template #icon><IconDownload /></template>
                导出配置
              </n-button>
              <n-button size="small" :loading="importBusy" :focusable="false" @click="onPickImport">
                <template #icon><IconUpload /></template>
                导入配置
              </n-button>
            </div>
          </div>
          <div class="row">
            <div class="row-text">
              <div class="row-label">配置与日志文件夹</div>
              <div class="row-desc">手工修改 config.json 前请先退出应用（运行期间手改会被覆盖）</div>
            </div>
            <div class="btn-row">
              <n-button size="small" secondary :focusable="false" @click="openDir('config')">
                <template #icon><IconFolderOpened /></template>
                配置目录
              </n-button>
              <n-button size="small" secondary :focusable="false" @click="openDir('log')">
                <template #icon><IconDocument /></template>
                日志目录
              </n-button>
            </div>
          </div>
        </section>

        <section class="card">
          <h2 class="card-title"><IconRefresh /> 更新</h2>
          <div class="row">
            <div class="row-text">
              <div class="row-label">启动时自动检查更新</div>
              <div class="row-desc">开启后启动应用会在后台检查新版本并提示；关闭后仅在这里手动检查与管理更新节奏</div>
            </div>
            <n-switch
              :value="settings.autoCheckUpdate"
              :focusable="false"
              @update:value="(v: boolean) => patch({ autoCheckUpdate: v })"
            />
          </div>
          <div class="row">
            <div class="row-text">
              <div class="row-label">版本与更新状态</div>
              <div class="row-desc">{{ updateStatusText }}</div>
            </div>
            <div class="btn-row">
              <n-button
                v-if="updateStore.info && !updateBusy"
                size="small"
                secondary
                :focusable="false"
                @click="updateStore.showUpdateModal()"
              >
                查看更新
              </n-button>
              <n-button
                size="small"
                :loading="updateStore.phase === 'checking'"
                :disabled="updateBusy"
                :focusable="false"
                @click="updateStore.checkForUpdate({ showModal: true })"
              >
                <template #icon><IconRefresh /></template>
                检查更新
              </n-button>
            </div>
          </div>
        </section>

        <section class="card about-card">
          <div class="about-row">
            <div class="brand-mark">T</div>
            <div>
              <div class="row-label">myToys 桌面工具箱</div>
              <div class="row-desc">
                版本 {{ updateStore.currentVersion || "1.0.0" }} · 工作台（Workspaces）等工具统一管理
              </div>
            </div>
          </div>
        </section>
      </div>
    </div>

    <n-modal v-model:show="confirmShow" preset="card" title="确认导入配置" style="width: 600px; max-width: 94vw" :bordered="false">
      <div v-if="preview" class="import-preview">
        <div v-if="wbBrief" class="stat-grid">
          <div class="stat">
            <div class="stat-label">格式版本</div>
            <div class="stat-value">v{{ preview.formatVersion }}</div>
          </div>
          <div class="stat">
            <div class="stat-label">工作区</div>
            <div class="stat-value">{{ wbBrief.workspaceCount }}</div>
          </div>
          <div class="stat">
            <div class="stat-label">动作总数</div>
            <div class="stat-value">{{ wbBrief.actionCount }}</div>
          </div>
          <div class="stat" :class="{ danger: wbBrief.invalidActionCount > 0 }">
            <div class="stat-label">失效动作</div>
            <div class="stat-value">{{ wbBrief.invalidActionCount }}</div>
          </div>
        </div>

        <div v-if="wbBrief" class="preview-list">
          <div v-for="w in wbBrief.workspaces" :key="w.id" class="preview-ws">
            <div class="preview-ws-head">
              <span class="preview-ws-name">{{ w.name }}</span>
              <div class="preview-ws-meta">
                <span class="meta-pill">{{ w.actionCount }} 个动作</span>
                <span v-if="w.scriptCount" class="meta-pill warn">{{ w.scriptCount }} 个脚本</span>
              </div>
            </div>
            <div v-if="w.scriptCount > 0" class="script-warn">
              <IconWarning />
              <span>含脚本，将在下次运行时以 PowerShell 在本机执行：{{ scriptNamesOf(w.scriptNames) }}</span>
            </div>
          </div>
          <div v-if="wbBrief.workspaces.length === 0" class="empty-line">该文件不包含任何工作区。</div>
        </div>
        <div v-else class="empty-line">该文件不包含可导入的工作台配置。</div>
        <div v-if="ignoredModules.length > 0" class="empty-line">
          不支持的模块将在导入时被忽略：{{ ignoredModules.map((m) => m.name).join("、") }}
        </div>

        <div class="import-mode">
          <div class="row-label">导入模式</div>
          <n-radio-group v-model:value="importMode" class="mode-group">
            <n-radio value="merge">按 id 合并（id 相同的工作区会被替换，保留本机工作台设置）</n-radio>
            <n-radio value="replace">替换工作台模块数据（不影响全局设置）</n-radio>
          </n-radio-group>
        </div>

        <div class="import-note">
          <IconInfoFilled />
          <span>导入前会自动备份当前工作台配置；不会覆盖本机的主题、开机自启、托盘等全局设置，也不会自动运行任何动作。导入的脚本会在下次运行时在本机执行，请确认来源可信。</span>
        </div>
      </div>
      <template #footer>
        <div class="modal-footer">
          <n-button :focusable="false" @click="confirmShow = false">取消</n-button>
          <n-button type="primary" :loading="importBusy" :focusable="false" @click="confirmImport">确认导入</n-button>
        </div>
      </template>
    </n-modal>
  </div>
</template>

<style scoped>
.page {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
}
.page-head {
  flex: none;
  padding: 28px 36px 16px;
}
.page-head-main {
  display: flex;
  align-items: flex-start;
  gap: 14px;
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
.page-scroll {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 0 36px 32px;
}
.page-inner {
  max-width: 820px;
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
  color: var(--wb-text);
}
.row-desc {
  margin-top: 3px;
  font-size: 12px;
  color: var(--wb-text-dim);
}
.row.dimmed {
  opacity: 0.55;
}
.btn-row {
  display: flex;
  align-items: center;
  gap: 8px;
  flex: none;
}
.about-card {
  padding: 14px 20px;
}
.about-row {
  display: flex;
  align-items: center;
  gap: 12px;
}
.brand-mark {
  width: 32px;
  height: 32px;
  border-radius: 9px;
  background: var(--wb-gradient-primary);
  color: #fff;
  font-weight: 800;
  font-size: 15px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex: none;
}

/* import modal */
.import-preview {
  display: flex;
  flex-direction: column;
  gap: 14px;
}
.stat-grid {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 10px;
}
.stat {
  background: var(--wb-surface);
  border-radius: 10px;
  padding: 10px 12px;
}
.stat-label {
  font-size: 11.5px;
  color: var(--wb-text-dim);
}
.stat-value {
  margin-top: 3px;
  font-size: 20px;
  font-weight: 700;
}
.stat.danger .stat-value {
  color: var(--wb-danger);
}
.preview-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
  max-height: 260px;
  overflow-y: auto;
}
.preview-ws {
  background: var(--wb-surface);
  border-radius: 10px;
  padding: 10px 12px;
}
.preview-ws-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}
.preview-ws-name {
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.preview-ws-meta {
  display: flex;
  gap: 6px;
  flex: none;
}
.meta-pill {
  font-size: 11px;
  padding: 2px 8px;
  border-radius: 999px;
  background: var(--wb-panel);
  color: var(--wb-text-dim);
}
.meta-pill.warn {
  background: var(--wb-warn-soft);
  color: var(--wb-warn);
}
.script-warn {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  margin-top: 8px;
  font-size: 12px;
  color: var(--wb-warn);
  line-height: 1.5;
}
.script-warn svg {
  flex: none;
  margin-top: 2px;
}
.empty-line {
  color: var(--wb-text-dim);
  font-size: 12.5px;
  padding: 8px 2px;
}
.import-mode {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.mode-group {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 8px;
}
.import-note {
  display: flex;
  align-items: flex-start;
  gap: 7px;
  padding: 9px 11px;
  border-radius: 10px;
  background: var(--wb-accent-softer);
  color: var(--wb-text-2);
  font-size: 12px;
  line-height: 1.55;
}
.import-note svg {
  color: var(--wb-accent);
  flex: none;
  margin-top: 2px;
}
.modal-footer {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}
</style>

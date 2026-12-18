<script setup lang="ts">
import { computed, ref } from "vue";
import {
  NButton,
  NDrawer,
  NDrawerContent,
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
import IconKey from "~icons/ep/key";
import IconFiles from "~icons/ep/files";
import IconDownload from "~icons/ep/download";
import IconUpload from "~icons/ep/upload";
import IconFolderOpened from "~icons/ep/folder-opened";
import IconDocument from "~icons/ep/document";
import IconWarning from "~icons/ep/warning-filled";
import IconInfoFilled from "~icons/ep/info-filled";
import Keycaps from "./Keycaps.vue";
import * as api from "../api/commands";
import { useWorkspaceStore } from "../stores/workspaceStore";
import type { AppSettings, ImportPreview, ThemeMode, Workspace } from "../types/workspace";

const props = defineProps<{ show: boolean }>();
const emit = defineEmits<{
  (e: "update:show", v: boolean): void;
  (e: "edit-workspace", ws: Workspace): void;
}>();

const store = useWorkspaceStore();
const message = useMessage();

const settings = computed<AppSettings | null>(() => store.settings);

async function patch(part: Partial<AppSettings>) {
  const cur = store.settings;
  if (!cur) return;
  await store.updateSettings({ ...cur, ...part });
}

const exportBusy = ref(false);
const importBusy = ref(false);
const importPath = ref("");
const preview = ref<ImportPreview | null>(null);
const importMode = ref<"merge" | "replace">("merge");
const confirmShow = ref(false);

async function onExport() {
  try {
    const path = await api.pickSaveFile("workbench-config.json");
    if (!path) return;
    exportBusy.value = true;
    await store.exportConfig(path);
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
    const p = await store.previewImport(path);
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
    const report = await store.importConfig(importPath.value, importMode.value);
    message.success(`导入完成：新增 ${report.added} 个工作区，更新 ${report.updated} 个工作区`);
    if (report.clearedHotkeys.length > 0) {
      message.warning(`有 ${report.clearedHotkeys.length} 个工作区的快捷键因重复被清空`);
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

function fixHotkey(workspaceId: string) {
  const target = store.workspaces.find((w) => w.id === workspaceId);
  if (!target) return;
  emit("update:show", false);
  emit("edit-workspace", target);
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
  <n-drawer
    :show="show"
    placement="right"
    :width="470"
    @update:show="(v: boolean) => emit('update:show', v)"
  >
    <n-drawer-content title="设置" closable>
      <div v-if="settings" class="settings">
        <section class="group">
          <h3 class="group-title"><IconSetting /> 通用</h3>
          <div class="setting-row">
            <div class="setting-text">
              <div class="setting-label">关闭窗口时最小化到托盘</div>
              <div class="muted small">开启后点击关闭按钮只隐藏窗口，托盘图标仍在</div>
            </div>
            <n-switch
              :value="settings.closeToTray"
              :focusable="false"
              @update:value="(v: boolean) => patch({ closeToTray: v })"
            />
          </div>
          <div class="setting-row">
            <div class="setting-text">
              <div class="setting-label">启动时隐藏到托盘</div>
              <div class="muted small">开启后启动不显示主窗口</div>
            </div>
            <n-switch
              :value="settings.startInTray"
              :focusable="false"
              @update:value="(v: boolean) => patch({ startInTray: v })"
            />
          </div>
          <div class="setting-row" :class="{ dimmed: settings.startInTray }">
            <div class="setting-text">
              <div class="setting-label">启动时最小化</div>
              <div class="muted small">启动后主窗口最小化；隐藏到托盘时此项不生效</div>
            </div>
            <n-switch
              :value="settings.startMinimized"
              :disabled="settings.startInTray"
              :focusable="false"
              @update:value="(v: boolean) => patch({ startMinimized: v })"
            />
          </div>
          <div class="setting-row">
            <div class="setting-text">
              <div class="setting-label">某动作失败后继续执行</div>
              <div class="muted small">关闭后失败动作之后的剩余动作会标记为跳过</div>
            </div>
            <n-switch
              :value="settings.continueOnError"
              :focusable="false"
              @update:value="(v: boolean) => patch({ continueOnError: v })"
            />
          </div>
          <div class="setting-row">
            <div class="setting-text">
              <div class="setting-label">快捷键触发时显示主窗口</div>
              <div class="muted small">默认关闭，热键在后台直接启动工作区</div>
            </div>
            <n-switch
              :value="settings.showWindowOnHotkey"
              :focusable="false"
              @update:value="(v: boolean) => patch({ showWindowOnHotkey: v })"
            />
          </div>
        </section>

        <section class="group">
          <h3 class="group-title"><IconMagicStick /> 外观</h3>
          <div class="setting-row">
            <div class="setting-text">
              <div class="setting-label">主题</div>
              <div class="muted small">浅色 / 深色 / 跟随系统</div>
            </div>
            <n-radio-group
              :value="settings.theme"
              size="small"
              @update:value="(v: ThemeMode) => patch({ theme: v })"
            >
              <n-radio-button value="light">浅色</n-radio-button>
              <n-radio-button value="dark">深色</n-radio-button>
              <n-radio-button value="auto">跟随系统</n-radio-button>
            </n-radio-group>
          </div>
        </section>

        <section class="group">
          <h3 class="group-title"><IconLightning /> 系统</h3>
          <div class="setting-row">
            <div class="setting-text">
              <div class="setting-label">开机自启</div>
              <div class="muted small">以本项配置为准与系统注册表状态同步；同步失败时仅记录日志</div>
            </div>
            <n-switch
              :value="settings.autoStart"
              :focusable="false"
              @update:value="(v: boolean) => patch({ autoStart: v })"
            />
          </div>
          <div class="setting-row">
            <div class="setting-text">
              <div class="setting-label">日志保留天数</div>
              <div class="muted small">超期日志文件会在启动或修改时清理</div>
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

        <section class="group">
          <h3 class="group-title"><IconKey /> 快捷键</h3>
          <div class="group-body">
            <div v-if="store.hotkeyErrors.length === 0" class="empty-line">暂无快捷键冲突，所有已设置的快捷键均注册成功</div>
            <div
              v-for="(err, i) in store.hotkeyErrors"
              :key="`${err.workspaceId}-${i}`"
              class="conflict-row"
            >
              <span class="conflict-dot" />
              <div class="conflict-info">
                <div class="conflict-ws">{{ err.workspaceName }}</div>
                <div class="conflict-detail">
                  <Keycaps :hotkey="err.hotkey" size="sm" />
                  <span class="invalid-text">{{ err.message }}</span>
                </div>
              </div>
              <n-button size="tiny" secondary :focusable="false" @click="fixHotkey(err.workspaceId)">
                去修改
              </n-button>
            </div>
          </div>
        </section>

        <section class="group">
          <h3 class="group-title"><IconFiles /> 数据</h3>
          <div class="data-wrap">
            <div class="data-grid">
              <button class="data-btn" :disabled="exportBusy" @click="onExport">
                <span class="data-ic"><IconDownload /></span>
                <span>
                  <span class="data-title">导出配置</span>
                  <span class="data-sub">保存为 JSON 文件</span>
                </span>
              </button>
              <button class="data-btn" :disabled="importBusy" @click="onPickImport">
                <span class="data-ic"><IconUpload /></span>
                <span>
                  <span class="data-title">导入配置</span>
                  <span class="data-sub">先预览再确认</span>
                </span>
              </button>
            </div>
            <div class="dir-row">
              <button class="dir-btn" @click="openDir('config')">
                <IconFolderOpened />
                <span>打开配置目录</span>
              </button>
              <button class="dir-btn" @click="openDir('log')">
                <IconDocument />
                <span>打开日志目录</span>
              </button>
            </div>
            <div class="data-hint muted small">
              需要手工修改 config.json 时请先退出应用（V1 不监听外部修改，运行期间手改会被覆盖）。
            </div>
          </div>
        </section>
      </div>
    </n-drawer-content>
  </n-drawer>

  <n-modal
    v-model:show="confirmShow"
    preset="card"
    title="确认导入配置"
    style="width: 600px; max-width: 94vw"
    :bordered="false"
  >
    <div v-if="preview" class="import-preview">
      <div class="stat-grid">
        <div class="stat">
          <div class="stat-label">配置版本</div>
          <div class="stat-value">v{{ preview.version }}</div>
        </div>
        <div class="stat">
          <div class="stat-label">工作区</div>
          <div class="stat-value">{{ preview.workspaceCount }}</div>
        </div>
        <div class="stat">
          <div class="stat-label">动作总数</div>
          <div class="stat-value">{{ preview.actionCount }}</div>
        </div>
        <div class="stat" :class="{ danger: preview.invalidActionCount > 0 }">
          <div class="stat-label">失效动作</div>
          <div class="stat-value">{{ preview.invalidActionCount }}</div>
        </div>
      </div>

      <div class="preview-list">
        <div v-for="w in preview.workspaces" :key="w.id" class="preview-ws">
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
        <div v-if="preview.workspaces.length === 0" class="empty-line">该文件不包含任何工作区。</div>
      </div>

      <div class="import-mode">
        <div class="setting-label">导入模式</div>
        <n-radio-group v-model:value="importMode" class="mode-group">
          <n-radio value="merge">按 id 合并（id 相同的工作区会被替换）</n-radio>
          <n-radio value="replace">替换本机全部配置</n-radio>
        </n-radio-group>
      </div>

      <div class="import-note">
        <IconInfoFilled />
        <span>
          导入前会自动备份当前配置；导入不会自动运行任何动作。导入的脚本会在下次运行时在本机执行，请确认来源可信。
        </span>
      </div>
    </div>
    <template #footer>
      <div class="modal-footer">
        <n-button :focusable="false" @click="confirmShow = false">取消</n-button>
        <n-button class="wb-primary" :loading="importBusy" :focusable="false" @click="confirmImport">
          确认导入
        </n-button>
      </div>
    </template>
  </n-modal>
</template>

<style scoped>
.settings {
  display: flex;
  flex-direction: column;
  gap: 16px;
}
.group {
  background: var(--wb-surface);
  border: 1px solid var(--wb-border);
  border-radius: 14px;
  padding: 12px 14px 2px;
  display: flex;
  flex-direction: column;
}
.group-title {
  margin: 0 0 4px;
  padding: 0 2px 10px;
  display: flex;
  align-items: center;
  gap: 7px;
  font-size: 12px;
  font-weight: 700;
  letter-spacing: 0.4px;
  color: var(--wb-text-2);
  border-bottom: 1px solid var(--wb-border);
}
.group-title svg {
  font-size: 14px;
  color: var(--wb-accent);
}
.setting-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  padding: 12px 2px;
  border-bottom: 1px solid var(--wb-border);
}
.setting-row:last-child {
  border-bottom: none;
}
.setting-row.dimmed {
  opacity: 0.55;
}
.setting-text {
  min-width: 0;
}
.setting-label {
  font-size: 13px;
  font-weight: 600;
}
.small {
  font-size: 11.5px;
  line-height: 1.5;
  margin-top: 2px;
}
.group-body {
  padding: 10px 0 10px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.empty-line {
  font-size: 12px;
  color: var(--wb-text-dim);
  padding: 4px 2px;
}
.conflict-row {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 9px 10px;
  background: var(--wb-panel);
  border: 1px solid var(--wb-border);
  border-radius: 11px;
}
.conflict-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--wb-danger);
  flex: none;
  box-shadow: 0 0 0 3px var(--wb-danger-soft);
}
.conflict-info {
  flex: 1;
  min-width: 0;
}
.conflict-ws {
  font-size: 13px;
  font-weight: 600;
}
.conflict-detail {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 3px;
  font-size: 12px;
}
.data-wrap {
  padding: 10px 0 12px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.data-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 8px;
}
.data-btn {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 11px;
  border-radius: 11px;
  border: 1px solid var(--wb-border);
  background: var(--wb-panel);
  color: var(--wb-text);
  font-family: inherit;
  cursor: pointer;
  text-align: left;
  transition: border-color 0.15s ease, box-shadow 0.15s ease;
}
.data-btn:hover {
  border-color: var(--wb-accent);
  box-shadow: var(--wb-shadow-xs);
}
.data-btn:disabled {
  opacity: 0.55;
  cursor: default;
}
.data-ic {
  width: 30px;
  height: 30px;
  border-radius: 9px;
  background: var(--wb-accent-soft);
  color: var(--wb-accent);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 15px;
  flex: none;
}
.data-title {
  display: block;
  font-size: 13px;
  font-weight: 600;
  line-height: 1.3;
  color: var(--wb-text);
}
.data-sub {
  display: block;
  font-size: 11px;
  color: var(--wb-text-dim);
  margin-top: 1px;
}
.dir-row {
  display: flex;
  gap: 8px;
}
.dir-btn {
  flex: 1;
  height: 34px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  border-radius: 9px;
  border: 1px solid transparent;
  background: transparent;
  color: var(--wb-text-2);
  font-size: 12.5px;
  font-weight: 600;
  font-family: inherit;
  cursor: pointer;
  transition: background 0.15s ease, color 0.15s ease;
}
.dir-btn:hover {
  background: var(--wb-panel);
  color: var(--wb-accent);
  border-color: var(--wb-border);
}
.dir-btn svg {
  font-size: 14px;
}
.data-hint {
  padding: 0 2px;
}
.import-preview {
  display: flex;
  flex-direction: column;
  gap: 16px;
}
.stat-grid {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 8px;
}
.stat {
  background: var(--wb-surface);
  border: 1px solid var(--wb-border);
  border-radius: 12px;
  padding: 10px 12px;
}
.stat-label {
  font-size: 11.5px;
  color: var(--wb-text-dim);
  font-weight: 600;
}
.stat-value {
  font-size: 20px;
  font-weight: 700;
  letter-spacing: -0.4px;
  margin-top: 2px;
  line-height: 1.2;
}
.stat.danger .stat-value {
  color: var(--wb-danger);
}
.preview-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
  max-height: 240px;
  overflow-y: auto;
  padding-right: 2px;
}
.preview-ws {
  border: 1px solid var(--wb-border);
  border-radius: 12px;
  padding: 10px 12px;
  background: var(--wb-surface);
}
.preview-ws-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}
.preview-ws-name {
  font-weight: 600;
  font-size: 13px;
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
  font-weight: 600;
  color: var(--wb-text-dim);
  background: var(--wb-panel);
  border: 1px solid var(--wb-border);
  border-radius: 999px;
  padding: 1px 8px;
  line-height: 1.6;
}
.meta-pill.warn {
  color: var(--wb-warn);
  background: var(--wb-warn-soft);
  border-color: transparent;
}
.script-warn {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  margin-top: 8px;
  font-size: 12px;
  line-height: 1.5;
  color: var(--wb-warn);
  background: var(--wb-warn-soft);
  border-radius: 8px;
  padding: 6px 8px;
  word-break: break-word;
}
.script-warn svg {
  font-size: 14px;
  flex: none;
  margin-top: 1px;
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
  gap: 6px;
  font-size: 12px;
  line-height: 1.55;
  color: var(--wb-text-dim);
  background: var(--wb-surface);
  border: 1px solid var(--wb-border);
  border-radius: 10px;
  padding: 8px 10px;
}
.import-note svg {
  font-size: 14px;
  flex: none;
  margin-top: 1px;
  color: var(--wb-accent);
}
.modal-footer {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}
</style>

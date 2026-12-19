<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";
import { NButton, NInput, NInputNumber, NSelect, NSwitch } from "naive-ui";
import IconMonitor from "~icons/ep/monitor";
import IconLink from "~icons/ep/link";
import IconFolder from "~icons/ep/folder";
import IconDocument from "~icons/ep/document";
import IconClose from "~icons/ep/close";
import IconInfoFilled from "~icons/ep/info-filled";
import * as api from "../api/workbench";
import { pickExecutable, pickFolder } from "../../../api/app";
import { useWorkspaceStore } from "../stores/workspaceStore";
import { message } from "../../../utils/feedback";
import { newActionId } from "../../../utils/id";
import AppPickerModal from "./AppPickerModal.vue";
import type { ActionType, AppChoice, SingleInstanceMode, WindowState, WorkspaceAction } from "../types/workspace";

const props = defineProps<{
  show: boolean;
  workspaceId: string;
  initial: WorkspaceAction | null;
  isNew: boolean;
}>();

const emit = defineEmits<{
  (e: "update:show", v: boolean): void;
  (e: "saved"): void;
}>();

const store = useWorkspaceStore();

function emptyForm(type: ActionType = "app"): WorkspaceAction {
  return { id: newActionId(), name: "", type, enabled: true, delayBeforeMs: 0, singleInstance: "focus" };
}

const form = reactive<WorkspaceAction>(emptyForm());
const argsText = ref("");
const errors = reactive({ name: "", target: "", exe: "", script: "" });
const detectResult = ref("");
const saving = ref(false);
const appPickerOpen = ref(false);

const singleOptions = [
  { label: "已运行则聚焦（focus）", value: "focus" },
  { label: "已运行则跳过（skip）", value: "skip" },
  { label: "总是新开（new）", value: "new" },
];

const windowOptions = [
  { label: "正常", value: "normal" },
  { label: "最小化", value: "minimized" },
  { label: "最大化", value: "maximized" },
];

const typeLabel = computed(() => {
  const map: Record<string, string> = { app: "应用", url: "网址", folder: "文件夹", script: "PowerShell 脚本" };
  return map[form.type] ?? "未知类型";
});

const headIcon = computed(() => {
  switch (form.type) {
    case "app":
      return IconMonitor;
    case "url":
      return IconLink;
    case "folder":
      return IconFolder;
    case "script":
      return IconDocument;
    default:
      return IconInfoFilled;
  }
});

const headTileClass = computed(() => {
  switch (form.type) {
    case "app":
    case "url":
    case "folder":
    case "script":
      return `tile-${form.type}`;
    default:
      return "tile-unknown";
  }
});

function resetErrors() {
  errors.name = "";
  errors.target = "";
  errors.exe = "";
  errors.script = "";
}

watch(
  () => [props.show, props.initial] as const,
  ([show, initial]) => {
    if (!show) {
      appPickerOpen.value = false;
      return;
    }
    const src = initial ?? emptyForm();
    const clone = JSON.parse(JSON.stringify(src)) as WorkspaceAction;
    for (const k of Object.keys(form)) {
      delete (form as unknown as Record<string, unknown>)[k];
    }
    Object.assign(form, emptyForm(), clone);
    argsText.value = (form.args ?? []).join("\n");
    resetErrors();
    detectResult.value = "";
    // 新建应用动作时直接打开「选择应用」弹窗，避免再弹系统文件选择框
    appPickerOpen.value = props.isNew && form.type === "app";
  },
  { immediate: true },
);

function close() {
  emit("update:show", false);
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

async function applyAppChoice(app: AppChoice) {
  form.exePath = app.exePath;
  form.iconPath = app.iconPath || app.exePath;
  if (!form.name.trim()) form.name = app.name.trim();
  form.workingDir = app.workingDir ?? "";
  form.processName = app.processName ?? fileStem(app.exePath);
  errors.exe = "";
  appPickerOpen.value = false;
  // 新建应用动作：选中应用后直接加入动作清单，无需再点保存
  if (props.isNew && form.type === "app") {
    await save();
  }
}

async function pickExe() {
  try {
    const p = await pickExecutable();
    if (!p) return;
    form.exePath = p;
    form.iconPath = p;
    if (!form.name.trim()) form.name = fileStem(p);
    if (!form.workingDir?.trim()) form.workingDir = parentDir(p);
    const ext = extOf(p);
    if (["exe", "bat", "cmd", "com"].includes(ext)) form.processName = fileStem(p);
    errors.exe = "";
    if (props.isNew && form.type === "app") {
      await save();
    }
  } catch (e) {
    message.error(api.toApiError(e).message);
  }
}

async function pickWorkingDir() {
  try {
    const p = await pickFolder();
    if (p) form.workingDir = p;
  } catch (e) {
    message.error(api.toApiError(e).message);
  }
}

async function pickTargetFolder() {
  try {
    const p = await pickFolder();
    if (!p) return;
    form.target = p;
    if (!form.name.trim()) form.name = baseName(p);
    errors.target = "";
  } catch (e) {
    message.error(api.toApiError(e).message);
  }
}

async function detect() {
  if (props.isNew) {
    detectResult.value = "新动作保存后才能检测进程状态";
    return;
  }
  if (!props.workspaceId) return;
  try {
    const res = await api.detectActionState(props.workspaceId, form.id);
    if (res.state === "running") {
      detectResult.value = `正在运行（PID ${res.pid}${res.windowTitle ? `，窗口：${res.windowTitle}` : ""}）`;
    } else if (res.state === "notRunning") {
      detectResult.value = "未检测到运行中的进程";
    } else if (res.state === "notApplicable") {
      detectResult.value = res.reason;
    } else {
      detectResult.value = res.message;
    }
  } catch (e) {
    detectResult.value = api.toApiError(e).message;
  }
}

function normalizeUrl() {
  let t = (form.target ?? "").trim();
  if (!t) return;
  if (!/^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(t)) t = "https://" + t;
  form.target = t;
}

function validate(): boolean {
  resetErrors();
  let ok = true;
  if (!form.name.trim()) {
    errors.name = "请输入动作名称";
    ok = false;
  }
  if (form.type === "app") {
    if (!form.exePath?.trim()) {
      errors.exe = "请选择可执行文件";
      ok = false;
    }
  } else if (form.type === "url") {
    normalizeUrl();
    const t = (form.target ?? "").trim();
    if (!t) {
      errors.target = "请输入网址";
      ok = false;
    } else if (!/^https?:\/\//i.test(t)) {
      errors.target = "网址必须以 http:// 或 https:// 开头";
      ok = false;
    }
  } else if (form.type === "folder") {
    if (!form.target?.trim()) {
      errors.target = "请选择文件夹";
      ok = false;
    }
  } else if (form.type === "script") {
    if (!form.scriptContent?.trim()) {
      errors.script = "脚本内容不能为空";
      ok = false;
    }
  }
  return ok;
}

async function save() {
  if (!validate()) return;
  // 基于原对象展开合并，保留后端返回的未知字段
  const payload: WorkspaceAction = {
    ...form,
    name: form.name.trim(),
    note: form.note?.trim() || undefined,
    delayBeforeMs: Math.max(0, Number(form.delayBeforeMs) || 0),
  };
  if (form.type === "app") {
    payload.exePath = form.exePath?.trim() || undefined;
    payload.args = argsText.value.split(/\r?\n/).filter((line) => line.length > 0);
    payload.workingDir = form.workingDir?.trim() || undefined;
    payload.processName = form.processName?.trim() || undefined;
    payload.runAsAdmin = !!form.runAsAdmin;
    payload.windowState = (form.windowState ?? "normal") as WindowState;
    payload.singleInstance = (form.singleInstance ?? "focus") as SingleInstanceMode;
  } else if (form.type === "url" || form.type === "folder") {
    payload.target = form.target?.trim() || undefined;
  } else if (form.type === "script") {
    payload.scriptTimeoutMs = Math.max(1000, Number(form.scriptTimeoutMs) || 60000);
  }

  saving.value = true;
  try {
    if (props.isNew) {
      await store.addAction(props.workspaceId, payload);
    } else {
      await store.updateAction(props.workspaceId, payload);
    }
    emit("saved");
    close();
  } catch {
    // store 已提示
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <aside v-if="show" class="action-drawer">
    <header class="drawer-head">
      <div class="drawer-head-left">
        <div class="head-tile" :class="headTileClass"><component :is="headIcon" /></div>
        <div class="head-text">
          <div class="drawer-title">{{ isNew ? "添加动作" : "编辑动作" }}</div>
          <div class="drawer-sub">{{ typeLabel }}</div>
        </div>
      </div>
      <button class="close-btn" title="关闭" @click="close"><IconClose /></button>
    </header>

    <div class="drawer-body">
      <div class="field">
        <label class="label">名称 <span class="req">*</span></label>
        <n-input v-model:value="form.name" placeholder="显示名称" maxlength="60" clearable />
        <div v-if="errors.name" class="invalid-text">{{ errors.name }}</div>
      </div>

      <!-- app -->
      <template v-if="form.type === 'app'">
        <div class="field">
          <label class="label">可执行文件 / 快捷方式 <span class="req">*</span></label>
          <n-input v-model:value="form.exePath" placeholder="C:\Program Files\...\Code.exe" clearable />
          <div class="row-actions">
            <n-button size="tiny" secondary :focusable="false" @click="appPickerOpen = true">选择应用</n-button>
            <n-button size="tiny" secondary :focusable="false" @click="pickExe">浏览文件</n-button>
          </div>
          <div v-if="errors.exe" class="invalid-text">{{ errors.exe }}</div>
        </div>

        <div class="field">
          <label class="label">启动参数（每行一个参数）</label>
          <n-input
            v-model:value="argsText"
            type="textarea"
            :autosize="{ minRows: 2, maxRows: 5 }"
            placeholder="每行一个参数，例如：\nD:\projects\demo\n--new-window"
          />
        </div>

        <div class="field">
          <label class="label">工作目录</label>
          <n-input v-model:value="form.workingDir" placeholder="留空则取目标所在目录" clearable />
          <div class="row-actions">
            <n-button size="tiny" secondary :focusable="false" @click="pickWorkingDir">选择文件夹</n-button>
          </div>
        </div>

        <div class="field">
          <label class="label">进程名（用于检测是否已运行）</label>
          <div class="inline-row">
            <n-input v-model:value="form.processName" placeholder="默认取 exe 文件名（不含扩展名）" clearable />
            <n-button size="medium" secondary :focusable="false" @click="detect">检测</n-button>
          </div>
          <div v-if="detectResult" class="detect-result">
            <IconInfoFilled />
            <span>{{ detectResult }}</span>
          </div>
        </div>

        <div class="field">
          <label class="label">单实例策略</label>
          <n-select
            :value="form.singleInstance ?? 'focus'"
            :options="singleOptions"
            @update:value="(v: string) => (form.singleInstance = v as SingleInstanceMode)"
          />
          <div class="muted small">仅应用类型生效；网址、文件夹、脚本会忽略此设置。</div>
        </div>

        <div class="field">
          <label class="label">窗口状态</label>
          <n-select
            :value="form.windowState ?? 'normal'"
            :options="windowOptions"
            @update:value="(v: string) => (form.windowState = v as WindowState)"
          />
        </div>

        <div class="switch-card">
          <div class="switch-text">
            <div class="switch-label">标记为需要管理员权限</div>
            <div class="muted small">V1 不支持自动提权，仅作界面标记与提示；目标程序要求提权时按权限不足提示。</div>
          </div>
          <n-switch :value="!!form.runAsAdmin" :focusable="false" @update:value="(v: boolean) => (form.runAsAdmin = v)" />
        </div>
      </template>

      <!-- url -->
      <template v-else-if="form.type === 'url'">
        <div class="field">
          <label class="label">网址 <span class="req">*</span></label>
          <n-input v-model:value="form.target" placeholder="https://example.com" clearable @blur="normalizeUrl" />
          <div v-if="errors.target" class="invalid-text">{{ errors.target }}</div>
          <div class="muted small">只支持 http:// 或 https://；未写协议时自动补 https://。</div>
        </div>
      </template>

      <!-- folder -->
      <template v-else-if="form.type === 'folder'">
        <div class="field">
          <label class="label">文件夹路径 <span class="req">*</span></label>
          <n-input v-model:value="form.target" placeholder="D:\projects\demo" clearable />
          <div class="row-actions">
            <n-button size="tiny" secondary :focusable="false" @click="pickTargetFolder">选择文件夹</n-button>
          </div>
          <div v-if="errors.target" class="invalid-text">{{ errors.target }}</div>
        </div>
      </template>

      <!-- script -->
      <template v-else-if="form.type === 'script'">
        <div class="field">
          <label class="label">PowerShell 脚本 <span class="req">*</span></label>
          <n-input
            v-model:value="form.scriptContent"
            type="textarea"
            class="script-editor"
            :autosize="{ minRows: 6, maxRows: 16 }"
            placeholder="docker compose -f D:\projects\demo\docker-compose.yml up -d"
          />
          <div v-if="errors.script" class="invalid-text">{{ errors.script }}</div>
          <div class="muted small">
            脚本同步执行：等待退出或超时，超时 / 取消会终止整棵进程树。常驻进程请在脚本里用 Start-Process 脱离。
          </div>
        </div>
        <div class="field">
          <label class="label">超时时间（毫秒）</label>
          <n-input-number
            :value="form.scriptTimeoutMs ?? 60000"
            :min="1000"
            :max="3600000"
            :step="5000"
            style="width: 100%"
            @update:value="(v: number | null) => (form.scriptTimeoutMs = v ?? 60000)"
          />
        </div>
      </template>

      <div v-else class="unknown-type">未知类型「{{ form.type }}」，运行时将被跳过。</div>

      <div class="section-title"><span>执行参数</span></div>
      <div class="field">
        <label class="label">执行前延迟（毫秒）</label>
        <n-input-number
          :value="form.delayBeforeMs"
          :min="0"
          :max="600000"
          :step="500"
          style="width: 100%"
          @update:value="(v: number | null) => (form.delayBeforeMs = v ?? 0)"
        />
      </div>
      <div class="field">
        <label class="label">备注</label>
        <n-input v-model:value="form.note" type="textarea" :autosize="{ minRows: 2, maxRows: 4 }" placeholder="可选备注" />
      </div>
    </div>

    <footer class="drawer-foot">
      <n-button class="cancel-btn" :focusable="false" @click="close">取消</n-button>
      <n-button class="wb-primary save-btn" :loading="saving" :focusable="false" @click="save">保存</n-button>
    </footer>

    <AppPickerModal v-model:show="appPickerOpen" @pick="applyAppChoice" />
  </aside>
</template>

<style scoped>
.action-drawer {
  width: var(--wb-drawer-width);
  flex: none;
  display: flex;
  flex-direction: column;
  background: var(--wb-panel);
  border-left: 1px solid var(--wb-border);
  min-height: 0;
  height: 100%;
  box-shadow: -18px 0 44px -34px rgba(16, 24, 40, 0.35);
  animation: wb-slide-in-right 0.2s ease;
  z-index: 8;
}
@media (max-width: 1000px) {
  .action-drawer {
    position: absolute;
    right: 0;
    top: 0;
    bottom: 0;
    z-index: 30;
    box-shadow: var(--wb-shadow-lg);
  }
}
.drawer-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 16px 18px;
  border-bottom: 1px solid var(--wb-border);
  flex: none;
}
.drawer-head-left {
  display: flex;
  align-items: center;
  gap: 11px;
  min-width: 0;
}
.head-tile {
  width: 38px;
  height: 38px;
  border-radius: 11px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 19px;
  flex: none;
}
.tile-app {
  background: var(--wb-accent-soft);
  color: var(--wb-accent);
}
.tile-url {
  background: var(--wb-cyan-soft);
  color: var(--wb-cyan);
}
.tile-folder {
  background: var(--wb-warn-soft);
  color: var(--wb-warn);
}
.tile-script {
  background: var(--wb-violet-soft);
  color: var(--wb-violet);
}
.tile-unknown {
  background: var(--wb-surface);
  color: var(--wb-text-dim);
}
.head-text {
  min-width: 0;
}
.drawer-title {
  font-size: 15px;
  font-weight: 700;
  letter-spacing: -0.1px;
  line-height: 1.25;
}
.drawer-sub {
  font-size: 12px;
  color: var(--wb-text-dim);
  margin-top: 1px;
}
.close-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 30px;
  height: 30px;
  border: none;
  background: transparent;
  color: var(--wb-text-dim);
  border-radius: 9px;
  cursor: pointer;
  font-size: 15px;
  padding: 0;
  flex: none;
  transition: background 0.15s ease, color 0.15s ease;
}
.close-btn:hover {
  background: var(--wb-surface);
  color: var(--wb-text);
}
.drawer-body {
  flex: 1;
  overflow-y: auto;
  padding: 18px 20px 24px;
  display: flex;
  flex-direction: column;
  gap: 15px;
  min-height: 0;
}
.field {
  display: flex;
  flex-direction: column;
  gap: 7px;
}
.label {
  font-size: 12px;
  font-weight: 700;
  color: var(--wb-text-dim);
  letter-spacing: 0.3px;
}
.req {
  color: var(--wb-danger);
}
.row-actions {
  display: flex;
  justify-content: flex-start;
  gap: 8px;
}
.inline-row {
  display: flex;
  gap: 8px;
  align-items: center;
}
.inline-row > :first-child {
  flex: 1;
  min-width: 0;
}
.detect-result {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  font-size: 12px;
  line-height: 1.5;
  color: var(--wb-accent);
  background: var(--wb-accent-softer);
  border: 1px solid var(--wb-accent-soft);
  border-radius: 9px;
  padding: 7px 10px;
}
.detect-result svg {
  font-size: 14px;
  flex: none;
  margin-top: 1px;
}
.switch-card {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  background: var(--wb-surface);
  border: 1px solid var(--wb-border);
  border-radius: 12px;
  padding: 11px 12px;
}
.switch-text {
  min-width: 0;
}
.switch-label {
  font-size: 13px;
  font-weight: 600;
}
.small {
  font-size: 11.5px;
  line-height: 1.55;
  margin-top: 2px;
}
.section-title {
  display: flex;
  align-items: center;
  gap: 10px;
  font-size: 12px;
  font-weight: 700;
  letter-spacing: 0.4px;
  color: var(--wb-text-dim);
  padding-top: 8px;
}
.section-title::before,
.section-title::after {
  content: "";
  height: 1px;
  background: var(--wb-border);
}
.section-title::before {
  width: 14px;
}
.section-title::after {
  flex: 1;
}
.unknown-type {
  font-size: 12px;
  color: var(--wb-warn);
  background: var(--wb-warn-soft);
  padding: 9px 11px;
  border-radius: 10px;
}
.script-editor :deep(textarea) {
  font-family: var(--wb-font-mono);
  font-size: 12.5px;
  line-height: 1.6;
}
.drawer-foot {
  flex: none;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 13px 20px;
  border-top: 1px solid var(--wb-border);
  background: var(--wb-panel);
}
.cancel-btn {
  flex: none;
}
.save-btn {
  flex: 1;
}
</style>

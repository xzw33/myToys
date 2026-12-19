<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";
import { NModal, NInput, NButton } from "naive-ui";
import HotkeyRecorder from "../../../components/HotkeyRecorder.vue";
import { useWorkspaceStore } from "../stores/workspaceStore";
import { useAppStore } from "../../../stores/appStore";
import type { Workspace } from "../types/workspace";

const props = defineProps<{ show: boolean; workspace: Workspace | null }>();
const emit = defineEmits<{
  (e: "update:show", v: boolean): void;
  (e: "saved", ws: Workspace): void;
}>();

const store = useWorkspaceStore();
const appStore = useAppStore();
const form = reactive({ name: "", icon: "", color: "", hotkey: "" });
const saving = ref(false);

const EMOJIS = ["💻", "📝", "🎨", "📊", "🔧", "🌐", "🎮", "📁", "🚀", "🧪", "💬", "🎵"];
const COLORS = ["#4f6ef7", "#17976a", "#d98a1c", "#e5484d", "#7c5cf0", "#0e9bb5", "#d6528a"];

watch(
  () => [props.show, props.workspace] as const,
  ([show, w]) => {
    if (show && w) {
      form.name = w.name;
      form.icon = w.icon ?? "";
      form.color = w.color ?? "";
      form.hotkey = w.hotkey ?? "";
    }
  },
  { immediate: true },
);

const nameError = computed(() => (props.show && !form.name.trim() ? "请输入工作区名称" : ""));
const duplicateName = computed(() =>
  store.hotkeyDuplicateOf(props.workspace?.id ?? null, form.hotkey || undefined),
);
const duplicateText = computed(() =>
  duplicateName.value ? `与工作区「${duplicateName.value}」重复，不能保存` : "",
);
const hotkeyError = computed(() => {
  if (!props.workspace || !form.hotkey) return "";
  const err = appStore
    .hotkeyErrorsForWorkspace(props.workspace.id)
    .find((e) => e.hotkey === form.hotkey && (e.code === "HOTKEY_CONFLICT" || e.code === "HOTKEY_INVALID"));
  if (!err) return "";
  return err.code === "HOTKEY_CONFLICT" ? "该快捷键已被占用，请换一个" : "快捷键格式无效";
});
const canSave = computed(() => !!props.workspace && !!form.name.trim() && !duplicateName.value);

function pickIcon(icon: string) {
  form.icon = form.icon === icon ? "" : icon;
}

async function save() {
  if (!props.workspace || !canSave.value) return;
  const payload: Workspace = {
    ...props.workspace,
    name: form.name.trim(),
    icon: form.icon.trim() || undefined,
    color: form.color || undefined,
    hotkey: form.hotkey || undefined,
  };
  saving.value = true;
  try {
    await store.saveWorkspaceMeta(payload);
    emit("saved", payload);
    emit("update:show", false);
  } catch {
    // store 已提示
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <n-modal
    :show="show"
    preset="card"
    title="编辑工作区"
    style="width: 500px; max-width: 92vw"
    :mask-closable="true"
    :bordered="false"
    @update:show="(v: boolean) => emit('update:show', v)"
  >
    <div class="form">
      <div class="field">
        <label class="label">名称</label>
        <n-input v-model:value="form.name" placeholder="例如：编码工作区" maxlength="40" clearable />
        <div v-if="nameError" class="invalid-text">{{ nameError }}</div>
      </div>

      <div class="field">
        <label class="label">图标</label>
        <div class="emoji-grid">
          <button
            v-for="e in EMOJIS"
            :key="e"
            type="button"
            class="emoji-btn"
            :class="{ active: form.icon === e }"
            @click="pickIcon(e)"
          >
            {{ e }}
          </button>
        </div>
        <n-input v-model:value="form.icon" placeholder="也可以直接输入 emoji" maxlength="8" clearable />
      </div>

      <div class="field">
        <label class="label">颜色</label>
        <div class="color-row">
          <button
            v-for="c in COLORS"
            :key="c"
            type="button"
            class="color-dot"
            :class="{ active: form.color === c }"
            :style="{ background: c }"
            :title="c"
            @click="form.color = c"
          />
          <button type="button" class="color-clear" @click="form.color = ''">清除</button>
        </div>
      </div>

      <div class="field">
        <label class="label">全局快捷键</label>
        <HotkeyRecorder v-model="form.hotkey" :invalid="!!duplicateText || !!hotkeyError" />
        <div v-if="duplicateText" class="invalid-text">{{ duplicateText }}</div>
        <div v-else-if="hotkeyError" class="invalid-text">{{ hotkeyError }}</div>
        <div v-else class="muted hint">至少一个修饰键 + 主键，例如 Ctrl + Alt + 1；应用隐藏时也生效</div>
      </div>
    </div>

    <template #footer>
      <div class="dialog-footer">
        <n-button :focusable="false" @click="emit('update:show', false)">取消</n-button>
        <n-button class="wb-primary" :disabled="!canSave" :loading="saving" :focusable="false" @click="save">
          保存
        </n-button>
      </div>
    </template>
  </n-modal>
</template>

<style scoped>
.form {
  display: flex;
  flex-direction: column;
  gap: 18px;
}
.field {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.label {
  font-size: 12px;
  font-weight: 700;
  color: var(--wb-text-dim);
  letter-spacing: 0.3px;
}
.emoji-grid {
  display: grid;
  grid-template-columns: repeat(6, 1fr);
  gap: 8px;
}
.emoji-btn {
  height: 42px;
  font-size: 20px;
  line-height: 1;
  border: 1px solid transparent;
  background: var(--wb-surface);
  border-radius: 11px;
  cursor: pointer;
  padding: 0;
  transition: all 0.14s ease;
}
.emoji-btn:hover {
  border-color: var(--wb-border-strong);
  background: var(--wb-surface-2);
}
.emoji-btn.active {
  border-color: var(--wb-accent);
  background: var(--wb-accent-soft);
  box-shadow: 0 0 0 3px var(--wb-accent-softer);
}
.color-row {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 4px 2px;
}
.color-dot {
  width: 26px;
  height: 26px;
  border-radius: 50%;
  border: none;
  cursor: pointer;
  padding: 0;
  transition: transform 0.12s ease, box-shadow 0.12s ease;
}
.color-dot:hover {
  transform: scale(1.1);
}
.color-dot.active {
  box-shadow: 0 0 0 2px var(--wb-panel), 0 0 0 4px var(--wb-accent);
}
.color-clear {
  margin-left: 6px;
  border: none;
  background: transparent;
  color: var(--wb-text-dim);
  font-size: 12.5px;
  font-family: inherit;
  cursor: pointer;
  padding: 4px 6px;
  border-radius: 6px;
}
.color-clear:hover {
  color: var(--wb-text);
  background: var(--wb-surface);
}
.hint {
  font-size: 12px;
  line-height: 1.5;
}
.dialog-footer {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}
</style>

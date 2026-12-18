<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from "vue";
import IconKey from "~icons/ep/key";
import Keycaps from "./Keycaps.vue";
import { hotkeyFromEvent } from "../utils/hotkey";

const props = defineProps<{ modelValue?: string; placeholder?: string; invalid?: boolean }>();
const emit = defineEmits<{
  (e: "update:modelValue", v: string | undefined): void;
  (e: "recording", v: boolean): void;
}>();

const recording = ref(false);
const hint = ref("");
const hasValue = computed(() => !!props.modelValue);

function start() {
  hint.value = "";
  recording.value = true;
  emit("recording", true);
  window.addEventListener("keydown", onKeydown, true);
}

function stop() {
  if (!recording.value) return;
  recording.value = false;
  hint.value = "";
  emit("recording", false);
  window.removeEventListener("keydown", onKeydown, true);
}

function toggle() {
  if (recording.value) stop();
  else start();
}

function onKeydown(e: KeyboardEvent) {
  if (!recording.value) return;
  e.preventDefault();
  e.stopPropagation();
  if (e.key === "Escape") {
    stop();
    return;
  }
  if (e.key === "Backspace" || e.key === "Delete") {
    emit("update:modelValue", undefined);
    hint.value = "";
    stop();
    return;
  }
  const res = hotkeyFromEvent(e);
  if (res.error) {
    hint.value = res.error;
    return;
  }
  if (!res.hotkey) {
    hint.value = "继续按下主键…";
    return;
  }
  emit("update:modelValue", res.hotkey);
  stop();
}

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKeydown, true);
});
</script>

<template>
  <div class="hotkey-recorder">
    <button
      type="button"
      class="recorder-box"
      :class="{ recording, invalid: props.invalid, filled: hasValue }"
      @click="toggle"
    >
      <template v-if="recording">
        <span class="rec-dot" />
        <span class="rec-text">请按下快捷键…</span>
        <span class="rec-sub">Esc 取消 · Backspace 清空</span>
      </template>
      <template v-else-if="hasValue">
        <Keycaps :hotkey="modelValue" size="md" />
        <span class="edit-tip">点击重新录入</span>
      </template>
      <template v-else>
        <IconKey class="key-icon" />
        <span class="placeholder">{{ placeholder ?? "点击录入快捷键" }}</span>
      </template>
    </button>
    <div v-if="recording && hint" class="hint">{{ hint }}</div>
  </div>
</template>

<style scoped>
.hotkey-recorder {
  width: 100%;
}
.recorder-box {
  width: 100%;
  min-height: 42px;
  padding: 6px 12px;
  display: flex;
  align-items: center;
  gap: 8px;
  border-radius: 10px;
  border: 1px solid var(--wb-border-strong);
  background: var(--wb-panel);
  color: var(--wb-text);
  font-family: inherit;
  font-size: 13px;
  cursor: pointer;
  text-align: left;
  transition: border-color 0.15s ease, box-shadow 0.15s ease, background 0.15s ease;
}
.recorder-box:hover {
  border-color: var(--wb-accent);
}
.recorder-box.recording {
  border-color: var(--wb-accent);
  background: var(--wb-accent-softer);
  box-shadow: 0 0 0 3px var(--wb-accent-soft);
}
.recorder-box.invalid {
  border-color: var(--wb-danger-border);
  box-shadow: 0 0 0 3px var(--wb-danger-soft);
}
.key-icon {
  font-size: 16px;
  color: var(--wb-text-dim);
  flex: none;
}
.placeholder {
  color: var(--wb-text-dim);
}
.edit-tip {
  margin-left: auto;
  font-size: 11.5px;
  color: var(--wb-text-dim);
  white-space: nowrap;
}
.rec-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--wb-accent);
  flex: none;
  animation: wb-breathe 1.2s ease-in-out infinite;
}
.rec-text {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--wb-accent);
  white-space: nowrap;
}
.rec-sub {
  margin-left: auto;
  font-size: 11px;
  color: var(--wb-text-dim);
  white-space: nowrap;
}
.hint {
  margin-top: 5px;
  font-size: 12px;
  color: var(--wb-warn);
}
</style>

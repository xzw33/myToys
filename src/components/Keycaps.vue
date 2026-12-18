<script setup lang="ts">
import { computed } from "vue";
import { formatHotkey } from "../utils/hotkey";

const props = defineProps<{ hotkey?: string | null; size?: "sm" | "md" }>();

const tokens = computed(() => {
  const f = formatHotkey(props.hotkey);
  return f ? f.split(" + ") : [];
});
</script>

<template>
  <span v-if="tokens.length" class="keycaps" :class="size ?? 'sm'">
    <kbd v-for="(t, i) in tokens" :key="i" class="keycap">{{ t }}</kbd>
  </span>
</template>

<style scoped>
.keycaps {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  min-width: 0;
  overflow: hidden;
  max-width: 100%;
}
.keycap {
  font-family: var(--wb-font-mono);
  font-weight: 600;
  line-height: 1;
  border-radius: 5px;
  background: var(--wb-surface);
  border: 1px solid var(--wb-border);
  border-bottom-width: 2px;
  color: var(--wb-text-2);
  white-space: nowrap;
  flex: none;
}
.keycaps.sm .keycap {
  font-size: 10px;
  padding: 2px 5px;
}
.keycaps.md .keycap {
  font-size: 11.5px;
  padding: 4px 7px;
  border-radius: 6px;
}
</style>

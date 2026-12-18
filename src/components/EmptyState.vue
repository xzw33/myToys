<script setup lang="ts">
import IconFolderOpened from "~icons/ep/folder-opened";

defineProps<{ title: string; description?: string; compact?: boolean }>();
</script>

<template>
  <div class="empty-state" :class="{ compact }">
    <div class="empty-orb">
      <slot name="icon"><IconFolderOpened /></slot>
    </div>
    <div class="empty-title">{{ title }}</div>
    <div v-if="description" class="empty-desc">{{ description }}</div>
    <div v-if="$slots.default" class="empty-actions">
      <slot />
    </div>
  </div>
</template>

<style scoped>
.empty-state {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  padding: 56px 24px;
  text-align: center;
  color: var(--wb-text-dim);
  animation: wb-fade-in 0.25s ease;
}
.empty-state.compact {
  padding: 40px 16px 28px;
}
.empty-orb {
  width: 84px;
  height: 84px;
  border-radius: 50%;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 36px;
  color: var(--wb-accent);
  background: radial-gradient(circle at 32% 28%, var(--wb-accent-soft), var(--wb-accent-softer) 62%, transparent 100%);
  border: 1px solid var(--wb-border);
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.35), 0 14px 30px -18px var(--wb-accent-glow);
  margin-bottom: 8px;
}
.empty-state.compact .empty-orb {
  width: 62px;
  height: 62px;
  font-size: 27px;
  margin-bottom: 4px;
}
.empty-title {
  font-size: 15px;
  font-weight: 700;
  color: var(--wb-text);
  letter-spacing: -0.1px;
}
.empty-desc {
  max-width: 360px;
  font-size: 13px;
  line-height: 1.7;
}
.empty-actions {
  margin-top: 10px;
}
</style>

<script lang="ts">
import * as api from "../api/workbench";

// 图标请求串行执行，避免展开列表时大量并发调用
let iconQueue: Promise<unknown> = Promise.resolve();
function requestIcon(path: string): Promise<string | null> {
  const task = iconQueue.then(() => api.getAppIcon(path));
  iconQueue = task.catch(() => undefined);
  return task;
}
</script>

<script setup lang="ts">
import { onMounted, ref, watch } from "vue";

const props = defineProps<{
  path: string;
  fallback: string;
  active?: boolean;
}>();

const iconUrl = ref<string | null>(null);
let token = 0;

async function loadIcon(): Promise<void> {
  if (!props.path) return;
  const myToken = ++token;
  try {
    const url = await requestIcon(props.path);
    if (myToken !== token) return;
    if (url) iconUrl.value = url;
  } catch {
    // 图标读取失败时保留首字母占位
  }
}

onMounted(() => {
  void loadIcon();
});

watch(
  () => props.path,
  () => {
    token += 1;
    iconUrl.value = null;
    void loadIcon();
  },
);
</script>

<template>
  <span class="app-avatar" :class="{ active }">
    <img v-if="iconUrl" :src="iconUrl" alt="" draggable="false" />
    <template v-else>{{ fallback }}</template>
  </span>
</template>

<style scoped>
.app-avatar {
  width: 32px;
  height: 32px;
  border-radius: 9px;
  background: var(--wb-surface);
  color: var(--wb-text-2);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 14px;
  font-weight: 700;
  flex: none;
  overflow: hidden;
}
.app-avatar.active {
  background: var(--wb-accent-soft);
  color: var(--wb-accent);
}
.app-avatar img {
  width: 26px;
  height: 26px;
  object-fit: contain;
  display: block;
}
</style>

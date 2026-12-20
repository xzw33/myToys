<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted } from "vue";
import { NAlert } from "naive-ui";
import { useRouter } from "vue-router";
import SideMenu from "./SideMenu.vue";
import UpdateModal from "../components/UpdateModal.vue";
import { useAppStore } from "../stores/appStore";
import { useUpdateStore } from "../stores/updateStore";
import { onOpenSettings } from "../api/events";

const appStore = useAppStore();
const updateStore = useUpdateStore();
const router = useRouter();
let unlistenOpenSettings: (() => void) | null = null;
let autoCheckTimer: number | null = null;

onMounted(async () => {
  void updateStore.initVersion();
  unlistenOpenSettings = await onOpenSettings(() => {
    if (router.currentRoute.value.path !== "/settings") void router.push("/settings");
  });
  if (!import.meta.env.DEV && appStore.settings?.autoCheckUpdate !== false) {
    autoCheckTimer = window.setTimeout(() => {
      autoCheckTimer = null;
      void updateStore.checkForUpdate({ silent: true, showModal: true });
    }, 3000);
  }
});

onBeforeUnmount(() => {
  if (unlistenOpenSettings) unlistenOpenSettings();
  if (autoCheckTimer !== null) window.clearTimeout(autoCheckTimer);
});

const appResetText = computed(() => {
  const n = appStore.resetNotice;
  if (!n) return "";
  const prefix =
    n.reason === "newerVersion"
      ? "配置来自更新版本的 myToys，请先升级"
      : "配置文件无法读取，已使用默认配置";
  return prefix + "。原文件已另存为：" + n.backupPath;
});
</script>

<template>
  <div class="app-shell">
    <SideMenu />
    <main class="shell-content">
      <n-alert
        v-if="appStore.resetNotice"
        type="warning"
        closable
        class="app-reset-alert"
        @close="appStore.setResetNotice(null)"
      >
        {{ appResetText }}
      </n-alert>
      <router-view v-slot="{ Component }">
        <keep-alive>
          <component :is="Component" />
        </keep-alive>
      </router-view>
    </main>
    <UpdateModal />
  </div>
</template>

<style scoped>
.app-shell {
  display: flex;
  height: 100vh;
  width: 100vw;
  background: var(--wb-bg);
  overflow: hidden;
}
.shell-content {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--wb-bg);
}
.app-reset-alert {
  flex: none;
}
</style>

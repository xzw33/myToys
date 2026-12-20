<script setup lang="ts">
import { computed } from "vue";
import { useRoute, useRouter } from "vue-router";
import IconSetting from "~icons/ep/setting";
import { useAppStore } from "../stores/appStore";
import { useUpdateStore } from "../stores/updateStore";

const route = useRoute();
const router = useRouter();
const app = useAppStore();
const updateStore = useUpdateStore();

const modules = computed(() => app.modules);
const isSettings = computed(() => route.path === "/settings");
const activeModuleId = computed(() => {
  const fromRoute = route.meta.moduleId;
  return typeof fromRoute === "string" ? fromRoute : "";
});

function go(path: string) {
  if (route.path !== path) void router.push(path);
}
</script>

<template>
  <aside class="side-menu">
    <div class="brand">
      <div class="brand-mark">T</div>
      <div class="brand-text">
        <span class="brand-name">myToys</span>
        <span class="brand-sub">桌面工具箱</span>
      </div>
    </div>

    <nav class="nav" aria-label="主导航">
      <button
        type="button"
        class="nav-item"
        :class="{ active: isSettings }"
        data-nav="settings"
        title="常规设置"
        @click="go('/settings')"
      >
        <span class="nav-icon"><IconSetting /></span>
        <span class="nav-label">常规设置</span>
      </button>

      <div class="nav-divider" />
      <div class="nav-caption">工具</div>

      <button
        v-for="m in modules"
        :key="m.id"
        type="button"
        class="nav-item"
        :class="{ active: activeModuleId === m.id }"
        :data-module="m.id"
        :title="m.description"
        @click="go('/' + m.id)"
      >
        <span class="nav-icon"><component :is="m.icon" /></span>
        <span class="nav-label">{{ m.name }}</span>
      </button>
    </nav>

    <div class="side-foot">myToys v{{ updateStore.currentVersion || "1.0.0" }}</div>
  </aside>
</template>

<style scoped>
.side-menu {
  width: 220px;
  flex: none;
  height: 100%;
  display: flex;
  flex-direction: column;
  background: var(--wb-sidebar);
  border-right: 1px solid var(--wb-border);
  overflow: hidden;
}
.brand {
  height: 64px;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 0 18px;
  flex: none;
}
.brand-mark {
  width: 30px;
  height: 30px;
  border-radius: 8px;
  background: var(--wb-gradient-primary);
  color: #fff;
  font-weight: 800;
  font-size: 15px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex: none;
  box-shadow: 0 6px 14px -6px var(--wb-accent-glow);
}
.brand-text {
  display: flex;
  flex-direction: column;
  line-height: 1.15;
  min-width: 0;
}
.brand-name {
  font-size: 14.5px;
  font-weight: 700;
  letter-spacing: -0.2px;
}
.brand-sub {
  font-size: 11px;
  color: var(--wb-text-dim);
}
.nav {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 6px 10px 12px;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.nav-divider {
  height: 1px;
  background: var(--wb-border);
  margin: 10px 6px;
}
.nav-caption {
  padding: 2px 10px 6px;
  font-size: 11px;
  font-weight: 700;
  letter-spacing: 0.6px;
  color: var(--wb-text-dim);
}
.nav-item {
  width: 100%;
  height: 38px;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 0 10px;
  border: 1px solid transparent;
  border-radius: 8px;
  background: transparent;
  color: var(--wb-text-2);
  font-family: inherit;
  font-size: 13px;
  font-weight: 600;
  text-align: left;
  cursor: pointer;
  transition: background 0.12s ease, color 0.12s ease;
}
.nav-item:hover {
  background: var(--wb-accent-softer);
  color: var(--wb-text);
}
.nav-item.active {
  background: var(--wb-accent-soft);
  color: var(--wb-accent);
}
.nav-icon {
  width: 18px;
  height: 18px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 16px;
  flex: none;
}
.nav-label {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.side-foot {
  flex: none;
  padding: 12px 18px 14px;
  font-size: 11px;
  color: var(--wb-text-dim);
  border-top: 1px solid var(--wb-border);
}
</style>

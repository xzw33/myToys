<script lang="ts">
import type { AppChoice } from "../types/workspace";

// 模块级缓存：在工作台页面会话内保留「全部应用」扫描结果，避免重复加载
let installedAppsCache: AppChoice[] | null = null;
</script>

<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { NModal, NInput } from "naive-ui";
import * as api from "../api/workbench";
import AppIcon from "./AppIcon.vue";

const props = defineProps<{ show: boolean }>();
const emit = defineEmits<{
  (e: "update:show", v: boolean): void;
  (e: "pick", app: AppChoice): void;
}>();

type Tab = "active" | "all";

// 默认进入「当前桌面激活的软件」并在每次打开弹窗时主动刷新一次；
// 「全部应用」仅在切换到该标签后手动触发扫描
const activeTab = ref<Tab>("active");
const query = ref("");
const installed = ref<AppChoice[]>(installedAppsCache ?? []);
const activeApps = ref<AppChoice[]>([]);
const loadingActive = ref(false);
const loadingInstalled = ref(false);
const activeLoaded = ref(false);
const installedLoaded = ref(installedAppsCache !== null);
const installedError = ref("");
const activeError = ref("");

let activeInFlight = false;

const list = computed(() => (activeTab.value === "all" ? installed.value : activeApps.value));
const currentError = computed(() =>
  activeTab.value === "all" ? installedError.value : activeError.value,
);
const filtered = computed(() => {
  const q = query.value.trim().toLowerCase();
  if (!q) return list.value;
  return list.value.filter(
    (app) =>
      app.name.toLowerCase().includes(q) ||
      app.exePath.toLowerCase().includes(q) ||
      (app.windowTitle ?? "").toLowerCase().includes(q),
  );
});

const refreshLabel = computed(() => {
  if (activeTab.value === "all") {
    if (loadingInstalled.value) return "扫描中…";
    return installedLoaded.value ? "刷新全部应用" : "加载全部应用";
  }
  return loadingActive.value ? "刷新中…" : "刷新";
});

const refreshDisabled = computed(() =>
  activeTab.value === "all" ? loadingInstalled.value : loadingActive.value,
);

async function loadActive(): Promise<void> {
  if (activeInFlight) return;
  activeInFlight = true;
  loadingActive.value = true;
  try {
    const list = await api.listActiveDesktopApps();
    activeApps.value = list;
    activeLoaded.value = true;
    activeError.value = "";
  } catch (e) {
    if (activeApps.value.length === 0) {
      activeError.value = api.toApiError(e).message;
    }
  } finally {
    activeInFlight = false;
    loadingActive.value = false;
  }
}

async function loadInstalled(): Promise<void> {
  if (loadingInstalled.value) return;
  loadingInstalled.value = true;
  installedError.value = "";
  try {
    const list = await api.listInstalledApps();
    installed.value = list;
    installedAppsCache = list;
    installedLoaded.value = true;
  } catch (e) {
    installedError.value = api.toApiError(e).message;
  } finally {
    loadingInstalled.value = false;
  }
}

async function onRefreshClick(): Promise<void> {
  if (activeTab.value === "all") {
    await loadInstalled();
  } else {
    await loadActive();
  }
}

watch(
  () => props.show,
  (show) => {
    if (show) {
      query.value = "";
      activeTab.value = "active";
      activeError.value = "";
      installedError.value = "";
      void loadActive();
    }
  },
  { immediate: true },
);

function initial(name: string): string {
  const ch = [...name.trim()][0];
  return ch ? ch.toUpperCase() : "?";
}

function choose(app: AppChoice): void {
  emit("pick", app);
  emit("update:show", false);
}
</script>

<template>
  <n-modal
    :show="show"
    preset="card"
    title="选择应用"
    style="width: 680px; max-width: 94vw"
    :bordered="false"
    :mask-closable="true"
    @update:show="(v: boolean) => emit('update:show', v)"
  >
    <div class="app-picker">
      <div class="picker-top">
        <div class="tabs">
          <button
            type="button"
            class="tab-btn"
            :class="{ active: activeTab === 'active' }"
            @click="activeTab = 'active'"
          >
            当前桌面激活的软件
            <span class="tab-count">{{ activeLoaded ? activeApps.length : "…" }}</span>
          </button>
          <button
            type="button"
            class="tab-btn"
            :class="{ active: activeTab === 'all' }"
            @click="activeTab = 'all'"
          >
            全部应用
            <span class="tab-count">{{ installedLoaded ? installed.length : "未加载" }}</span>
          </button>
        </div>
        <button type="button" class="refresh-btn" :disabled="refreshDisabled" @click="onRefreshClick">
          {{ refreshLabel }}
        </button>
      </div>

      <n-input
        v-model:value="query"
        size="small"
        clearable
        placeholder="搜索应用名称、窗口标题或路径…"
      />

      <div class="app-list">
        <!-- 当前桌面激活：自动加载并实时刷新 -->
        <template v-if="activeTab === 'active'">
          <div v-if="!activeLoaded && loadingActive" class="list-empty">正在读取当前桌面激活的软件…</div>
          <div v-else-if="activeError && activeApps.length === 0" class="list-empty error">
            {{ activeError }}
          </div>
          <div v-else-if="filtered.length === 0" class="list-empty">
            <template v-if="query.trim()">没有匹配「{{ query.trim() }}」的应用</template>
            <template v-else>当前桌面没有检测到正在运行的软件窗口</template>
          </div>
        </template>

        <!-- 全部应用：首次需手动触发扫描 -->
        <template v-else>
          <div v-if="loadingInstalled && installed.length === 0" class="list-empty">
            正在扫描电脑上已安装的应用…
          </div>
          <div v-else-if="installedError && !installedLoaded" class="list-empty error">
            <div>{{ installedError }}</div>
            <button type="button" class="load-btn" @click="loadInstalled">重试</button>
          </div>
          <div v-else-if="!installedLoaded" class="list-empty">
            <div>全部应用尚未加载。点击下方按钮后扫描开始菜单、注册表 App Paths 与 WindowsApps 执行别名。</div>
            <button type="button" class="load-btn" @click="loadInstalled">加载全部应用</button>
          </div>
          <div v-else-if="filtered.length === 0" class="list-empty">
            <template v-if="query.trim()">没有匹配「{{ query.trim() }}」的应用</template>
            <template v-else>没有找到已安装的应用</template>
          </div>
        </template>

        <button
          v-for="app in filtered"
          :key="app.key"
          type="button"
          class="app-row"
          :title="app.windowTitle || app.exePath"
          @click="choose(app)"
        >
          <AppIcon
            :path="app.iconPath || app.exePath"
            :fallback="initial(app.name)"
            :active="app.origin === 'active'"
          />
          <span class="app-main">
            <span class="app-name-line">
              <span class="app-name">{{ app.name }}</span>
              <span v-if="app.origin === 'active'" class="running-tag">运行中</span>
            </span>
            <span class="app-sub">{{ app.subtitle }}</span>
          </span>
          <span class="app-choose">选择</span>
        </button>
      </div>

      <div class="picker-foot">
        「当前桌面激活的软件」默认选中，每次打开弹窗时主动刷新一次；「全部应用」在切换到该标签后手动点击
        「加载全部应用」才会扫描，结果会缓存在本次使用期间。找不到时也可以使用「浏览文件」手动选择。
      </div>
    </div>
  </n-modal>
</template>

<style scoped>
.app-picker {
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.picker-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}
.tabs {
  display: flex;
  align-items: center;
  gap: 4px;
  background: var(--wb-surface);
  border: 1px solid var(--wb-border);
  border-radius: 10px;
  padding: 3px;
}
.tab-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 28px;
  padding: 0 10px;
  border: none;
  border-radius: 7px;
  background: transparent;
  color: var(--wb-text-dim);
  font-family: inherit;
  font-size: 12.5px;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
}
.tab-btn:hover {
  color: var(--wb-text);
}
.tab-btn.active {
  background: var(--wb-panel);
  color: var(--wb-text);
  box-shadow: var(--wb-shadow-xs);
}
.tab-count {
  font-size: 11px;
  font-weight: 600;
  color: var(--wb-text-dim);
  background: var(--wb-surface);
  border-radius: 999px;
  padding: 0 6px;
  line-height: 17px;
}
.tab-btn.active .tab-count {
  background: var(--wb-accent-soft);
  color: var(--wb-accent);
}
.refresh-btn {
  height: 28px;
  padding: 0 10px;
  border-radius: 8px;
  border: 1px solid var(--wb-border);
  background: var(--wb-panel);
  color: var(--wb-text-2);
  font-family: inherit;
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
  flex: none;
  white-space: nowrap;
}
.refresh-btn:hover:not(:disabled) {
  border-color: var(--wb-border-strong);
  color: var(--wb-text);
}
.refresh-btn:disabled {
  opacity: 0.6;
  cursor: default;
}
.app-list {
  max-height: 360px;
  min-height: 220px;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding: 2px;
}
.list-empty {
  margin: auto;
  padding: 28px 20px;
  text-align: center;
  font-size: 12.5px;
  line-height: 1.6;
  color: var(--wb-text-dim);
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 10px;
}
.list-empty.error {
  color: var(--wb-danger);
}
.load-btn {
  height: 30px;
  padding: 0 14px;
  border-radius: 8px;
  border: 1px solid var(--wb-accent);
  background: var(--wb-accent);
  color: #fff;
  font-family: inherit;
  font-size: 12.5px;
  font-weight: 600;
  cursor: pointer;
}
.load-btn:hover {
  opacity: 0.9;
}
.app-row {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px 10px;
  border: 1px solid transparent;
  border-radius: 10px;
  background: transparent;
  font-family: inherit;
  text-align: left;
  cursor: pointer;
  flex: none;
}
.app-row:hover {
  background: var(--wb-accent-soft);
  border-color: var(--wb-border);
}
.app-main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.app-name-line {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}
.app-name {
  font-size: 13px;
  font-weight: 600;
  color: var(--wb-text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.running-tag {
  flex: none;
  font-size: 10.5px;
  font-weight: 600;
  color: var(--wb-accent);
  background: var(--wb-accent-soft);
  border-radius: 5px;
  padding: 1px 5px;
}
.app-sub {
  font-size: 11.5px;
  color: var(--wb-text-dim);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.app-choose {
  flex: none;
  font-size: 11.5px;
  font-weight: 600;
  color: var(--wb-accent);
  opacity: 0;
  transition: opacity 0.12s ease;
}
.app-row:hover .app-choose {
  opacity: 1;
}
.picker-foot {
  font-size: 11.5px;
  line-height: 1.55;
  color: var(--wb-text-dim);
}
</style>

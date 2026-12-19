<script setup lang="ts">
import { computed, defineAsyncComponent, onBeforeUnmount, onMounted, ref, watch } from "vue";
import {
  NConfigProvider,
  NMessageProvider,
  NDialogProvider,
  zhCN,
  dateZhCN,
  darkTheme,
  type GlobalThemeOverrides,
} from "naive-ui";
import AppShell from "./shell/AppShell.vue";
import { useAppStore } from "./stores/appStore";
import { useWorkspaceStore } from "./modules/workbench/stores/workspaceStore";
import { useRuntimeStore } from "./modules/workbench/stores/runtimeStore";
import { message } from "./utils/feedback";
import { WINDOW_COMPONENTS, getWindowLabel } from "./windows/registry";

const ws = useWorkspaceStore();
const rt = useRuntimeStore();
const appStore = useAppStore();

const windowLabel = getWindowLabel();
const isMainWindow = windowLabel === "main";
const auxLoader = WINDOW_COMPONENTS[windowLabel];
const AuxComponent = auxLoader ? defineAsyncComponent(auxLoader) : null;

const media = typeof window !== "undefined" && window.matchMedia ? window.matchMedia("(prefers-color-scheme: dark)") : null;
const systemDark = ref(media?.matches ?? false);
const onMedia = (e: MediaQueryListEvent) => {
  systemDark.value = e.matches;
};

const themeMode = computed(() => appStore.settings?.theme ?? "auto");
const isDark = computed(() => themeMode.value === "dark" || (themeMode.value === "auto" && systemDark.value));

const FONT_SANS = '"Segoe UI Variable Text", "Segoe UI", "Microsoft YaHei UI", "PingFang SC", system-ui, sans-serif';
const FONT_MONO = '"Cascadia Code", "JetBrains Mono", Consolas, monospace';

const sharedOverrides: GlobalThemeOverrides = {
  Button: {
    borderRadiusTiny: "6px",
    borderRadiusSmall: "8px",
    borderRadiusMedium: "10px",
    fontWeight: "600",
  },
  Input: {
    borderRadius: "10px",
  },
  Tooltip: {
    borderRadius: "8px",
    padding: "6px 10px",
  },
  Dropdown: {
    borderRadius: "12px",
  },
  Card: {
    borderRadius: "18px",
    paddingMedium: "20px 24px",
    titleFontSizeMedium: "16px",
    titleFontWeight: "700",
  },
};

const lightOverrides: GlobalThemeOverrides = {
  ...sharedOverrides,
  common: {
    primaryColor: "#4f6ef7",
    primaryColorHover: "#6b85ff",
    primaryColorPressed: "#3e5ceb",
    primaryColorSuppl: "#6b85ff",
    successColor: "#17976a",
    warningColor: "#d98a1c",
    errorColor: "#e5484d",
    infoColor: "#4f6ef7",
    textColorBase: "#171b26",
    textColor1: "#171b26",
    textColor2: "#3c4558",
    textColor3: "#8a93a8",
    textColorDisabled: "#b6bdcc",
    placeholderColor: "#a3abbc",
    borderColor: "rgba(17, 24, 39, 0.13)",
    dividerColor: "rgba(17, 24, 39, 0.08)",
    hoverColor: "rgba(17, 24, 39, 0.04)",
    pressedColor: "rgba(17, 24, 39, 0.07)",
    borderRadius: "10px",
    borderRadiusSmall: "8px",
    fontSize: "13.5px",
    fontFamily: FONT_SANS,
    fontFamilyMono: FONT_MONO,
    bodyColor: "#eef1f7",
    cardColor: "#ffffff",
    modalColor: "#ffffff",
    popoverColor: "#ffffff",
    inputColor: "#ffffff",
    tagColor: "#f3f5fa",
    actionColor: "#f5f7fb",
    scrollbarColor: "rgba(17, 24, 39, 0.16)",
    scrollbarColorHover: "rgba(17, 24, 39, 0.28)",
    boxShadow1: "0 1px 2px rgba(16, 24, 40, 0.05), 0 8px 20px -8px rgba(16, 24, 40, 0.14)",
    boxShadow2: "0 4px 10px rgba(16, 24, 40, 0.06), 0 20px 44px -16px rgba(16, 24, 40, 0.22)",
    boxShadow3: "0 24px 64px -20px rgba(16, 24, 40, 0.32)",
  },
  Switch: { railColorActive: "#4f6ef7" },
  Dropdown: {
    ...sharedOverrides.Dropdown,
    optionColorHover: "rgba(79, 110, 247, 0.08)",
    optionTextColorActive: "#4f6ef7",
    optionColorActive: "rgba(79, 110, 247, 0.10)",
    optionTextColorHover: "#171b26",
  },
  Modal: { boxShadow: "0 24px 64px -20px rgba(16, 24, 40, 0.35)" },
  Drawer: { boxShadow: "-16px 0 48px -24px rgba(16, 24, 40, 0.30)" },
  Alert: { borderRadius: "12px" },
};

const darkOverrides: GlobalThemeOverrides = {
  ...sharedOverrides,
  common: {
    primaryColor: "#7488ff",
    primaryColorHover: "#8a9bff",
    primaryColorPressed: "#5f74ef",
    primaryColorSuppl: "#8a9bff",
    successColor: "#3ecf8e",
    warningColor: "#f0b04c",
    errorColor: "#ff7075",
    infoColor: "#7488ff",
    textColorBase: "#eef1f8",
    textColor1: "#eef1f8",
    textColor2: "#c3cbdc",
    textColor3: "#7f89a0",
    textColorDisabled: "#4c556b",
    placeholderColor: "#66708a",
    borderColor: "rgba(255, 255, 255, 0.13)",
    dividerColor: "rgba(255, 255, 255, 0.08)",
    hoverColor: "rgba(255, 255, 255, 0.06)",
    pressedColor: "rgba(255, 255, 255, 0.09)",
    borderRadius: "10px",
    borderRadiusSmall: "8px",
    fontSize: "13.5px",
    fontFamily: FONT_SANS,
    fontFamilyMono: FONT_MONO,
    bodyColor: "#0b0e15",
    cardColor: "#171d2b",
    modalColor: "#171d2b",
    popoverColor: "#1b2232",
    inputColor: "#141a27",
    tagColor: "#1d2434",
    actionColor: "#1b2130",
    scrollbarColor: "rgba(255, 255, 255, 0.16)",
    scrollbarColorHover: "rgba(255, 255, 255, 0.28)",
    boxShadow1: "0 1px 2px rgba(0, 0, 0, 0.3), 0 8px 20px -8px rgba(0, 0, 0, 0.5)",
    boxShadow2: "0 6px 14px rgba(0, 0, 0, 0.35), 0 24px 48px -16px rgba(0, 0, 0, 0.65)",
    boxShadow3: "0 28px 72px -20px rgba(0, 0, 0, 0.8)",
  },
  Switch: { railColorActive: "#7488ff" },
  Dropdown: {
    ...sharedOverrides.Dropdown,
    optionColorHover: "rgba(116, 136, 255, 0.12)",
    optionTextColorActive: "#8a9bff",
    optionColorActive: "rgba(116, 136, 255, 0.14)",
    optionTextColorHover: "#eef1f8",
  },
  Modal: { boxShadow: "0 28px 72px -20px rgba(0, 0, 0, 0.8)" },
  Drawer: { boxShadow: "-16px 0 56px -20px rgba(0, 0, 0, 0.7)" },
  Alert: { borderRadius: "12px" },
};

watch(
  isDark,
  (v) => {
    document.documentElement.dataset.theme = v ? "dark" : "light";
  },
  { immediate: true },
);

onMounted(async () => {
  media?.addEventListener("change", onMedia);
  appStore.bindEvents();
  if (!appStore.loaded) {
    try {
      await appStore.loadAppState();
    } catch (e) {
      const err = e as { message?: string };
      message.error(err?.message ?? "读取应用配置失败");
    }
  }
  if (!isMainWindow) return;
  try {
    await ws.loadConfig();
  } catch (e) {
    const err = e as { message?: string };
    message.error(err?.message ?? "读取工作台配置失败");
  }
  rt.bindEvents();
  await rt.restoreActiveRuns();
});

onBeforeUnmount(() => {
  media?.removeEventListener("change", onMedia);
});
</script>

<template>
  <n-config-provider
    :theme="isDark ? darkTheme : null"
    :locale="zhCN"
    :date-locale="dateZhCN"
    :theme-overrides="isDark ? darkOverrides : lightOverrides"
  >
    <n-message-provider>
      <n-dialog-provider>
        <AppShell v-if="isMainWindow" />
        <component :is="AuxComponent" v-else-if="AuxComponent" />
      </n-dialog-provider>
    </n-message-provider>
  </n-config-provider>
</template>

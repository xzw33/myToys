import type { Component } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";

/** 辅助窗口 label → 组件映射（见总体方案 6.4.1） */
export const WINDOW_COMPONENTS: Record<string, () => Promise<Component>> = {
  palette: () => import("../modules/launcher/PaletteWindow.vue"),
  paste: () => import("../modules/paste/PasteChooserWindow.vue"),
  picker: () => import("../modules/picker/PickerOverlayWindow.vue"),
};

/** 读取当前窗口 label；非 Tauri 环境（测试 / 普通浏览器）回退为 main */
export function getWindowLabel(): string {
  try {
    return getCurrentWindow().label;
  } catch {
    return "main";
  }
}

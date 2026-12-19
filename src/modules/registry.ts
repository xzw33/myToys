import type { Component } from "vue";
import IconGrid from "~icons/ep/grid";
import IconSearch from "~icons/ep/search";
import IconFiles from "~icons/ep/files";
import IconAim from "~icons/ep/aim";

/** 编译期静态模块注册项（见《总体方案》6.1） */
export interface ToyModule {
  id: string;
  name: string;
  description: string;
  icon: Component;
  order: number;
  view: () => Promise<Component>;
  settingsPanel?: () => Promise<Component>;
  init?: () => void | Promise<void>;
}

export const MODULES: ToyModule[] = [
  {
    id: "workbench",
    name: "工作台",
    description: "按工作区一键有序拉起应用、网页、目录与脚本",
    icon: IconGrid,
    order: 10,
    view: () => import("./workbench/WorkbenchView.vue"),
  },
  {
    id: "launcher",
    name: "快捷启动器",
    description: "一个热键呼出，搜索并启动应用、文件、命令与网页",
    icon: IconSearch,
    order: 20,
    view: () => import("./launcher/LauncherView.vue"),
  },
  {
    id: "paste",
    name: "高级粘贴",
    description: "将剪贴板内容转换后粘贴：纯文本、Markdown、JSON",
    icon: IconFiles,
    order: 30,
    view: () => import("./paste/PasteView.vue"),
  },
  {
    id: "picker",
    name: "颜色选取器",
    description: "全屏取色，复制 HEX / RGB / HSL 颜色代码",
    icon: IconAim,
    order: 40,
    view: () => import("./picker/PickerView.vue"),
  },
];

export const MODULE_MAP: Record<string, ToyModule> = Object.fromEntries(
  MODULES.map((m) => [m.id, m]),
);

export function sortedModules(mods: ToyModule[] = MODULES): ToyModule[] {
  return [...mods].sort((a, b) => a.order - b.order || a.id.localeCompare(b.id));
}

export function firstModuleId(mods: ToyModule[] = MODULES): string {
  return sortedModules(mods)[0]?.id ?? "";
}

/** 上次打开的模块若在注册表中则采用，否则回退到第一个模块 */
export function resolveInitialModuleId(
  lastModule: string | null | undefined,
  mods: ToyModule[] = MODULES,
): string {
  if (lastModule && mods.some((m) => m.id === lastModule)) return lastModule;
  return firstModuleId(mods);
}

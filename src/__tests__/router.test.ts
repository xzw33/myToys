import { beforeEach, describe, expect, it } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { createAppRouter } from "../router";
import { useAppStore } from "../stores/appStore";

describe("app router", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    localStorage.clear();
  });

  it("根路径默认进入工作台模块并记录当前模块", async () => {
    const router = createAppRouter();
    await router.push("/");
    expect(router.currentRoute.value.path).toBe("/workbench");
    expect(router.currentRoute.value.meta.moduleId).toBe("workbench");
    expect(useAppStore().currentModuleId).toBe("workbench");
    expect(useAppStore().lastModule).toBe("workbench");
  });

  it("根路径按 lastModule 恢复上次模块", async () => {
    useAppStore().lastModule = "workbench";
    const router = createAppRouter();
    await router.push("/");
    expect(router.currentRoute.value.path).toBe("/workbench");
  });

  it("未知路径回退到第一个模块", async () => {
    const router = createAppRouter();
    await router.push("/not-a-module");
    expect(router.currentRoute.value.path).toBe("/workbench");
  });

  it("可导航到常规设置页且不改变当前模块", async () => {
    const router = createAppRouter();
    await router.push("/workbench");
    await router.push("/settings");
    expect(router.currentRoute.value.path).toBe("/settings");
    expect(router.currentRoute.value.meta.pageId).toBe("settings");
    expect(useAppStore().currentModuleId).toBe("workbench");
  });
});

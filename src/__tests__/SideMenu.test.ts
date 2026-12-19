import { beforeEach, describe, expect, it } from "vitest";
import { flushPromises, mount } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import { createMemoryHistory, createRouter } from "vue-router";
import SideMenu from "../shell/SideMenu.vue";
import { MODULES } from "../modules/registry";

function makeRouter() {
  return createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: "/", component: { render: () => null } },
      { path: "/settings", component: { render: () => null }, meta: { pageId: "settings" } },
      ...MODULES.map((m) => ({
        path: "/" + m.id,
        component: { render: () => null },
        meta: { moduleId: m.id },
      })),
    ],
  });
}

describe("SideMenu", () => {
  beforeEach(() => {
    localStorage.clear();
    setActivePinia(createPinia());
  });

  it("菜单项完全由注册表渲染，当前模块高亮", async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const router = makeRouter();
    await router.push("/workbench");
    await router.isReady();
    const wrapper = mount(SideMenu, { global: { plugins: [pinia, router] } });

    const items = wrapper.findAll("[data-module]");
    expect(items).toHaveLength(MODULES.length);
    expect(items[0]?.text()).toContain("工作台");
    expect(wrapper.find('[data-module="workbench"]').classes()).toContain("active");
    expect(wrapper.find('[data-nav="settings"]').classes()).not.toContain("active");
  });

  it("点击菜单切换模块，点击常规设置进入设置页", async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const router = makeRouter();
    await router.push("/");
    await router.isReady();
    const wrapper = mount(SideMenu, { global: { plugins: [pinia, router] } });

    await wrapper.find('[data-module="workbench"]').trigger("click");
    await flushPromises();
    expect(router.currentRoute.value.path).toBe("/workbench");

    await wrapper.find('[data-nav="settings"]').trigger("click");
    await flushPromises();
    expect(router.currentRoute.value.path).toBe("/settings");
    expect(wrapper.find('[data-nav="settings"]').classes()).toContain("active");
  });
});

import { createRouter, createWebHashHistory, type RouteRecordRaw, type Router } from "vue-router";
import { MODULE_MAP, firstModuleId, sortedModules } from "./modules/registry";
import { useAppStore } from "./stores/appStore";

export function buildModuleRoutes(): RouteRecordRaw[] {
  return sortedModules().map((m) => ({
    path: `/${m.id}`,
    name: `module-${m.id}`,
    component: m.view,
    meta: { moduleId: m.id },
  }));
}

/** 创建应用路由（hash 模式）：PowerToys 式单导航，/settings 为常规设置页 */
export function createAppRouter(): Router {
  const router = createRouter({
    history: createWebHashHistory(),
    routes: [
      ...buildModuleRoutes(),
      {
        path: "/settings",
        name: "settings",
        component: () => import("./shell/GeneralSettingsPage.vue"),
        meta: { pageId: "settings" },
      },
      { path: "/", name: "root", component: { name: "RootRedirect", render: () => null } },
    ],
  });

  router.beforeEach((to) => {
    if (to.path === "/") {
      const app = useAppStore();
      return { path: `/${app.resolveInitialModuleId()}`, replace: true };
    }
    if (!to.matched.length) {
      return { path: `/${firstModuleId()}`, replace: true };
    }
    return true;
  });

  router.afterEach((to) => {
    const moduleId = typeof to.meta.moduleId === "string" ? to.meta.moduleId : "";
    if (moduleId && MODULE_MAP[moduleId]) {
      useAppStore().setCurrentModule(moduleId);
    }
  });

  return router;
}

export const router = createAppRouter();

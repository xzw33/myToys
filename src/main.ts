import { createApp } from "vue";
import { createPinia, setActivePinia } from "pinia";
import App from "./App.vue";
import { router } from "./router";
import { useAppStore } from "./stores/appStore";
import { getWindowLabel } from "./windows/registry";
import "./styles/variables.css";
import "./styles/global.css";

async function bootstrap() {
  const pinia = createPinia();
  setActivePinia(pinia);
  const appStore = useAppStore();
  // 先加载应用配置（含 lastModule / 主题），主窗口与辅助窗口都需要
  try {
    await appStore.loadAppState();
  } catch (e) {
    console.error("加载应用配置失败", e);
  }
  const app = createApp(App).use(pinia);
  // 只有主窗口使用路由；辅助窗口按 label 挂载自己的组件
  if (getWindowLabel() === "main") {
    app.use(router);
  }
  app.mount("#app");
}

void bootstrap();

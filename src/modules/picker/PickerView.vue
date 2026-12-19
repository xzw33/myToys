<script setup lang="ts">
import { computed, onMounted } from "vue";
import { NAlert, NRadioButton, NRadioGroup, NSelect, NSwitch, useMessage } from "naive-ui";
import IconAim from "~icons/ep/aim";
import IconSetting from "~icons/ep/setting";
import IconMagicStick from "~icons/ep/magic-stick";
import * as api from "./api/picker";
import { usePickerStore } from "./stores/pickerStore";
import type { CopyFormat, PickerSettings } from "./types/picker";

const picker = usePickerStore();
const message = useMessage();

const settings = computed<PickerSettings | null>(() => picker.settings);

const CELL_OPTIONS = [
  { label: "5 × 5", value: 5 },
  { label: "7 × 7", value: 7 },
  { label: "9 × 9", value: 9 },
  { label: "11 × 11", value: 11 },
  { label: "15 × 15", value: 15 },
  { label: "21 × 21", value: 21 },
];

onMounted(async () => {
  try {
    await picker.loadConfig();
  } catch (e) {
    message.error(api.toApiError(e).message);
  }
});

async function patch(part: Partial<PickerSettings>): Promise<void> {
  const cur = picker.settings;
  if (!cur) return;
  await picker.updateSettings({ ...cur, ...part });
}

async function startPick(): Promise<void> {
  try {
    await api.pickerStart();
  } catch (e) {
    const err = api.toApiError(e);
    message.error(err.message);
  }
}
</script>

<template>
  <div class="page">
    <header class="page-head">
      <div class="page-head-main">
        <div class="page-icon"><IconAim /></div>
        <div>
          <h1 class="page-title">颜色选取器</h1>
          <p class="page-desc">点击「开始取色」冻结屏幕并放大取色，左键点击即可复制 HEX / RGB / HSL 颜色代码；也可从系统托盘或快捷启动器启动。</p>
        </div>
      </div>
      <button type="button" class="ghost-btn" @click="startPick">开始取色</button>
    </header>

    <div class="page-scroll">
      <div class="page-inner">
        <n-alert v-if="picker.resetNotice" type="warning" closable @close="picker.resetNotice = null">
          颜色选取器配置无法读取，已使用默认配置。原文件已另存为：{{ picker.resetNotice.backupPath }}
        </n-alert>

        <template v-if="settings">
          <section class="card">
            <h2 class="card-title"><IconSetting /> 呼出与复制</h2>
            <div class="row">
              <div class="row-text">
                <div class="row-label">默认复制格式</div>
                <div class="row-desc">点击「开始取色」、托盘菜单或快捷启动器中的「选取颜色」启动；在取色覆盖层中按 Tab 可临时切换本次复制的格式</div>
              </div>
              <n-radio-group
                :value="settings.copyFormat"
                size="small"
                @update:value="(v: CopyFormat) => patch({ copyFormat: v })"
              >
                <n-radio-button value="hex">HEX</n-radio-button>
                <n-radio-button value="rgb">RGB</n-radio-button>
                <n-radio-button value="hsl">HSL</n-radio-button>
              </n-radio-group>
            </div>
            <div class="row">
              <div class="row-text">
                <div class="row-label">HEX 使用大写字母</div>
                <div class="row-desc">例如 #4F6EF7 / #4f6ef7</div>
              </div>
              <n-switch :value="settings.hexUpperCase" :focusable="false" @update:value="(v: boolean) => patch({ hexUpperCase: v })" />
            </div>
          </section>

          <section class="card">
            <h2 class="card-title"><IconMagicStick /> 放大镜</h2>
            <div class="row">
              <div class="row-text">
                <div class="row-label">放大镜网格尺寸</div>
                <div class="row-desc">以当前像素为中心的像素网格边长</div>
              </div>
              <n-select
                :value="settings.magnifierCells"
                :options="CELL_OPTIONS"
                size="small"
                style="width: 130px"
                @update:value="(v: number) => patch({ magnifierCells: v })"
              />
            </div>
            <div class="row">
              <div class="row-text">
                <div class="row-label">使用提示</div>
                <div class="row-desc">取色时不占用全局快捷键；左键复制，右键或 Esc 取消，方向键逐像素移动（Shift 移动 10 像素），Tab 切换 HEX/RGB/HSL。</div>
              </div>
            </div>
          </section>
        </template>
      </div>
    </div>
  </div>
</template>

<style scoped>
.page {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  width: 100%;
  max-width: 1240px;
  margin: 0 auto;
}
.page-head {
  flex: none;
  padding: 28px 36px 16px;
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
}
.page-head-main {
  display: flex;
  align-items: flex-start;
  gap: 14px;
  min-width: 0;
}
.page-icon {
  width: 42px;
  height: 42px;
  border-radius: 11px;
  background: var(--wb-accent-soft);
  color: var(--wb-accent);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 21px;
  flex: none;
}
.page-title {
  margin: 0;
  font-size: 24px;
  line-height: 1.25;
  font-weight: 700;
  letter-spacing: -0.3px;
}
.page-desc {
  margin: 4px 0 0;
  font-size: 13px;
  color: var(--wb-text-dim);
}
.ghost-btn {
  height: 34px;
  padding: 0 14px;
  border: 1px solid var(--wb-border);
  border-radius: 9px;
  background: var(--wb-panel);
  color: var(--wb-text-2);
  font-family: inherit;
  font-size: 12.5px;
  font-weight: 600;
  cursor: pointer;
  flex: none;
  box-shadow: var(--wb-shadow-xs);
}
.ghost-btn:hover {
  border-color: var(--wb-border-strong);
  color: var(--wb-text);
}
.page-scroll {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 0 36px 32px;
}
.page-inner {
  max-width: 860px;
  margin: 0 auto;
  display: flex;
  flex-direction: column;
  gap: 16px;
}
.card {
  background: var(--wb-panel);
  border: 1px solid var(--wb-border);
  border-radius: 14px;
  padding: 6px 20px 8px;
  box-shadow: var(--wb-shadow-xs);
}
.card-title {
  display: flex;
  align-items: center;
  gap: 7px;
  margin: 14px 0 6px;
  font-size: 13px;
  font-weight: 700;
  color: var(--wb-text-2);
}
.card-title svg {
  color: var(--wb-text-dim);
  font-size: 14px;
}
.row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 24px;
  padding: 14px 4px;
  border-top: 1px solid var(--wb-border);
}
.card-title + .row {
  border-top: none;
}
.row-text {
  min-width: 0;
  flex: 1;
}
.row-label {
  font-size: 13.5px;
  font-weight: 600;
}
.row-desc {
  margin-top: 3px;
  font-size: 12px;
  color: var(--wb-text-dim);
}
</style>

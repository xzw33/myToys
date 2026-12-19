<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import * as api from "./api/picker";
import { onPickerOpen } from "./api/events";
import { usePickerStore } from "./stores/pickerStore";
import { formatColor, formatHsl, formatRgb, rgbToHex } from "./utils/color";
import type { CopyFormat, SnapshotMeta } from "./types/picker";

const store = usePickerStore();

const overlayRef = ref<HTMLElement | null>(null);
const canvasRef = ref<HTMLCanvasElement | null>(null);
const magRef = ref<HTMLCanvasElement | null>(null);
const meta = ref<SnapshotMeta | null>(null);
const ready = ref(false);
const errorLine = ref("");
const selected = ref({ x: 0, y: 0 });
const hasCursor = ref(false);
const cursorCss = ref({ x: 0, y: 0 });
const rgb = ref({ r: 0, g: 0, b: 0 });
const format = ref<CopyFormat>("hex");
const busy = ref(false);

const FORMAT_CYCLE: CopyFormat[] = ["hex", "rgb", "hsl"];
const CELL_PX = 12;

let unlisten: (() => void) | null = null;

const magnifierCells = computed(() => {
  const n = store.settings?.magnifierCells ?? 11;
  return n % 2 === 1 ? n : Math.max(5, n - 1);
});
const hexUpper = computed(() => store.settings?.hexUpperCase ?? true);
const magnifierSize = computed(() => magnifierCells.value * CELL_PX);

const currentText = computed(() => formatColor(rgb.value.r, rgb.value.g, rgb.value.b, format.value, hexUpper.value));
const hexText = computed(() => rgbToHex(rgb.value.r, rgb.value.g, rgb.value.b, hexUpper.value));
const rgbText = computed(() => formatRgb(rgb.value.r, rgb.value.g, rgb.value.b));
const hslText = computed(() => formatHsl(rgb.value.r, rgb.value.g, rgb.value.b));

const lensStyle = computed(() => {
  const w = Math.max(magnifierSize.value, 180);
  const h = magnifierSize.value + 94;
  const vw = typeof window !== "undefined" ? window.innerWidth : 1920;
  const vh = typeof window !== "undefined" ? window.innerHeight : 1080;
  let x = cursorCss.value.x + 22;
  let y = cursorCss.value.y + 22;
  if (x + w > vw - 8) x = cursorCss.value.x - w - 22;
  if (y + h > vh - 8) y = cursorCss.value.y - h - 22;
  x = Math.max(8, Math.min(x, vw - w - 8));
  y = Math.max(8, Math.min(y, vh - h - 8));
  return { left: x + "px", top: y + "px", width: w + "px" };
});

let loadSeq = 0;
let loadTimer: number | null = null;

function clearLoadTimer(): void {
  if (loadTimer !== null) {
    window.clearTimeout(loadTimer);
    loadTimer = null;
  }
}

async function loadSnapshot(nextMeta: SnapshotMeta): Promise<void> {
  const seq = ++loadSeq;
  meta.value = nextMeta;
  ready.value = false;
  hasCursor.value = false;
  errorLine.value = "";
  busy.value = false;
  selected.value = { x: Math.floor(nextMeta.width / 2), y: Math.floor(nextMeta.height / 2) };
  format.value = store.settings?.copyFormat ?? "hex";
  clearLoadTimer();
  loadTimer = window.setTimeout(() => {
    if (seq === loadSeq && !ready.value && !errorLine.value) {
      errorLine.value = "截取屏幕超时，请按 Esc 取消后重试";
    }
  }, 8000);
  try {
    const buf = await api.pickerSnapshotPng();
    if (seq !== loadSeq) return;
    const bitmap = await createImageBitmap(new Blob([buf], { type: "image/png" }));
    if (seq !== loadSeq) return;
    await nextTick();
    const canvas = canvasRef.value;
    if (!canvas) return;
    canvas.width = nextMeta.width;
    canvas.height = nextMeta.height;
    const ctx = canvas.getContext("2d", { willReadFrequently: true });
    if (!ctx) throw new Error("无法创建画布上下文");
    ctx.drawImage(bitmap, 0, 0);
    bitmap.close?.();
    ready.value = true;
    clearLoadTimer();
  } catch (e) {
    if (seq !== loadSeq) return;
    errorLine.value = api.toApiError(e).message;
    clearLoadTimer();
  }
}

function sampleAt(x: number, y: number): void {
  const canvas = canvasRef.value;
  if (!canvas) return;
  const ctx = canvas.getContext("2d", { willReadFrequently: true });
  if (!ctx) return;
  const data = ctx.getImageData(x, y, 1, 1).data;
  rgb.value = { r: data[0] ?? 0, g: data[1] ?? 0, b: data[2] ?? 0 };
}

async function drawMagnifier(): Promise<void> {
  await nextTick();
  const canvas = canvasRef.value;
  const mag = magRef.value;
  if (!canvas || !mag) return;
  const m = meta.value;
  if (!m) return;
  const cells = magnifierCells.value;
  const half = Math.floor(cells / 2);
  mag.width = cells * CELL_PX;
  mag.height = cells * CELL_PX;
  const ctx = mag.getContext("2d");
  if (!ctx) return;
  ctx.imageSmoothingEnabled = false;
  ctx.fillStyle = "#0b0e15";
  ctx.fillRect(0, 0, mag.width, mag.height);

  const sx = selected.value.x - half;
  const sy = selected.value.y - half;
  const srcX = Math.max(0, sx);
  const srcY = Math.max(0, sy);
  const srcRight = Math.min(m.width, sx + cells);
  const srcBottom = Math.min(m.height, sy + cells);
  if (srcRight > srcX && srcBottom > srcY) {
    ctx.drawImage(
      canvas,
      srcX,
      srcY,
      srcRight - srcX,
      srcBottom - srcY,
      (srcX - sx) * CELL_PX,
      (srcY - sy) * CELL_PX,
      (srcRight - srcX) * CELL_PX,
      (srcBottom - srcY) * CELL_PX,
    );
  }
  // 网格线
  ctx.strokeStyle = "rgba(255,255,255,0.16)";
  ctx.lineWidth = 1;
  for (let i = 1; i < cells; i++) {
    ctx.beginPath();
    ctx.moveTo(i * CELL_PX + 0.5, 0);
    ctx.lineTo(i * CELL_PX + 0.5, mag.height);
    ctx.stroke();
    ctx.beginPath();
    ctx.moveTo(0, i * CELL_PX + 0.5);
    ctx.lineTo(mag.width, i * CELL_PX + 0.5);
    ctx.stroke();
  }
  // 中心像素高亮
  ctx.strokeStyle = "#4f6ef7";
  ctx.lineWidth = 2;
  ctx.strokeRect(half * CELL_PX + 1, half * CELL_PX + 1, CELL_PX - 2, CELL_PX - 2);
}

function updateSelectionFromCursor(): void {
  if (!meta.value) return;
  sampleAt(selected.value.x, selected.value.y);
  void drawMagnifier();
}

function onMouseMove(e: MouseEvent): void {
  if (!ready.value || !meta.value || !canvasRef.value) return;
  const m = meta.value;
  const rect = canvasRef.value.getBoundingClientRect();
  if (rect.width <= 0 || rect.height <= 0) return;
  const px = Math.max(0, Math.min(m.width - 1, Math.floor(((e.clientX - rect.left) * m.width) / rect.width)));
  const py = Math.max(0, Math.min(m.height - 1, Math.floor(((e.clientY - rect.top) * m.height) / rect.height)));
  selected.value = { x: px, y: py };
  cursorCss.value = { x: e.clientX, y: e.clientY };
  if (!hasCursor.value) hasCursor.value = true;
  updateSelectionFromCursor();
}

function moveSelection(dx: number, dy: number): void {
  const m = meta.value;
  const canvas = canvasRef.value;
  if (!m || !canvas || !ready.value) return;
  if (!hasCursor.value) hasCursor.value = true;
  const nx = Math.max(0, Math.min(m.width - 1, selected.value.x + dx));
  const ny = Math.max(0, Math.min(m.height - 1, selected.value.y + dy));
  selected.value = { x: nx, y: ny };
  const rect = canvas.getBoundingClientRect();
  cursorCss.value = {
    x: rect.left + ((nx + 0.5) * rect.width) / m.width,
    y: rect.top + ((ny + 0.5) * rect.height) / m.height,
  };
  updateSelectionFromCursor();
}

function cycleFormat(): void {
  const idx = FORMAT_CYCLE.indexOf(format.value);
  format.value = FORMAT_CYCLE[(idx + 1) % FORMAT_CYCLE.length] ?? "hex";
}

async function pick(): Promise<void> {
  const m = meta.value;
  if (!ready.value || !m || busy.value || !hasCursor.value) return;
  busy.value = true;
  errorLine.value = "";
  try {
    await api.pickerPick(m.originX + selected.value.x, m.originY + selected.value.y, format.value);
  } catch (e) {
    const err = api.toApiError(e);
    errorLine.value = err.detail ? `${err.message}：${err.detail}` : err.message;
    busy.value = false;
  }
}

async function cancel(): Promise<void> {
  if (busy.value) return;
  try {
    await api.pickerCancel();
  } catch {
    // 忽略取消失败
  }
}

function onKeydown(e: KeyboardEvent): void {
  if (!ready.value) {
    if (e.key === "Escape") {
      e.preventDefault();
      void cancel();
    }
    return;
  }
  if (e.key === "Escape") {
    e.preventDefault();
    void cancel();
  } else if (e.key === "Enter") {
    e.preventDefault();
    void pick();
  } else if (e.key === "Tab") {
    e.preventDefault();
    cycleFormat();
  } else if (e.key === "ArrowUp") {
    e.preventDefault();
    moveSelection(0, e.shiftKey ? -10 : -1);
  } else if (e.key === "ArrowDown") {
    e.preventDefault();
    moveSelection(0, e.shiftKey ? 10 : 1);
  } else if (e.key === "ArrowLeft") {
    e.preventDefault();
    moveSelection(e.shiftKey ? -10 : -1, 0);
  } else if (e.key === "ArrowRight") {
    e.preventDefault();
    moveSelection(e.shiftKey ? 10 : 1, 0);
  }
}

function onContextMenu(e: MouseEvent): void {
  e.preventDefault();
  void cancel();
}

async function refreshIfSession(): Promise<void> {
  try {
    const currentMeta = await api.pickerSnapshotMeta();
    await loadSnapshot(currentMeta);
  } catch {
    // 没有活动会话：若窗口被意外显示则立即隐藏，避免残留「正在截取屏幕…」
    await api.pickerCancel().catch(() => {});
  }
}

onMounted(async () => {
  window.addEventListener("keydown", onKeydown);
  try {
    await store.loadConfig();
  } catch {
    // 配置读取失败时使用默认设置
  }
  try {
    unlisten = await onPickerOpen((m) => {
      void loadSnapshot(m);
    });
  } catch {
    // 监听失败时仍通过 refreshIfSession 兜底加载
  }
  await refreshIfSession();
});

onBeforeUnmount(() => {
  clearLoadTimer();
  window.removeEventListener("keydown", onKeydown);
  if (unlisten) unlisten();
});
</script>

<template>
  <div ref="overlayRef" class="overlay" @mousemove="onMouseMove" @click="pick" @contextmenu="onContextMenu">
    <canvas ref="canvasRef" class="overlay-canvas" />
    <div v-if="!ready && !errorLine" class="loading-tip">正在截取屏幕…</div>

    <div v-if="hasCursor && ready" class="lens" :style="lensStyle">
      <canvas ref="magRef" class="mag-canvas" />
      <div class="lens-info">
        <div class="lens-row">
          <span class="swatch" :style="{ background: `rgb(${rgb.r}, ${rgb.g}, ${rgb.b})` }" />
          <span class="lens-value">{{ currentText }}</span>
        </div>
        <div class="lens-small">{{ hexText }} · {{ rgbText }}</div>
        <div class="lens-small">{{ hslText }} · ({{ selected.x }}, {{ selected.y }})</div>
      </div>
    </div>

    <div v-if="errorLine" class="error-line">{{ errorLine }}</div>

    <footer class="overlay-footer">
      <span>左键 / Enter 复制</span>
      <span>右键 / Esc 取消</span>
      <span>Tab 切换 {{ format.toUpperCase() }}</span>
      <span>方向键逐像素（Shift ×10）</span>
      <span class="footer-right">当前格式：{{ format.toUpperCase() }}</span>
    </footer>
  </div>
</template>

<style scoped>
.overlay {
  position: fixed;
  inset: 0;
  width: 100vw;
  height: 100vh;
  overflow: hidden;
  cursor: crosshair;
  user-select: none;
  background: #000;
  font-family: var(--wb-font-sans);
}
.overlay-canvas {
  width: 100vw;
  height: 100vh;
  display: block;
}
.loading-tip {
  position: fixed;
  top: 20px;
  left: 50%;
  transform: translateX(-50%);
  padding: 6px 14px;
  border-radius: 999px;
  background: rgba(0, 0, 0, 0.72);
  color: #fff;
  font-size: 12px;
  pointer-events: none;
}
.lens {
  position: fixed;
  z-index: 20;
  pointer-events: none;
  padding: 6px;
  border-radius: 10px;
  background: var(--wb-panel);
  border: 1px solid var(--wb-border-strong);
  box-shadow: 0 18px 48px -16px rgba(0, 0, 0, 0.7);
}
.mag-canvas {
  display: block;
  width: 100%;
  image-rendering: pixelated;
  border-radius: 6px;
  border: 1px solid var(--wb-border);
}
.lens-info {
  margin-top: 6px;
  padding: 2px 2px 1px;
  display: flex;
  flex-direction: column;
  gap: 3px;
}
.lens-row {
  display: flex;
  align-items: center;
  gap: 7px;
}
.swatch {
  width: 16px;
  height: 16px;
  border-radius: 5px;
  border: 1px solid var(--wb-border-strong);
  flex: none;
}
.lens-value {
  font-size: 13px;
  font-weight: 700;
  font-family: var(--wb-font-mono);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.lens-small {
  font-size: 10.5px;
  color: var(--wb-text-dim);
  font-family: var(--wb-font-mono);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.error-line {
  position: fixed;
  top: 16px;
  left: 50%;
  transform: translateX(-50%);
  z-index: 30;
  padding: 8px 14px;
  border-radius: 10px;
  background: var(--wb-danger);
  color: #fff;
  font-size: 12.5px;
  pointer-events: none;
}
.overlay-footer {
  position: fixed;
  left: 50%;
  bottom: 18px;
  transform: translateX(-50%);
  z-index: 25;
  display: flex;
  align-items: center;
  gap: 16px;
  padding: 8px 16px;
  border-radius: 999px;
  background: rgba(10, 14, 22, 0.82);
  color: #eef1f8;
  font-size: 12px;
  pointer-events: none;
  white-space: nowrap;
}
.footer-right {
  color: #9fb0ff;
  font-weight: 600;
}
</style>

/** 把 #rgb / #rrggbb 转为带透明度的 rgba 字符串；非法输入返回 undefined */
export function hexToRgba(hex: string | undefined | null, alpha: number): string | undefined {
  if (!hex) return undefined;
  const m = /^#?([0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/.exec(hex.trim());
  if (!m) return undefined;
  let h = m[1] ?? "";
  if (h.length === 3) {
    h = h
      .split("")
      .map((c) => c + c)
      .join("");
  }
  const n = parseInt(h, 16);
  const r = (n >> 16) & 255;
  const g = (n >> 8) & 255;
  const b = n & 255;
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

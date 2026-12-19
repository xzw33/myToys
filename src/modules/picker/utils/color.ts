import type { CopyFormat } from "../types/picker";

export function rgbToHex(r: number, g: number, b: number, upper = true): string {
  const h = [r, g, b].map((v) => v.toString(16).padStart(2, "0")).join("");
  return "#" + (upper ? h.toUpperCase() : h);
}

export function formatRgb(r: number, g: number, b: number): string {
  return `rgb(${r}, ${g}, ${b})`;
}

export function rgbToHsl(r: number, g: number, b: number): [number, number, number] {
  const rf = r / 255;
  const gf = g / 255;
  const bf = b / 255;
  const max = Math.max(rf, gf, bf);
  const min = Math.min(rf, gf, bf);
  const l = (max + min) / 2;
  const d = max - min;
  let h = 0;
  let s = 0;
  if (d !== 0) {
    s = d / (1 - Math.abs(2 * l - 1));
    if (max === rf) h = ((gf - bf) / d) % 6;
    else if (max === gf) h = (bf - rf) / d + 2;
    else h = (rf - gf) / d + 4;
    h *= 60;
    if (h < 0) h += 360;
  }
  let hi = Math.round(h);
  if (hi >= 360 || hi < 0) hi = 0;
  return [hi, Math.round(s * 100), Math.round(l * 100)];
}

export function formatHsl(r: number, g: number, b: number): string {
  const [h, s, l] = rgbToHsl(r, g, b);
  return `hsl(${h}, ${s}%, ${l}%)`;
}

export function formatColor(r: number, g: number, b: number, format: CopyFormat, hexUpper: boolean): string {
  if (format === "rgb") return formatRgb(r, g, b);
  if (format === "hsl") return formatHsl(r, g, b);
  return rgbToHex(r, g, b, hexUpper);
}

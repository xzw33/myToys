import { describe, expect, it } from "vitest";
import { formatColor, formatHsl, formatRgb, rgbToHex, rgbToHsl } from "../utils/color";

describe("picker color utils", () => {
  it("hex / rgb formatting", () => {
    expect(rgbToHex(0, 0, 0, true)).toBe("#000000");
    expect(rgbToHex(255, 255, 255, true)).toBe("#FFFFFF");
    expect(rgbToHex(79, 110, 247, true)).toBe("#4F6EF7");
    expect(rgbToHex(79, 110, 247, false)).toBe("#4f6ef7");
    expect(formatRgb(79, 110, 247)).toBe("rgb(79, 110, 247)");
  });

  it("hsl vectors", () => {
    expect(rgbToHsl(0, 0, 0)).toEqual([0, 0, 0]);
    expect(formatHsl(0, 0, 0)).toBe("hsl(0, 0%, 0%)");
    expect(rgbToHsl(255, 255, 255)).toEqual([0, 0, 100]);
    expect(formatHsl(255, 0, 0)).toBe("hsl(0, 100%, 50%)");
    expect(formatHsl(0, 255, 0)).toBe("hsl(120, 100%, 50%)");
    expect(formatHsl(0, 0, 255)).toBe("hsl(240, 100%, 50%)");
    expect(formatHsl(128, 128, 128)).toBe("hsl(0, 0%, 50%)");
    expect(rgbToHsl(79, 110, 247)).toEqual([229, 91, 64]);
  });

  it("formatColor dispatch", () => {
    expect(formatColor(79, 110, 247, "hex", true)).toBe("#4F6EF7");
    expect(formatColor(79, 110, 247, "rgb", true)).toBe("rgb(79, 110, 247)");
    expect(formatColor(79, 110, 247, "hsl", true)).toBe("hsl(229, 91%, 64%)");
  });
});

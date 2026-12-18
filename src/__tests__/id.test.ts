import { describe, expect, it } from "vitest";
import { genId, newActionId, newWorkspaceId } from "../utils/id";

describe("id 生成", () => {
  it("格式为 {prefix}_{10 位 [0-9A-Za-z]}", () => {
    for (const [prefix, id] of [
      ["ws_", newWorkspaceId()],
      ["a_", newActionId()],
      ["r_", genId("r_")],
    ] as const) {
      expect(id.startsWith(prefix)).toBe(true);
      expect(id.slice(prefix.length)).toMatch(/^[0-9A-Za-z]{10}$/);
    }
  });

  it("大量生成不重复", () => {
    const set = new Set<string>();
    for (let i = 0; i < 500; i++) set.add(newActionId());
    expect(set.size).toBe(500);
  });
});

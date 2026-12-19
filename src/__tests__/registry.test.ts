import { describe, expect, it } from "vitest";
import {
  MODULE_MAP,
  MODULES,
  firstModuleId,
  resolveInitialModuleId,
  sortedModules,
  type ToyModule,
} from "../modules/registry";

const fake = (id: string, order: number): ToyModule => ({
  id,
  name: id,
  description: "",
  icon: null as unknown as ToyModule["icon"],
  order,
  view: async () => ({}) as never,
});

describe("module registry", () => {
  it("包含内置模块：工作台、快捷启动器、高级粘贴、颜色选取器", () => {
    expect(MODULES.some((m) => m.id === "workbench")).toBe(true);
    expect(MODULE_MAP.workbench?.name).toBe("工作台");
    expect(MODULE_MAP.launcher?.name).toBe("快捷启动器");
    expect(MODULE_MAP.paste?.name).toBe("高级粘贴");
    expect(MODULE_MAP.picker?.name).toBe("颜色选取器");
  });

  it("按 order 排序，firstModuleId 取第一个", () => {
    const list = [fake("b", 20), fake("c", 5), fake("a", 10)];
    expect(sortedModules(list).map((m) => m.id)).toEqual(["c", "a", "b"]);
    expect(firstModuleId(list)).toBe("c");
    expect(firstModuleId()).toBe("workbench");
  });

  it("lastModule 有效时恢复，否则回退到第一个模块", () => {
    const list = [fake("a", 10), fake("b", 20)];
    expect(resolveInitialModuleId("b", list)).toBe("b");
    expect(resolveInitialModuleId("missing", list)).toBe("a");
    expect(resolveInitialModuleId(null, list)).toBe("a");
    expect(resolveInitialModuleId("workbench")).toBe("workbench");
    expect(resolveInitialModuleId("nope")).toBe("workbench");
  });
});

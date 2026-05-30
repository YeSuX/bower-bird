import { describe, expect, test } from "bun:test";

import { APP_SHELL_NAVIGATION } from "./app-shell-state";

describe("APP_SHELL_NAVIGATION", () => {
  test("包含 MVP 桌面产品需要展示的左侧导航项", () => {
    expect(APP_SHELL_NAVIGATION.map((item) => item.label)).toEqual([
      "Sources",
      "Search",
      "Vault",
      "Conflicts",
      "MCP",
      "Activity",
      "Eval",
    ]);
  });

  test("MVP 页面全部可进入，Conflicts 显示待处理数量", () => {
    expect(APP_SHELL_NAVIGATION.every((item) => !item.disabled)).toBe(true);
    expect(APP_SHELL_NAVIGATION.find((item) => item.label === "Conflicts")).toEqual({
      label: "Conflicts",
      disabled: false,
      badge: "3",
    });
  });
});

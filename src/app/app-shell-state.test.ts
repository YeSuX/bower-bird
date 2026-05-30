import { describe, expect, test } from "bun:test";

import { APP_SHELL_NAVIGATION } from "./app-shell-state";

describe("APP_SHELL_NAVIGATION", () => {
  test("包含 M0 AppShell 需要展示的左侧导航项", () => {
    expect(APP_SHELL_NAVIGATION.map((item) => item.label)).toEqual([
      "资料",
      "搜索",
      "知识卡片",
      "冲突处理",
      "Eval",
    ]);
  });

  test("M1 阶段资料页可进入，其余页面保持 coming soon", () => {
    expect(APP_SHELL_NAVIGATION[0]).toEqual({
      label: "资料",
      disabled: false,
      badge: "Active",
    });
    expect(
      APP_SHELL_NAVIGATION.slice(1).every(
        (item) => item.disabled && item.badge === "Coming soon",
      ),
    ).toBe(true);
  });
});

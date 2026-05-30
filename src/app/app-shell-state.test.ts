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

  test("M0.8 阶段导航项只展示 coming soon，不进入未实现页面", () => {
    expect(
      APP_SHELL_NAVIGATION.every(
        (item) => item.disabled && item.badge === "Coming soon",
      ),
    ).toBe(true);
  });
});

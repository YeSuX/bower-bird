export type AppShellNavigationItem = {
  label: string;
  disabled: boolean;
  badge: "Coming soon";
};

/**
 * M0.8 只交付 AppShell 空框架。
 *
 * 左侧导航需要让用户看到未来信息架构，但不能进入尚未实现的页面。
 */
export const APP_SHELL_NAVIGATION: AppShellNavigationItem[] = [
  { label: "资料", disabled: true, badge: "Coming soon" },
  { label: "搜索", disabled: true, badge: "Coming soon" },
  { label: "知识卡片", disabled: true, badge: "Coming soon" },
  { label: "冲突处理", disabled: true, badge: "Coming soon" },
  { label: "Eval", disabled: true, badge: "Coming soon" },
];

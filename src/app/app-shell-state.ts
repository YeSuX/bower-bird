export type AppShellNavigationItem = {
  label: string;
  disabled: boolean;
  badge?: "Active" | "Coming soon";
};

/**
 * AppShell 的一级导航。
 *
 * M1 已开放资料页，其余入口保留信息架构和 coming soon 状态。
 */
export const APP_SHELL_NAVIGATION: AppShellNavigationItem[] = [
  { label: "资料", disabled: false, badge: "Active" },
  { label: "搜索", disabled: true, badge: "Coming soon" },
  { label: "知识卡片", disabled: true, badge: "Coming soon" },
  { label: "冲突处理", disabled: true, badge: "Coming soon" },
  { label: "Eval", disabled: true, badge: "Coming soon" },
];

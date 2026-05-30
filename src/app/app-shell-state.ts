export type AppShellNavigationItem = {
  label: string;
  disabled: boolean;
  badge?: string;
};

export const APP_SHELL_NAVIGATION: AppShellNavigationItem[] = [
  { label: "Sources", disabled: false },
  { label: "Search", disabled: false },
  { label: "Vault", disabled: false },
  { label: "Conflicts", disabled: false, badge: "3" },
  { label: "MCP", disabled: false },
  { label: "Activity", disabled: false },
  { label: "Eval", disabled: false },
];

import type { AppBootState } from "@/lib/tauri";

export type StartupView = "onboarding" | "app_shell" | "vault_unavailable";

/**
 * 把 Rust command 返回的 boot state 映射成前端页面分支。
 *
 * 这个函数保持纯逻辑，方便用单元测试覆盖 M0.6 的核心验收条件：
 * - 没有 vault 进入 onboarding；
 * - 有可用 vault 进入 AppShell；
 * - 上次 vault 不可用进入恢复页面。
 */
export function resolveStartupView(state: AppBootState): StartupView {
  switch (state.status) {
    case "needs_onboarding":
      return "onboarding";
    case "vault_ready":
      return "app_shell";
    case "vault_unavailable":
      return "vault_unavailable";
  }
}

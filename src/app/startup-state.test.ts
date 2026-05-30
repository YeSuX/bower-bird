import { describe, expect, test } from "bun:test";

import { resolveStartupView } from "./startup-state";
import type { AppBootState } from "@/lib/tauri";

const vaultReadyState: AppBootState = {
  status: "vault_ready",
  vault: {
    id: "vault_001",
    path: "/tmp/bowerbird",
    display_name: "Bowerbird Demo",
    schema_version: 1,
    created_at: "2026-05-30T00:00:00Z",
    updated_at: "2026-05-30T00:00:00Z",
  },
};

describe("resolveStartupView", () => {
  test("无 vault 时进入 onboarding", () => {
    expect(
      resolveStartupView({
        status: "needs_onboarding",
        recent_vaults: [],
      }),
    ).toBe("onboarding");
  });

  test("有效 vault 直接进入 AppShell", () => {
    expect(resolveStartupView(vaultReadyState)).toBe("app_shell");
  });

  test("last vault 不可用时进入 vault unavailable", () => {
    expect(
      resolveStartupView({
        status: "vault_unavailable",
        last_vault_path: "/tmp/missing-vault",
        reason: "missing",
        recent_vaults: ["/tmp/missing-vault"],
      }),
    ).toBe("vault_unavailable");
  });
});

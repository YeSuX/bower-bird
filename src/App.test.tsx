import { describe, expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";

import { AppShell } from "./App";
import type { AppBootState } from "@/lib/tauri";

const vaultReadyState: Extract<AppBootState, { status: "vault_ready" }> = {
  status: "vault_ready",
  vault: {
    id: "vault_render_test",
    path: "/tmp/bowerbird-render-test",
    display_name: "Render Test Vault",
    schema_version: 1,
    created_at: "2026-05-30T00:00:00Z",
    updated_at: "2026-05-30T00:00:00Z",
  },
};

describe("AppShell", () => {
  test("最小渲染包含 vault 名称、路径、导航 coming soon 和空状态", () => {
    const html = renderToStaticMarkup(
      <AppShell state={vaultReadyState} onVaultChanged={() => {}} />,
    );

    expect(html).toContain("Render Test Vault");
    expect(html).toContain("/tmp/bowerbird-render-test");
    expect(html).toContain("资料");
    expect(html).toContain("Coming soon");
    expect(html).toContain("当前 vault 还没有资料");
  });
});

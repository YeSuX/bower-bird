import { describe, expect, test } from "bun:test";

import {
  createRequestGate,
  createVaultFromPickedDirectory,
  openVaultFromPickedDirectory,
  toOnboardingError,
} from "./onboarding-flow";
import type { AppError, VaultInfo } from "@/lib/tauri";

const demoVault: VaultInfo = {
  id: "vault_001",
  path: "/tmp/bowerbird",
  display_name: "Bowerbird",
  schema_version: 1,
  created_at: "2026-05-30T00:00:00Z",
  updated_at: "2026-05-30T00:00:00Z",
};

const canceledError: AppError = {
  code: "DIALOG_CANCELED",
  message: "User canceled the directory picker.",
};

const notWritableError: AppError = {
  code: "VAULT_PATH_NOT_WRITABLE",
  message: "Vault path is not writable.",
  recovery_hint: "Choose an empty directory that your user can write to.",
};

describe("createVaultFromPickedDirectory", () => {
  test("用户取消目录选择时返回 canceled 且不会创建 vault", async () => {
    let createCalls = 0;

    const outcome = await createVaultFromPickedDirectory({
      pickVaultDirectory: async () => null,
      createVault: async () => {
        createCalls += 1;
        return { vault: demoVault };
      },
    });

    expect(outcome.status).toBe("canceled");
    expect(createCalls).toBe(0);
  });

  test("目录选择 command 抛出 DIALOG_CANCELED 时不转换成错误", async () => {
    const outcome = await createVaultFromPickedDirectory({
      pickVaultDirectory: async () => {
        throw canceledError;
      },
      createVault: async () => ({ vault: demoVault }),
    });

    expect(outcome.status).toBe("canceled");
  });

  test("创建成功后返回 vault 信息", async () => {
    const outcome = await createVaultFromPickedDirectory({
      pickVaultDirectory: async () => ({ path: demoVault.path }),
      createVault: async (request) => ({
        vault: {
          ...demoVault,
          path: request.path,
        },
      }),
    });

    expect(outcome).toEqual({ status: "created", vault: demoVault });
  });

  test("创建失败时保留 recovery hint", async () => {
    const outcome = await createVaultFromPickedDirectory({
      pickVaultDirectory: async () => ({ path: demoVault.path }),
      createVault: async () => {
        throw notWritableError;
      },
    });

    expect(outcome).toEqual({
      status: "failed",
      error: {
        title: "VAULT_PATH_NOT_WRITABLE",
        message: "Vault path is not writable.",
        detail: null,
        recoveryHint: "Choose an empty directory that your user can write to.",
      },
    });
  });

  test("创建失败但 command 未提供 recovery hint 时使用默认恢复建议", async () => {
    const outcome = await createVaultFromPickedDirectory({
      pickVaultDirectory: async () => ({ path: demoVault.path }),
      createVault: async () => {
        throw {
          code: "VAULT_ALREADY_EXISTS",
          message: "Vault already exists.",
        } satisfies AppError;
      },
    });

    expect(outcome).toEqual({
      status: "failed",
      error: {
        title: "VAULT_ALREADY_EXISTS",
        message: "Vault already exists.",
        detail: null,
        recoveryHint: "请重新选择一个空目录后再试。",
      },
    });
  });
});

describe("openVaultFromPickedDirectory", () => {
  test("用户取消目录选择时返回 canceled 且不会打开 vault", async () => {
    let openCalls = 0;

    const outcome = await openVaultFromPickedDirectory({
      pickVaultDirectory: async () => null,
      openExistingVault: async () => {
        openCalls += 1;
        return { vault: demoVault };
      },
    });

    expect(outcome.status).toBe("canceled");
    expect(openCalls).toBe(0);
  });

  test("打开已有 vault 成功后返回 vault 信息", async () => {
    const outcome = await openVaultFromPickedDirectory({
      pickVaultDirectory: async () => ({ path: demoVault.path }),
      openExistingVault: async (request) => ({
        vault: {
          ...demoVault,
          path: request.path,
        },
      }),
    });

    expect(outcome).toEqual({ status: "opened", vault: demoVault });
  });

  test("打开已有 vault 失败时显示 recovery hint", async () => {
    const outcome = await openVaultFromPickedDirectory({
      pickVaultDirectory: async () => ({ path: demoVault.path }),
      openExistingVault: async () => {
        throw {
          code: "VAULT_MANIFEST_INVALID",
          message: "Vault manifest is invalid.",
          recovery_hint: "Choose a folder that contains bowerbird-vault.json.",
        } satisfies AppError;
      },
    });

    expect(outcome).toEqual({
      status: "failed",
      error: {
        title: "VAULT_MANIFEST_INVALID",
        message: "Vault manifest is invalid.",
        detail: null,
        recoveryHint: "Choose a folder that contains bowerbird-vault.json.",
      },
    });
  });
});

describe("toOnboardingError", () => {
  test("取消选择不会产生可见错误", () => {
    expect(toOnboardingError(canceledError)).toBeNull();
  });
});

describe("createRequestGate", () => {
  test("前一个请求未结束时会跳过后续请求", async () => {
    const gate = createRequestGate();
    let releaseRequest: () => void = () => {};
    let callCount = 0;

    const first = gate.run(
      () =>
        new Promise<string>((resolve) => {
          callCount += 1;
          releaseRequest = () => resolve("created");
        }),
    );
    const second = gate.run(async () => {
      callCount += 1;
      return "duplicate";
    });

    expect(await second).toEqual({ status: "skipped" });
    releaseRequest();
    expect(await first).toEqual({ status: "completed", value: "created" });
    expect(callCount).toBe(1);
  });
});

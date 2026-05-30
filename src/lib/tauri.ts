import { invoke } from "@tauri-apps/api/core";

/**
 * Rust 侧 `AppErrorCode` 的 TypeScript 镜像。
 *
 * Rust 使用 serde 的 SCREAMING_SNAKE_CASE 输出，前端可以直接按这些字符串做分支。
 */
export type AppErrorCode =
  | "VAULT_PATH_NOT_FOUND"
  | "VAULT_PATH_NOT_WRITABLE"
  | "VAULT_ALREADY_EXISTS"
  | "VAULT_MANIFEST_INVALID"
  | "VAULT_BOOTSTRAP_PARTIAL_FAILURE"
  | "CONFIG_READ_FAILED"
  | "CONFIG_WRITE_FAILED"
  | "DIALOG_CANCELED"
  | "DATABASE_OPEN_FAILED"
  | "DATABASE_MIGRATION_FAILED"
  | "DATABASE_SCHEMA_INVALID";

/**
 * Rust 侧统一错误结构。
 *
 * 所有 M0 command 的 Err 都应序列化成这个形状，避免前端收到不可解释的字符串错误。
 */
export type AppError = {
  code: AppErrorCode;
  message: string;
  detail?: string | null;
  recovery_hint?: string | null;
};

export type VaultInfo = {
  id: string;
  path: string;
  display_name: string;
  schema_version: number;
  created_at: string;
  updated_at: string;
};

export type AppBootState =
  | {
      status: "needs_onboarding";
      recent_vaults: string[];
    }
  | {
      status: "vault_ready";
      vault: VaultInfo;
    }
  | {
      status: "vault_unavailable";
      last_vault_path: string;
      reason: "missing" | "permission_denied" | "invalid_manifest";
      recent_vaults: string[];
    };

export type PickVaultDirectoryResult = {
  path: string;
};

export type CreateVaultRequest = {
  path: string;
  display_name?: string | null;
};

export type CreateVaultResult = {
  vault: VaultInfo;
};

export type OpenExistingVaultRequest = {
  path: string;
};

export type OpenExistingVaultResult = {
  vault: VaultInfo;
};

export function getAppBootState(): Promise<AppBootState> {
  return invoke<AppBootState>("get_app_boot_state");
}

export function pickVaultDirectory(): Promise<PickVaultDirectoryResult | null> {
  return invoke<PickVaultDirectoryResult | null>("pick_vault_directory");
}

export function createVault(
  request: CreateVaultRequest,
): Promise<CreateVaultResult> {
  return invoke<CreateVaultResult>("create_vault", { request });
}

export function openExistingVault(
  request: OpenExistingVaultRequest,
): Promise<OpenExistingVaultResult> {
  return invoke<OpenExistingVaultResult>("open_existing_vault", { request });
}

export function getCurrentVault(): Promise<VaultInfo> {
  return invoke<VaultInfo>("get_current_vault");
}

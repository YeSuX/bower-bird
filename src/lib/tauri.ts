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
  | "DATABASE_SCHEMA_INVALID"
  | "PERMISSION_DENIED"
  | "PERMISSION_READ_FAILED"
  | "PERMISSION_WRITE_FAILED"
  | "SOURCE_PATH_NOT_FOUND"
  | "SOURCE_UNSUPPORTED_TYPE"
  | "SOURCE_URL_INVALID"
  | "SOURCE_REGISTRY_FAILED"
  | "GIT_REPO_INVALID";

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

export type PickSourceFileResult = {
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

export type SourceType = "markdown" | "pdf" | "url" | "git_repo";

export type SourceStatus =
  | "registered"
  | "changed"
  | "permission_revoked"
  | "failed";

export type SourceRecord = {
  id: string;
  source_type: SourceType;
  uri: string;
  title?: string | null;
  content_hash?: string | null;
  imported_at: string;
  updated_at: string;
  status: SourceStatus;
  metadata_json: string;
};

export type PermissionScopeType = "file" | "directory" | "git_repo";

export type PermissionStatus = "active" | "revoked";

export type PermissionGrant = {
  id: string;
  scope_type: PermissionScopeType;
  path: string;
  status: PermissionStatus;
  granted_at: string;
  revoked_at?: string | null;
};

export type AddLocalSourceKind = "file" | "directory" | "git_repo";

export type AddLocalSourceRequest = {
  path: string;
  source_kind?: AddLocalSourceKind | null;
};

export type AddLocalSourceResult = {
  sources: SourceRecord[];
  permission: PermissionGrant;
};

export type AddUrlSourceRequest = {
  url: string;
};

export type AddUrlSourceResult = {
  source: SourceRecord;
};

export type ListSourcesRequest = {
  status?: SourceStatus | null;
};

export type ListSourcesResult = {
  sources: SourceRecord[];
};

export type RevokePermissionRequest = {
  permission_id: string;
};

export type RevokePermissionResult = {
  permission: PermissionGrant;
};

export type RescanSourceScopeRequest = {
  permission_id: string;
};

export type RescanSourceScopeResult = {
  sources: SourceRecord[];
};

export function getAppBootState(): Promise<AppBootState> {
  return invoke<AppBootState>("get_app_boot_state");
}

export function pickVaultDirectory(): Promise<PickVaultDirectoryResult | null> {
  return invoke<PickVaultDirectoryResult | null>("pick_vault_directory");
}

export function pickSourceFile(): Promise<PickSourceFileResult | null> {
  return invoke<PickSourceFileResult | null>("pick_source_file");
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

export function addLocalSource(
  request: AddLocalSourceRequest,
): Promise<AddLocalSourceResult> {
  return invoke<AddLocalSourceResult>("add_local_source", { request });
}

export function addUrlSource(
  request: AddUrlSourceRequest,
): Promise<AddUrlSourceResult> {
  return invoke<AddUrlSourceResult>("add_url_source", { request });
}

export function listSources(
  request?: ListSourcesRequest,
): Promise<ListSourcesResult> {
  return invoke<ListSourcesResult>("list_sources", { request: request ?? null });
}

export function revokePermission(
  request: RevokePermissionRequest,
): Promise<RevokePermissionResult> {
  return invoke<RevokePermissionResult>("revoke_permission", { request });
}

export function rescanSourceScope(
  request: RescanSourceScopeRequest,
): Promise<RescanSourceScopeResult> {
  return invoke<RescanSourceScopeResult>("rescan_source_scope", { request });
}

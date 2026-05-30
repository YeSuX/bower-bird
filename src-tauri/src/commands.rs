use std::{
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

use crate::{
    config::AppConfigStore,
    db::initialize_vault_database,
    errors::{AppError, AppErrorCode},
    vault::{
        bootstrap::{bootstrap_vault, VaultBootstrapRequest, VaultInfo},
        manifest::read_manifest,
    },
};

const APP_CONFIG_FILE_NAME: &str = "app-config.json";

/// 返回当前 Rust crate 的版本号。
///
/// 这是 Task 0.2 的最小 Tauri command，用来验证 command 注册链路：
/// `commands.rs` -> `app.rs` -> `tauri::Builder::invoke_handler`。
#[tauri::command]
pub fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// 前端启动时需要的 boot state。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum AppBootStateResponse {
    NeedsOnboarding {
        recent_vaults: Vec<String>,
    },
    VaultReady {
        vault: VaultInfo,
    },
    VaultUnavailable {
        last_vault_path: String,
        reason: String,
        recent_vaults: Vec<String>,
    },
}

/// 系统目录选择器返回值。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PickVaultDirectoryResult {
    pub path: String,
}

/// 创建 vault 的 command 请求。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateVaultRequest {
    pub path: String,
    pub display_name: Option<String>,
}

/// 创建 vault 的 command 返回。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateVaultResult {
    pub vault: VaultInfo,
}

/// 打开已有 vault 的 command 请求。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenExistingVaultRequest {
    pub path: String,
}

/// 打开已有 vault 的 command 返回。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenExistingVaultResult {
    pub vault: VaultInfo,
}

/// 获取 app boot state。
#[tauri::command]
pub fn get_app_boot_state(app: AppHandle) -> Result<AppBootStateResponse, AppError> {
    let store = app_config_store(&app)?;
    get_app_boot_state_from_store(&store)
}

/// 打开系统目录选择器。
///
/// 用户取消选择时返回 `Ok(None)`，不把取消当成错误。
#[tauri::command]
pub async fn pick_vault_directory(
    app: AppHandle,
) -> Result<Option<PickVaultDirectoryResult>, AppError> {
    let Some(folder) = app.dialog().file().blocking_pick_folder() else {
        return Ok(None);
    };

    let path = folder.into_path().map_err(|error| {
        AppError::new(
            AppErrorCode::DialogCanceled,
            "Selected folder could not be converted to a local path.",
        )
        .with_detail(error.to_string())
        .with_recovery_hint("Choose a local folder on this device.")
    })?;

    Ok(Some(PickVaultDirectoryResult {
        path: path.to_string_lossy().to_string(),
    }))
}

/// 创建新 vault。
#[tauri::command]
pub fn create_vault(
    app: AppHandle,
    request: CreateVaultRequest,
) -> Result<CreateVaultResult, AppError> {
    let store = app_config_store(&app)?;
    create_vault_with_store(request, &store, generate_vault_id(), current_timestamp())
}

/// 打开已有 vault。
#[tauri::command]
pub fn open_existing_vault(
    app: AppHandle,
    request: OpenExistingVaultRequest,
) -> Result<OpenExistingVaultResult, AppError> {
    let store = app_config_store(&app)?;
    open_existing_vault_with_store(request, &store, current_timestamp())
}

/// 获取当前 vault。
#[tauri::command]
pub fn get_current_vault(app: AppHandle) -> Result<VaultInfo, AppError> {
    let store = app_config_store(&app)?;
    get_current_vault_from_store(&store)
}

pub fn get_app_boot_state_from_store(
    store: &AppConfigStore,
) -> Result<AppBootStateResponse, AppError> {
    let config = store.load()?;

    let Some(last_vault_path) = config.last_opened_vault_path.clone() else {
        return Ok(AppBootStateResponse::NeedsOnboarding {
            recent_vaults: config.recent_vaults,
        });
    };

    match vault_info_from_path(Path::new(&last_vault_path)) {
        Ok(vault) => {
            initialize_vault_database(&vault.path)?;
            Ok(AppBootStateResponse::VaultReady { vault })
        }
        Err(error) => Ok(AppBootStateResponse::VaultUnavailable {
            last_vault_path,
            reason: boot_unavailable_reason(&error).to_string(),
            recent_vaults: config.recent_vaults,
        }),
    }
}

pub fn create_vault_with_store(
    request: CreateVaultRequest,
    store: &AppConfigStore,
    vault_id: String,
    created_at: String,
) -> Result<CreateVaultResult, AppError> {
    let mut bootstrap_request =
        VaultBootstrapRequest::new(PathBuf::from(&request.path), vault_id, created_at);

    if let Some(display_name) = request.display_name {
        bootstrap_request.display_name = display_name;
    }

    let vault = bootstrap_vault(&bootstrap_request)?;
    initialize_vault_database(&vault.path)?;
    store.record_opened_vault(&vault.path, vault.updated_at.clone())?;

    Ok(CreateVaultResult { vault })
}

pub fn open_existing_vault_with_store(
    request: OpenExistingVaultRequest,
    store: &AppConfigStore,
    opened_at: String,
) -> Result<OpenExistingVaultResult, AppError> {
    let vault_path = PathBuf::from(request.path);
    let vault = vault_info_from_path(&vault_path)?;
    initialize_vault_database(&vault.path)?;
    store.record_opened_vault(&vault_path, opened_at)?;

    Ok(OpenExistingVaultResult { vault })
}

pub fn get_current_vault_from_store(store: &AppConfigStore) -> Result<VaultInfo, AppError> {
    let config = store.load()?;
    let Some(last_vault_path) = config.last_opened_vault_path else {
        return Err(AppError::new(
            AppErrorCode::VaultPathNotFound,
            "No current vault is recorded in app config.",
        )
        .with_recovery_hint("Create or open a vault first."));
    };

    let vault = vault_info_from_path(Path::new(&last_vault_path))?;
    initialize_vault_database(&vault.path)?;

    Ok(vault)
}

fn app_config_store(app: &AppHandle) -> Result<AppConfigStore, AppError> {
    let config_dir = app.path().app_config_dir().map_err(|error| {
        AppError::new(
            AppErrorCode::ConfigReadFailed,
            "App config directory could not be resolved.",
        )
        .with_detail(error.to_string())
        .with_recovery_hint("Check that the application can access its local config directory.")
    })?;

    Ok(AppConfigStore::new(config_dir.join(APP_CONFIG_FILE_NAME)))
}

fn vault_info_from_path(vault_path: &Path) -> Result<VaultInfo, AppError> {
    let manifest = read_manifest(vault_path)?;
    Ok(VaultInfo::from_manifest(vault_path.to_path_buf(), manifest))
}

fn boot_unavailable_reason(error: &AppError) -> &'static str {
    match error.code {
        AppErrorCode::VaultPathNotFound => "missing",
        AppErrorCode::VaultPathNotWritable => "permission_denied",
        AppErrorCode::VaultManifestInvalid => "invalid_manifest",
        _ => "missing",
    }
}

fn generate_vault_id() -> String {
    format!("vault_{}", timestamp_nanos())
}

fn current_timestamp() -> String {
    format!("unix:{}", timestamp_nanos())
}

fn timestamp_nanos() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time should be after UNIX_EPOCH")
        .as_nanos()
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    use crate::{
        commands::{
            create_vault_with_store, get_app_boot_state_from_store, get_current_vault_from_store,
            open_existing_vault_with_store, AppBootStateResponse, CreateVaultRequest,
            OpenExistingVaultRequest,
        },
        config::AppConfigStore,
        db::current_schema_version,
        errors::AppErrorCode,
        vault::manifest::VaultManifest,
    };

    fn unique_temp_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time should be after UNIX_EPOCH")
            .as_nanos();
        std::env::temp_dir().join(format!("bowerbird-command-{name}-{nanos}"))
    }

    fn store_at(name: &str) -> AppConfigStore {
        AppConfigStore::new(unique_temp_path(name).join("app-config.json"))
    }

    #[test]
    fn boot_state_without_config_returns_needs_onboarding() {
        let store = store_at("missing-config");

        let state = get_app_boot_state_from_store(&store)
            .expect("missing config should be a recoverable boot state");

        assert_eq!(
            state,
            AppBootStateResponse::NeedsOnboarding {
                recent_vaults: Vec::new()
            }
        );
    }

    #[test]
    fn create_vault_writes_config_and_returns_vault_info() {
        let store = store_at("create-vault");
        let vault_path = unique_temp_path("new-vault");

        let result = create_vault_with_store(
            CreateVaultRequest {
                path: vault_path.to_string_lossy().to_string(),
                display_name: Some("My Vault".to_string()),
            },
            &store,
            "vault_command_test".to_string(),
            "2026-05-30T00:00:00Z".to_string(),
        )
        .expect("create_vault should bootstrap and persist config");

        assert_eq!(result.vault.id, "vault_command_test");
        assert_eq!(result.vault.display_name, "My Vault");
        assert_eq!(
            store
                .load()
                .expect("config should be readable")
                .last_opened_vault_path,
            Some(vault_path.to_string_lossy().to_string())
        );
        assert_eq!(
            current_schema_version(&vault_path).expect("schema version should be readable"),
            1
        );

        let _ = fs::remove_dir_all(vault_path);
    }

    #[test]
    fn open_existing_vault_records_it_as_current() {
        let store = store_at("open-vault");
        let vault_path = unique_temp_path("existing-vault");
        fs::create_dir_all(&vault_path).expect("test should create vault dir");
        let manifest = VaultManifest::new(
            "vault_existing".to_string(),
            "Existing Vault".to_string(),
            "2026-05-30T00:00:00Z".to_string(),
        );
        fs::write(
            vault_path.join("bowerbird-vault.json"),
            serde_json::to_string_pretty(&manifest).expect("manifest should serialize"),
        )
        .expect("test should write manifest");

        let result = open_existing_vault_with_store(
            OpenExistingVaultRequest {
                path: vault_path.to_string_lossy().to_string(),
            },
            &store,
            "2026-05-30T00:01:00Z".to_string(),
        )
        .expect("open_existing_vault should read manifest and persist config");

        assert_eq!(result.vault.id, "vault_existing");
        assert_eq!(
            store
                .load()
                .expect("config should be readable")
                .last_opened_vault_path,
            Some(vault_path.to_string_lossy().to_string())
        );
        assert_eq!(
            current_schema_version(&vault_path).expect("schema version should be readable"),
            1
        );

        let _ = fs::remove_dir_all(vault_path);
    }

    #[test]
    fn boot_state_migrates_last_opened_vault_database() {
        let store = store_at("boot-migrates-db");
        let vault_path = unique_temp_path("boot-migrates-db-dir");
        fs::create_dir_all(&vault_path).expect("test should create vault dir");
        let manifest = VaultManifest::new(
            "vault_boot_migrates_db".to_string(),
            "Boot Migrates DB".to_string(),
            "2026-05-30T00:00:00Z".to_string(),
        );
        fs::write(
            vault_path.join("bowerbird-vault.json"),
            serde_json::to_string_pretty(&manifest).expect("manifest should serialize"),
        )
        .expect("test should write manifest");
        store
            .record_opened_vault(&vault_path, "2026-05-30T00:00:00Z")
            .expect("test should write config");

        let state = get_app_boot_state_from_store(&store)
            .expect("valid last vault should boot successfully");

        assert_eq!(
            state,
            AppBootStateResponse::VaultReady {
                vault: crate::vault::bootstrap::VaultInfo::from_manifest(
                    vault_path.clone(),
                    manifest
                )
            }
        );
        assert_eq!(
            current_schema_version(&vault_path).expect("schema version should be readable"),
            1
        );

        let _ = fs::remove_dir_all(vault_path);
    }

    #[test]
    fn current_vault_uses_last_opened_config_path() {
        let store = store_at("current-vault");
        let vault_path = unique_temp_path("current-vault-dir");
        create_vault_with_store(
            CreateVaultRequest {
                path: vault_path.to_string_lossy().to_string(),
                display_name: None,
            },
            &store,
            "vault_current".to_string(),
            "2026-05-30T00:00:00Z".to_string(),
        )
        .expect("create_vault should persist config");

        let result = get_current_vault_from_store(&store)
            .expect("current vault should load from app config");

        assert_eq!(result.id, "vault_current");

        let _ = fs::remove_dir_all(vault_path);
    }

    #[test]
    fn boot_state_reports_unavailable_when_last_vault_manifest_is_missing() {
        let store = store_at("missing-vault");
        let missing_vault = unique_temp_path("missing-vault-dir");
        store
            .record_opened_vault(&missing_vault, "2026-05-30T00:00:00Z")
            .expect("test should write last opened path");

        let state = get_app_boot_state_from_store(&store)
            .expect("missing vault should be represented as boot state");

        assert_eq!(
            state,
            AppBootStateResponse::VaultUnavailable {
                last_vault_path: missing_vault.to_string_lossy().to_string(),
                reason: "missing".to_string(),
                recent_vaults: vec![missing_vault.to_string_lossy().to_string()]
            }
        );
    }

    #[test]
    fn invalid_manifest_error_stays_structured() {
        let store = store_at("invalid-manifest");
        let vault_path = unique_temp_path("invalid-manifest-dir");
        fs::create_dir_all(&vault_path).expect("test should create vault dir");
        fs::write(vault_path.join("bowerbird-vault.json"), "{ broken")
            .expect("test should write invalid manifest");

        let error = open_existing_vault_with_store(
            OpenExistingVaultRequest {
                path: vault_path.to_string_lossy().to_string(),
            },
            &store,
            "2026-05-30T00:01:00Z".to_string(),
        )
        .expect_err("invalid manifest should return AppError");

        assert_eq!(error.code, AppErrorCode::VaultManifestInvalid);

        let _ = fs::remove_dir_all(vault_path);
    }
}

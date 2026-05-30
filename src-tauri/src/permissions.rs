use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::errors::{AppError, AppErrorCode};

pub const PERMISSIONS_SCHEMA_VERSION: u32 = 1;
const PERMISSIONS_FILE_PATH: &str = "config/permissions.json";

/// 本地授权的作用域类型。
///
/// M1 先记录用户显式授权过的文件、目录和 Git repo 根目录；后续扫描器只能在
/// active grant 覆盖的路径内读取资料。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionScopeType {
    File,
    Directory,
    GitRepo,
}

/// 授权记录当前状态。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionStatus {
    Active,
    Revoked,
}

/// 一条本地路径授权。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionGrant {
    pub id: String,
    pub scope_type: PermissionScopeType,
    pub path: PathBuf,
    pub status: PermissionStatus,
    pub granted_at: String,
    pub revoked_at: Option<String>,
}

/// vault 内的权限配置文件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionsConfig {
    pub schema_version: u32,
    pub grants: Vec<PermissionGrant>,
}

impl Default for PermissionsConfig {
    fn default() -> Self {
        Self {
            schema_version: PERMISSIONS_SCHEMA_VERSION,
            grants: Vec::new(),
        }
    }
}

/// 负责读写 `config/permissions.json`。
///
/// 它不直接弹系统授权框；Tauri 选择器返回的路径会被视为一次用户显式授权，然后
/// 写入这个 store，供扫描和重新扫描时校验。
pub struct PermissionStore {
    vault_path: PathBuf,
}

impl PermissionStore {
    pub fn new(vault_path: impl Into<PathBuf>) -> Self {
        Self {
            vault_path: vault_path.into(),
        }
    }

    pub fn file_path(&self) -> PathBuf {
        self.vault_path.join(PERMISSIONS_FILE_PATH)
    }

    pub fn load(&self) -> Result<PermissionsConfig, AppError> {
        let path = self.file_path();

        if !path.exists() {
            return Ok(PermissionsConfig::default());
        }

        let raw = fs::read_to_string(&path).map_err(|error| {
            AppError::new(
                AppErrorCode::PermissionReadFailed,
                "Permissions config could not be read.",
            )
            .with_detail(error.to_string())
            .with_recovery_hint("Check that the vault config folder is readable.")
        })?;

        if raw.trim().is_empty() || raw.trim() == "{}" {
            return Ok(PermissionsConfig::default());
        }

        serde_json::from_str(&raw).map_err(|error| {
            AppError::new(
                AppErrorCode::PermissionReadFailed,
                "Permissions config is invalid JSON.",
            )
            .with_detail(error.to_string())
            .with_recovery_hint("Fix or remove config/permissions.json, then retry.")
        })
    }

    pub fn save(&self, config: &PermissionsConfig) -> Result<(), AppError> {
        let path = self.file_path();
        let parent = path.parent().ok_or_else(|| {
            AppError::new(
                AppErrorCode::PermissionWriteFailed,
                "Permissions config path has no parent directory.",
            )
        })?;

        fs::create_dir_all(parent).map_err(|error| {
            AppError::new(
                AppErrorCode::PermissionWriteFailed,
                "Permissions config directory could not be created.",
            )
            .with_detail(error.to_string())
            .with_recovery_hint("Check that the vault folder is writable.")
        })?;

        let content = serde_json::to_string_pretty(config).map_err(|error| {
            AppError::new(
                AppErrorCode::PermissionWriteFailed,
                "Permissions config could not be serialized.",
            )
            .with_detail(error.to_string())
        })?;

        fs::write(&path, content).map_err(|error| {
            AppError::new(
                AppErrorCode::PermissionWriteFailed,
                "Permissions config could not be written.",
            )
            .with_detail(error.to_string())
            .with_recovery_hint("Check that the vault folder is writable.")
        })
    }

    pub fn grant(
        &self,
        scope_type: PermissionScopeType,
        path: impl AsRef<Path>,
        granted_at: String,
    ) -> Result<PermissionGrant, AppError> {
        let normalized_path = normalize_existing_path(path.as_ref())?;
        let mut config = self.load()?;

        if let Some(existing) = config.grants.iter_mut().find(|grant| {
            grant.scope_type == scope_type && normalize_for_compare(&grant.path) == normalized_path
        }) {
            existing.status = PermissionStatus::Active;
            existing.revoked_at = None;
            existing.granted_at = granted_at.clone();
            let grant = existing.clone();
            self.save(&config)?;
            return Ok(grant);
        }

        let grant = PermissionGrant {
            id: format!(
                "perm_{}",
                stable_hash_hex(&format!(
                    "{}:{}:{}",
                    scope_type_label(&scope_type),
                    normalized_path.to_string_lossy(),
                    granted_at
                ))
            ),
            scope_type,
            path: normalized_path,
            status: PermissionStatus::Active,
            granted_at,
            revoked_at: None,
        };

        config.grants.push(grant.clone());
        self.save(&config)?;
        Ok(grant)
    }

    pub fn revoke(
        &self,
        permission_id: &str,
        revoked_at: String,
    ) -> Result<PermissionGrant, AppError> {
        let mut config = self.load()?;
        let Some(grant) = config
            .grants
            .iter_mut()
            .find(|grant| grant.id == permission_id)
        else {
            return Err(AppError::new(
                AppErrorCode::PermissionDenied,
                "Permission grant was not found.",
            )
            .with_recovery_hint("Refresh the source list and choose an active permission."));
        };

        grant.status = PermissionStatus::Revoked;
        grant.revoked_at = Some(revoked_at);
        let grant = grant.clone();
        self.save(&config)?;

        Ok(grant)
    }

    pub fn active_grant(&self, permission_id: &str) -> Result<PermissionGrant, AppError> {
        let config = self.load()?;
        config
            .grants
            .into_iter()
            .find(|grant| grant.id == permission_id && grant.status == PermissionStatus::Active)
            .ok_or_else(|| {
                AppError::new(
                    AppErrorCode::PermissionDenied,
                    "Permission grant is not active.",
                )
                .with_recovery_hint("Re-add the source before rescanning it.")
            })
    }

    pub fn assert_path_allowed(&self, path: impl AsRef<Path>) -> Result<(), AppError> {
        if self.is_path_allowed(path.as_ref())? {
            return Ok(());
        }

        Err(AppError::new(
            AppErrorCode::PermissionDenied,
            "Path is outside active source permissions.",
        )
        .with_detail(path.as_ref().to_string_lossy().to_string())
        .with_recovery_hint("Add the file, directory, or repo again to grant access."))
    }

    pub fn is_path_allowed(&self, path: &Path) -> Result<bool, AppError> {
        let normalized_path = normalize_existing_path(path)?;
        let config = self.load()?;

        Ok(config.grants.iter().any(|grant| {
            grant.status == PermissionStatus::Active
                && match grant.scope_type {
                    PermissionScopeType::File => {
                        normalize_for_compare(&grant.path) == normalized_path
                    }
                    PermissionScopeType::Directory | PermissionScopeType::GitRepo => {
                        normalized_path.starts_with(normalize_for_compare(&grant.path))
                    }
                }
        }))
    }
}

fn normalize_existing_path(path: &Path) -> Result<PathBuf, AppError> {
    fs::canonicalize(path).map_err(|error| {
        AppError::new(
            AppErrorCode::SourcePathNotFound,
            "Source path does not exist.",
        )
        .with_detail(error.to_string())
        .with_recovery_hint("Choose an existing local file, directory, or Git repo.")
    })
}

fn normalize_for_compare(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn scope_type_label(scope_type: &PermissionScopeType) -> &'static str {
    match scope_type {
        PermissionScopeType::File => "file",
        PermissionScopeType::Directory => "directory",
        PermissionScopeType::GitRepo => "git_repo",
    }
}

pub(crate) fn stable_hash_hex(value: &str) -> String {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in value.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    use super::{PermissionScopeType, PermissionStatus, PermissionStore, PermissionsConfig};

    fn unique_temp_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time should be after UNIX_EPOCH")
            .as_nanos();
        std::env::temp_dir().join(format!("bowerbird-permissions-{name}-{nanos}"))
    }

    #[test]
    fn missing_or_empty_permissions_config_loads_default() {
        let vault_path = unique_temp_path("default");
        let store = PermissionStore::new(&vault_path);

        assert_eq!(
            store.load().expect("missing config should be default"),
            PermissionsConfig::default()
        );

        fs::create_dir_all(vault_path.join("config")).expect("test should create config dir");
        fs::write(vault_path.join("config/permissions.json"), "{}")
            .expect("test should write empty config");

        assert_eq!(
            store.load().expect("empty object should be default"),
            PermissionsConfig::default()
        );

        let _ = fs::remove_dir_all(vault_path);
    }

    #[test]
    fn directory_grant_allows_children_until_revoked() {
        let vault_path = unique_temp_path("grant-dir");
        let source_dir = unique_temp_path("source-dir");
        fs::create_dir_all(source_dir.join("notes")).expect("test should create source dir");
        let note_path = source_dir.join("notes/project.md");
        fs::write(&note_path, "# Project").expect("test should write note");

        let store = PermissionStore::new(&vault_path);
        let grant = store
            .grant(
                PermissionScopeType::Directory,
                &source_dir,
                "2026-05-30T00:00:00Z".to_string(),
            )
            .expect("grant should be persisted");

        assert_eq!(grant.status, PermissionStatus::Active);
        assert!(
            store
                .is_path_allowed(&note_path)
                .expect("permission check should pass"),
            "child path should be covered by directory grant"
        );

        store
            .revoke(&grant.id, "2026-05-30T00:01:00Z".to_string())
            .expect("revoke should be persisted");

        assert!(
            !store
                .is_path_allowed(&note_path)
                .expect("permission check should pass"),
            "revoked grants should stop authorizing child paths"
        );

        let _ = fs::remove_dir_all(vault_path);
        let _ = fs::remove_dir_all(source_dir);
    }

    #[test]
    fn file_grant_does_not_allow_sibling_files() {
        let vault_path = unique_temp_path("grant-file");
        let source_dir = unique_temp_path("source-file");
        fs::create_dir_all(&source_dir).expect("test should create source dir");
        let allowed = source_dir.join("allowed.md");
        let sibling = source_dir.join("sibling.md");
        fs::write(&allowed, "# Allowed").expect("test should write allowed file");
        fs::write(&sibling, "# Sibling").expect("test should write sibling file");

        let store = PermissionStore::new(&vault_path);
        store
            .grant(
                PermissionScopeType::File,
                &allowed,
                "2026-05-30T00:00:00Z".to_string(),
            )
            .expect("grant should be persisted");

        assert!(store
            .is_path_allowed(&allowed)
            .expect("permission check should pass"));
        assert!(!store
            .is_path_allowed(&sibling)
            .expect("permission check should pass"));

        let _ = fs::remove_dir_all(vault_path);
        let _ = fs::remove_dir_all(source_dir);
    }
}

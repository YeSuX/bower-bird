use std::{
    fs::{self, File},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{
    errors::{AppError, AppErrorCode},
    vault::manifest::VaultManifest,
};

/// M0 vault 初始化需要创建的相对路径清单。
///
/// 这个清单只描述最终布局，供 UI、测试和后续文档展示使用。
const REQUIRED_VAULT_PATHS: &[&str] = &[
    "bowerbird.sqlite",
    "indexes/fts",
    "indexes/vector",
    "sources/extracted_text",
    "exports/eval-reports",
    "config/permissions.json",
    "config/providers.json",
    "config/mcp-clients.json",
    "bowerbird-vault.json",
];

/// 实际 bootstrap 时执行的文件系统步骤。
///
/// 目录和文件分开描述，是为了在失败时能知道哪些路径由本次任务创建，
/// 从而安全回滚，不误删用户原有文件。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BootstrapEntry {
    Directory(&'static str),
    EmptyFile(&'static str),
    JsonFile(&'static str, BootstrapJsonFile),
}

/// M0 需要写入的 JSON 文件类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BootstrapJsonFile {
    Permissions,
    Providers,
    McpClients,
    Manifest,
}

const BOOTSTRAP_ENTRIES: &[BootstrapEntry] = &[
    BootstrapEntry::Directory("indexes/fts"),
    BootstrapEntry::Directory("indexes/vector"),
    BootstrapEntry::Directory("sources/extracted_text"),
    BootstrapEntry::Directory("exports/eval-reports"),
    BootstrapEntry::Directory("config"),
    BootstrapEntry::EmptyFile("bowerbird.sqlite"),
    BootstrapEntry::JsonFile("config/permissions.json", BootstrapJsonFile::Permissions),
    BootstrapEntry::JsonFile("config/providers.json", BootstrapJsonFile::Providers),
    BootstrapEntry::JsonFile("config/mcp-clients.json", BootstrapJsonFile::McpClients),
    BootstrapEntry::JsonFile("bowerbird-vault.json", BootstrapJsonFile::Manifest),
];

/// 创建 vault 的输入。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultBootstrapRequest {
    /// 用户选择的 vault 根目录。
    pub path: PathBuf,
    /// 显示名称，写入 manifest。
    pub display_name: String,
    /// vault 唯一标识，Task 0.5 接入 UI 后可以由调用方生成。
    pub vault_id: String,
    /// 创建时间。由调用方传入，避免 bootstrap 层依赖具体时间库。
    pub created_at: String,
}

impl VaultBootstrapRequest {
    /// 构造一个带默认展示名的 request。
    pub fn new(path: PathBuf, vault_id: String, created_at: String) -> Self {
        Self {
            path,
            display_name: "Bowerbird Vault".to_string(),
            vault_id,
            created_at,
        }
    }
}

/// 创建成功后返回给调用方的 vault 信息。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultInfo {
    pub id: String,
    pub path: PathBuf,
    pub display_name: String,
    pub schema_version: u32,
    pub created_at: String,
    pub updated_at: String,
}

impl VaultInfo {
    /// 从 manifest 和 vault 路径构造对外返回的 vault 信息。
    pub fn from_manifest(path: PathBuf, manifest: VaultManifest) -> Self {
        Self {
            id: manifest.vault_id,
            path,
            display_name: manifest.display_name,
            schema_version: manifest.schema_version,
            created_at: manifest.created_at,
            updated_at: manifest.updated_at,
        }
    }
}

/// 返回 M0 vault 的必备路径清单。
pub fn required_vault_paths() -> &'static [&'static str] {
    REQUIRED_VAULT_PATHS
}

/// 在指定目录创建一个新的 Bowerbird Vault。
///
/// 该函数保证：
/// - 空目录会被初始化为完整 vault；
/// - 已有有效 vault 会返回 `VaultAlreadyExists`；
/// - 不可写路径会返回 `VaultPathNotWritable`；
/// - 初始化中途失败时，会删除本次创建的文件和目录。
pub fn bootstrap_vault(request: &VaultBootstrapRequest) -> Result<VaultInfo, AppError> {
    bootstrap_vault_with_entries(request, BOOTSTRAP_ENTRIES)
}

fn bootstrap_vault_with_entries(
    request: &VaultBootstrapRequest,
    entries: &[BootstrapEntry],
) -> Result<VaultInfo, AppError> {
    let vault_path = &request.path;

    reject_existing_valid_vault(vault_path)?;
    ensure_target_directory_is_writable(vault_path)?;

    let manifest = VaultManifest::new(
        request.vault_id.clone(),
        request.display_name.clone(),
        request.created_at.clone(),
    );

    let mut created_paths = Vec::new();

    for entry in entries {
        let result = match entry {
            BootstrapEntry::Directory(relative_path) => {
                create_directory(vault_path, relative_path, &mut created_paths)
            }
            BootstrapEntry::EmptyFile(relative_path) => {
                create_empty_file(vault_path, relative_path, &mut created_paths)
            }
            BootstrapEntry::JsonFile(relative_path, file_type) => create_json_file(
                vault_path,
                relative_path,
                *file_type,
                &manifest,
                &mut created_paths,
            ),
        };

        if let Err(error) = result {
            rollback_created_paths(&created_paths);
            return Err(error);
        }
    }

    Ok(VaultInfo {
        id: manifest.vault_id,
        path: vault_path.clone(),
        display_name: manifest.display_name,
        schema_version: manifest.schema_version,
        created_at: manifest.created_at,
        updated_at: manifest.updated_at,
    })
}

fn reject_existing_valid_vault(vault_path: &Path) -> Result<(), AppError> {
    let manifest_path = vault_path.join("bowerbird-vault.json");

    if !manifest_path.exists() {
        return Ok(());
    }

    let manifest = fs::read_to_string(&manifest_path).map_err(|error| {
        AppError::new(
            AppErrorCode::VaultManifestInvalid,
            "Vault manifest exists but could not be read.",
        )
        .with_detail(error.to_string())
        .with_recovery_hint("Choose another folder or repair the existing vault manifest.")
    })?;

    serde_json::from_str::<VaultManifest>(&manifest).map_err(|error| {
        AppError::new(
            AppErrorCode::VaultManifestInvalid,
            "Vault manifest exists but is not valid JSON.",
        )
        .with_detail(error.to_string())
        .with_recovery_hint("Choose another folder or repair the existing vault manifest.")
    })?;

    Err(AppError::new(
        AppErrorCode::VaultAlreadyExists,
        "A valid Bowerbird Vault already exists at this path.",
    )
    .with_recovery_hint("Open the existing vault instead of creating a new one."))
}

fn ensure_target_directory_is_writable(vault_path: &Path) -> Result<(), AppError> {
    if vault_path.exists() && !vault_path.is_dir() {
        return Err(AppError::new(
            AppErrorCode::VaultPathNotWritable,
            "Vault path exists but is not a directory.",
        )
        .with_recovery_hint("Choose an empty folder for the vault."));
    }

    let existed_before = vault_path.exists();
    fs::create_dir_all(vault_path).map_err(|error| {
        AppError::new(
            AppErrorCode::VaultPathNotWritable,
            "Vault directory could not be created.",
        )
        .with_detail(error.to_string())
        .with_recovery_hint("Choose a folder that Bowerbird can write to.")
    })?;

    if existed_before && directory_has_entries(vault_path)? {
        return Err(AppError::new(
            AppErrorCode::VaultPathNotWritable,
            "Vault directory is not empty and does not contain a valid Bowerbird Vault.",
        )
        .with_recovery_hint("Choose an empty folder or open an existing Bowerbird Vault."));
    }

    let probe_path = vault_path.join(".bowerbird-write-test");
    match File::create(&probe_path) {
        Ok(_) => {
            let _ = fs::remove_file(&probe_path);
            Ok(())
        }
        Err(error) => Err(AppError::new(
            AppErrorCode::VaultPathNotWritable,
            "Vault directory is not writable.",
        )
        .with_detail(error.to_string())
        .with_recovery_hint("Choose a folder that Bowerbird can write to.")),
    }
}

fn directory_has_entries(path: &Path) -> Result<bool, AppError> {
    let mut entries = fs::read_dir(path).map_err(|error| {
        AppError::new(
            AppErrorCode::VaultPathNotWritable,
            "Vault directory could not be inspected.",
        )
        .with_detail(error.to_string())
        .with_recovery_hint("Choose a folder that Bowerbird can read and write.")
    })?;

    Ok(entries.next().is_some())
}

fn create_directory(
    vault_path: &Path,
    relative_path: &str,
    created_paths: &mut Vec<PathBuf>,
) -> Result<(), AppError> {
    let mut current = vault_path.to_path_buf();

    for component in Path::new(relative_path).components() {
        current.push(component);
        if current.exists() {
            continue;
        }

        fs::create_dir(&current).map_err(|error| bootstrap_failure(relative_path, error))?;
        created_paths.push(current.clone());
    }

    Ok(())
}

fn create_empty_file(
    vault_path: &Path,
    relative_path: &str,
    created_paths: &mut Vec<PathBuf>,
) -> Result<(), AppError> {
    let path = vault_path.join(relative_path);
    File::create(&path).map_err(|error| bootstrap_failure(relative_path, error))?;
    created_paths.push(path);
    Ok(())
}

fn create_json_file(
    vault_path: &Path,
    relative_path: &str,
    file_type: BootstrapJsonFile,
    manifest: &VaultManifest,
    created_paths: &mut Vec<PathBuf>,
) -> Result<(), AppError> {
    let json = match file_type {
        BootstrapJsonFile::Permissions => serde_json::json!({
            "schema_version": 1,
            "grants": []
        }),
        BootstrapJsonFile::Providers => serde_json::json!({
            "active_provider": null,
            "providers": []
        }),
        BootstrapJsonFile::McpClients => serde_json::json!({
            "clients": []
        }),
        BootstrapJsonFile::Manifest => serde_json::to_value(manifest)
            .map_err(|error| bootstrap_failure(relative_path, error))?,
    };

    let path = vault_path.join(relative_path);
    let contents = serde_json::to_string_pretty(&json)
        .map_err(|error| bootstrap_failure(relative_path, error))?;
    fs::write(&path, format!("{contents}\n"))
        .map_err(|error| bootstrap_failure(relative_path, error))?;
    created_paths.push(path);
    Ok(())
}

fn bootstrap_failure(relative_path: &str, error: impl std::fmt::Display) -> AppError {
    AppError::new(
        AppErrorCode::VaultBootstrapPartialFailure,
        format!("Vault bootstrap failed while creating {relative_path}."),
    )
    .with_detail(error.to_string())
    .with_recovery_hint("Choose another folder and try creating the vault again.")
}

fn rollback_created_paths(created_paths: &[PathBuf]) {
    for path in created_paths.iter().rev() {
        if path.is_dir() {
            let _ = fs::remove_dir_all(path);
        } else {
            let _ = fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    use crate::{
        errors::AppErrorCode,
        vault::{
            bootstrap::{
                bootstrap_vault, bootstrap_vault_with_entries, BootstrapEntry, BootstrapJsonFile,
                VaultBootstrapRequest,
            },
            manifest::VaultManifest,
        },
    };

    fn unique_temp_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time should be after UNIX_EPOCH")
            .as_nanos();
        std::env::temp_dir().join(format!("bowerbird-{name}-{nanos}"))
    }

    fn request_for(path: PathBuf) -> VaultBootstrapRequest {
        VaultBootstrapRequest {
            path,
            display_name: "Bowerbird Vault".to_string(),
            vault_id: "vault_test".to_string(),
            created_at: "2026-05-30T00:00:00Z".to_string(),
        }
    }

    #[test]
    fn creates_complete_vault_structure_in_empty_directory() {
        let vault_path = unique_temp_path("create-success");
        fs::create_dir_all(&vault_path).expect("test should create temp directory");

        let result = bootstrap_vault(&request_for(vault_path.clone()))
            .expect("empty directory should bootstrap successfully");

        assert_eq!(result.id, "vault_test");
        assert_eq!(result.display_name, "Bowerbird Vault");
        assert!(vault_path.join("bowerbird.sqlite").is_file());
        assert_eq!(
            fs::metadata(vault_path.join("bowerbird.sqlite"))
                .expect("sqlite placeholder should have metadata")
                .len(),
            0
        );
        assert!(vault_path.join("indexes/fts").is_dir());
        assert!(vault_path.join("indexes/vector").is_dir());
        assert!(vault_path.join("sources/extracted_text").is_dir());
        assert!(vault_path.join("exports/eval-reports").is_dir());
        assert!(vault_path.join("config/permissions.json").is_file());
        assert!(vault_path.join("config/providers.json").is_file());
        assert!(vault_path.join("config/mcp-clients.json").is_file());

        let manifest_text = fs::read_to_string(vault_path.join("bowerbird-vault.json"))
            .expect("manifest should be readable");
        let manifest: VaultManifest =
            serde_json::from_str(&manifest_text).expect("manifest should be valid JSON");
        assert_eq!(manifest.vault_id, "vault_test");
        assert_eq!(manifest.display_name, "Bowerbird Vault");

        let permissions_text = fs::read_to_string(vault_path.join("config/permissions.json"))
            .expect("permissions config should be readable");
        let permissions_json: serde_json::Value =
            serde_json::from_str(&permissions_text).expect("permissions config should be JSON");
        assert_eq!(
            permissions_json,
            serde_json::json!({ "schema_version": 1, "grants": [] })
        );
        let providers_text = fs::read_to_string(vault_path.join("config/providers.json"))
            .expect("providers config should be readable");
        let providers_json: serde_json::Value =
            serde_json::from_str(&providers_text).expect("providers config should be JSON");
        assert_eq!(
            providers_json,
            serde_json::json!({ "active_provider": null, "providers": [] })
        );
        let mcp_clients_text = fs::read_to_string(vault_path.join("config/mcp-clients.json"))
            .expect("mcp clients config should be readable");
        let mcp_clients_json: serde_json::Value =
            serde_json::from_str(&mcp_clients_text).expect("mcp clients config should be JSON");
        assert_eq!(mcp_clients_json, serde_json::json!({ "clients": [] }));

        let _ = fs::remove_dir_all(vault_path);
    }

    #[test]
    fn existing_valid_vault_returns_already_exists() {
        let vault_path = unique_temp_path("already-exists");
        bootstrap_vault(&request_for(vault_path.clone()))
            .expect("initial bootstrap should succeed");

        let error = bootstrap_vault(&request_for(vault_path.clone()))
            .expect_err("second bootstrap should reject an existing valid vault");

        assert_eq!(error.code, AppErrorCode::VaultAlreadyExists);

        let _ = fs::remove_dir_all(vault_path);
    }

    #[test]
    fn file_path_returns_not_writable() {
        let vault_path = unique_temp_path("file-path");
        fs::write(&vault_path, "not a directory").expect("test should create blocking file");

        let error = bootstrap_vault(&request_for(vault_path.clone()))
            .expect_err("file path cannot be used as a vault directory");

        assert_eq!(error.code, AppErrorCode::VaultPathNotWritable);

        let _ = fs::remove_file(vault_path);
    }

    #[cfg(unix)]
    #[test]
    fn read_only_directory_returns_not_writable() {
        use std::os::unix::fs::PermissionsExt;

        let vault_path = unique_temp_path("read-only");
        fs::create_dir_all(&vault_path).expect("test should create temp directory");
        fs::set_permissions(&vault_path, fs::Permissions::from_mode(0o555))
            .expect("test should make directory read-only");

        let error = bootstrap_vault(&request_for(vault_path.clone()))
            .expect_err("read-only directory cannot be used as a vault directory");

        assert_eq!(error.code, AppErrorCode::VaultPathNotWritable);

        fs::set_permissions(&vault_path, fs::Permissions::from_mode(0o755))
            .expect("test should restore permissions for cleanup");
        let _ = fs::remove_dir_all(vault_path);
    }

    #[test]
    fn non_empty_non_vault_directory_returns_not_writable() {
        let vault_path = unique_temp_path("non-empty");
        fs::create_dir_all(&vault_path).expect("test should create temp directory");
        fs::write(vault_path.join("notes.md"), "existing user content")
            .expect("test should create existing content");

        let error = bootstrap_vault(&request_for(vault_path.clone()))
            .expect_err("non-empty non-vault directory should be rejected");

        assert_eq!(error.code, AppErrorCode::VaultPathNotWritable);
        assert!(vault_path.join("notes.md").exists());
        assert!(!vault_path.join("bowerbird-vault.json").exists());

        let _ = fs::remove_dir_all(vault_path);
    }

    #[test]
    fn partial_failure_rolls_back_created_paths() {
        let vault_path = unique_temp_path("rollback");
        fs::create_dir_all(&vault_path).expect("test should create temp directory");
        let entries = &[
            BootstrapEntry::Directory("indexes/fts"),
            BootstrapEntry::JsonFile("indexes/fts", BootstrapJsonFile::Manifest),
        ];

        let error = bootstrap_vault_with_entries(&request_for(vault_path.clone()), entries)
            .expect_err("writing JSON over a directory should fail");

        assert_eq!(error.code, AppErrorCode::VaultBootstrapPartialFailure);
        assert!(!vault_path.join("indexes/fts").exists());
        assert!(
            fs::read_dir(&vault_path)
                .expect("vault root should still be readable")
                .next()
                .is_none(),
            "rollback should leave the original empty vault directory empty"
        );

        let _ = fs::remove_dir_all(vault_path);
    }
}

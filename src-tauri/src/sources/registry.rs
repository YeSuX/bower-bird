use std::{
    fs,
    path::{Path, PathBuf},
};

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    db::{initialize_vault_database, open_vault_database},
    errors::{AppError, AppErrorCode},
    permissions::{stable_hash_hex, PermissionStore},
};

const MAX_SCAN_DEPTH: usize = 5;
const IGNORED_DIRECTORIES: &[&str] = &[".git", "node_modules", "target", "dist", "build"];
const README_CANDIDATES: &[&str] = &["README.md", "README.markdown", "README"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceType {
    Markdown,
    Pdf,
    Url,
    GitRepo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceStatus {
    Registered,
    Changed,
    PermissionRevoked,
    Failed,
}

/// `sources` 表的一行记录。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceRecord {
    pub id: String,
    pub source_type: SourceType,
    pub uri: String,
    pub title: Option<String>,
    pub content_hash: Option<String>,
    pub imported_at: String,
    pub updated_at: String,
    pub status: SourceStatus,
    pub metadata_json: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceInput {
    pub source_type: SourceType,
    pub uri: String,
    pub title: Option<String>,
    pub content_hash: Option<String>,
    pub metadata_json: String,
}

/// source registry 的数据库入口。
///
/// 它只负责 source 记录的去重、更新和查询；是否允许读取某个本地路径由
/// `PermissionStore` 在调用前完成校验。
pub struct SourceRegistry {
    connection: rusqlite::Connection,
}

impl SourceRegistry {
    pub fn open(vault_path: &Path) -> Result<Self, AppError> {
        initialize_vault_database(vault_path)?;
        let connection = open_vault_database(vault_path)?;
        Ok(Self { connection })
    }

    pub fn list_sources(&self, status: Option<&str>) -> Result<Vec<SourceRecord>, AppError> {
        let sql = if status.is_some() {
            "SELECT id, source_type, uri, title, content_hash, imported_at, updated_at, status, metadata_json FROM sources WHERE status = ?1 ORDER BY updated_at DESC, imported_at DESC"
        } else {
            "SELECT id, source_type, uri, title, content_hash, imported_at, updated_at, status, metadata_json FROM sources ORDER BY updated_at DESC, imported_at DESC"
        };

        let mut statement = self.connection.prepare(sql).map_err(registry_error)?;
        let rows = if let Some(status) = status {
            statement
                .query_map([status], source_record_from_row)
                .map_err(registry_error)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(registry_error)?
        } else {
            statement
                .query_map([], source_record_from_row)
                .map_err(registry_error)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(registry_error)?
        };

        Ok(rows)
    }

    pub fn upsert_source(&self, input: SourceInput, now: &str) -> Result<SourceRecord, AppError> {
        if let Some(existing) = self.find_by_uri(&input.uri)? {
            let status = if existing.content_hash == input.content_hash {
                existing.status
            } else {
                SourceStatus::Changed
            };

            self.connection
                .execute(
                    "UPDATE sources SET source_type = ?1, title = ?2, content_hash = ?3, updated_at = ?4, status = ?5, metadata_json = ?6 WHERE id = ?7",
                    params![
                        source_type_to_db(&input.source_type),
                        input.title,
                        input.content_hash,
                        now,
                        source_status_to_db(&status),
                        input.metadata_json,
                        existing.id
                    ],
                )
                .map_err(registry_error)?;

            return self
                .find_by_id(&existing.id)?
                .ok_or_else(|| registry_error("updated source could not be loaded"));
        }

        let id = format!("src_{}", stable_hash_hex(&input.uri));
        self.connection
            .execute(
                "INSERT INTO sources (id, source_type, uri, title, content_hash, imported_at, updated_at, status, metadata_json) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    id,
                    source_type_to_db(&input.source_type),
                    input.uri,
                    input.title,
                    input.content_hash,
                    now,
                    now,
                    source_status_to_db(&SourceStatus::Registered),
                    input.metadata_json
                ],
            )
            .map_err(registry_error)?;

        self.find_by_id(&id)?
            .ok_or_else(|| registry_error("inserted source could not be loaded"))
    }

    pub fn mark_sources_permission_revoked(&self, scope_path: &Path) -> Result<(), AppError> {
        let scope_uri = file_uri(scope_path);
        let scope_prefix = format!("{scope_uri}/");

        self.connection
            .execute(
                "UPDATE sources SET status = ?1 WHERE uri = ?2 OR uri LIKE ?3",
                params![
                    source_status_to_db(&SourceStatus::PermissionRevoked),
                    scope_uri,
                    format!("{scope_prefix}%")
                ],
            )
            .map_err(registry_error)?;

        Ok(())
    }

    pub fn get_source(&self, id: &str) -> Result<SourceRecord, AppError> {
        self.find_by_id(id)?.ok_or_else(|| {
            AppError::new(AppErrorCode::SourcePathNotFound, "Source was not found.")
                .with_detail(id.to_string())
                .with_recovery_hint("Refresh the source list and choose an existing source.")
        })
    }

    fn find_by_uri(&self, uri: &str) -> Result<Option<SourceRecord>, AppError> {
        self.connection
            .query_row(
                "SELECT id, source_type, uri, title, content_hash, imported_at, updated_at, status, metadata_json FROM sources WHERE uri = ?1 LIMIT 1",
                [uri],
                source_record_from_row,
            )
            .optional()
            .map_err(registry_error)
    }

    fn find_by_id(&self, id: &str) -> Result<Option<SourceRecord>, AppError> {
        self.connection
            .query_row(
                "SELECT id, source_type, uri, title, content_hash, imported_at, updated_at, status, metadata_json FROM sources WHERE id = ?1 LIMIT 1",
                [id],
                source_record_from_row,
            )
            .optional()
            .map_err(registry_error)
    }
}

pub fn register_file_source(
    vault_path: &Path,
    source_path: &Path,
    now: &str,
) -> Result<SourceRecord, AppError> {
    let normalized_path = canonical_source_path(source_path)?;
    PermissionStore::new(vault_path).assert_path_allowed(&normalized_path)?;
    let input = file_source_input(&normalized_path)?;
    SourceRegistry::open(vault_path)?.upsert_source(input, now)
}

pub fn register_directory_sources(
    vault_path: &Path,
    source_dir: &Path,
    now: &str,
) -> Result<Vec<SourceRecord>, AppError> {
    let normalized_dir = canonical_source_path(source_dir)?;
    if !normalized_dir.is_dir() {
        return Err(AppError::new(
            AppErrorCode::SourceUnsupportedType,
            "Directory source must be a folder.",
        )
        .with_detail(normalized_dir.to_string_lossy().to_string())
        .with_recovery_hint("Choose a folder or add this path as a file source."));
    }

    let permission_store = PermissionStore::new(vault_path);
    permission_store.assert_path_allowed(&normalized_dir)?;
    let registry = SourceRegistry::open(vault_path)?;
    let mut records = Vec::new();

    for file_path in discover_supported_files(&normalized_dir, 0)? {
        permission_store.assert_path_allowed(&file_path)?;
        records.push(registry.upsert_source(file_source_input(&file_path)?, now)?);
    }

    Ok(records)
}

pub fn register_git_repo_source(
    vault_path: &Path,
    repo_path: &Path,
    now: &str,
) -> Result<SourceRecord, AppError> {
    let repo_root = canonical_source_path(repo_path)?;
    if !repo_root.join(".git").exists() {
        return Err(AppError::new(
            AppErrorCode::GitRepoInvalid,
            "Selected directory is not a local Git repository.",
        )
        .with_detail(repo_root.to_string_lossy().to_string())
        .with_recovery_hint("Choose a directory that contains a .git folder."));
    }

    PermissionStore::new(vault_path).assert_path_allowed(&repo_root)?;
    let readme_path = find_readme(&repo_root);
    let title = repo_root
        .file_name()
        .map(|name| name.to_string_lossy().to_string());
    let content_hash = match &readme_path {
        Some(path) => Some(file_content_hash(path)?),
        None => Some(stable_hash_hex(&repo_root.to_string_lossy())),
    };
    let metadata_json = json!({
        "repo_root": repo_root,
        "readme_path": readme_path,
    })
    .to_string();

    SourceRegistry::open(vault_path)?.upsert_source(
        SourceInput {
            source_type: SourceType::GitRepo,
            uri: file_uri(&repo_root),
            title,
            content_hash,
            metadata_json,
        },
        now,
    )
}

pub fn register_url_source(
    vault_path: &Path,
    url: &str,
    now: &str,
) -> Result<SourceRecord, AppError> {
    let normalized_url = normalize_url(url)?;
    let metadata_json = json!({
        "original_url": url.trim(),
        "normalized_url": normalized_url,
        "imported_kind": "url"
    })
    .to_string();

    SourceRegistry::open(vault_path)?.upsert_source(
        SourceInput {
            source_type: SourceType::Url,
            uri: normalized_url.clone(),
            title: Some(normalized_url.clone()),
            content_hash: Some(stable_hash_hex(&normalized_url)),
            metadata_json,
        },
        now,
    )
}

pub fn rescan_permission_scope(
    vault_path: &Path,
    permission_id: &str,
    now: &str,
) -> Result<Vec<SourceRecord>, AppError> {
    let permission_store = PermissionStore::new(vault_path);
    let grant = permission_store.active_grant(permission_id)?;

    match grant.scope_type {
        crate::permissions::PermissionScopeType::File => {
            Ok(vec![register_file_source(vault_path, &grant.path, now)?])
        }
        crate::permissions::PermissionScopeType::Directory => {
            register_directory_sources(vault_path, &grant.path, now)
        }
        crate::permissions::PermissionScopeType::GitRepo => Ok(vec![register_git_repo_source(
            vault_path,
            &grant.path,
            now,
        )?]),
    }
}

fn file_source_input(path: &Path) -> Result<SourceInput, AppError> {
    let source_type = source_type_for_file(path)?;
    let metadata_json = json!({
        "path": path,
        "extension": path.extension().map(|extension| extension.to_string_lossy().to_string()),
        "imported_kind": "local_file"
    })
    .to_string();

    Ok(SourceInput {
        source_type,
        uri: file_uri(path),
        title: path
            .file_name()
            .map(|name| name.to_string_lossy().to_string()),
        content_hash: Some(file_content_hash(path)?),
        metadata_json,
    })
}

fn source_type_for_file(path: &Path) -> Result<SourceType, AppError> {
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_ascii_lowercase());

    match extension.as_deref() {
        Some("md" | "markdown") => Ok(SourceType::Markdown),
        Some("pdf") => Ok(SourceType::Pdf),
        _ => Err(AppError::new(
            AppErrorCode::SourceUnsupportedType,
            "Source file type is not supported.",
        )
        .with_detail(path.to_string_lossy().to_string())
        .with_recovery_hint("Choose a Markdown or PDF file.")),
    }
}

fn discover_supported_files(dir: &Path, depth: usize) -> Result<Vec<PathBuf>, AppError> {
    if depth > MAX_SCAN_DEPTH {
        return Ok(Vec::new());
    }

    let mut files = Vec::new();
    let entries = fs::read_dir(dir).map_err(|error| {
        AppError::new(
            AppErrorCode::SourceRegistryFailed,
            "Source directory could not be scanned.",
        )
        .with_detail(error.to_string())
        .with_recovery_hint("Check that the directory is still readable.")
    })?;

    for entry in entries {
        let entry = entry.map_err(registry_error)?;
        let path = entry.path();
        let file_name = entry.file_name().to_string_lossy().to_string();

        if path.is_dir() {
            if file_name.starts_with('.') || IGNORED_DIRECTORIES.contains(&file_name.as_str()) {
                continue;
            }
            files.extend(discover_supported_files(&path, depth + 1)?);
            continue;
        }

        if source_type_for_file(&path).is_ok() {
            files.push(canonical_source_path(&path)?);
        }
    }

    files.sort();
    Ok(files)
}

fn find_readme(repo_root: &Path) -> Option<PathBuf> {
    README_CANDIDATES
        .iter()
        .map(|name| repo_root.join(name))
        .find(|path| path.exists())
}

fn canonical_source_path(path: &Path) -> Result<PathBuf, AppError> {
    fs::canonicalize(path).map_err(|error| {
        AppError::new(
            AppErrorCode::SourcePathNotFound,
            "Source path does not exist.",
        )
        .with_detail(error.to_string())
        .with_recovery_hint("Choose an existing source path.")
    })
}

fn file_content_hash(path: &Path) -> Result<String, AppError> {
    let bytes = fs::read(path).map_err(|error| {
        AppError::new(
            AppErrorCode::SourceRegistryFailed,
            "Source file could not be read for hashing.",
        )
        .with_detail(error.to_string())
        .with_recovery_hint("Check that the file is readable.")
    })?;

    let mut hash = 0xcbf29ce484222325u64;
    for byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    Ok(format!("{hash:016x}"))
}

fn file_uri(path: &Path) -> String {
    format!("file://{}", path.to_string_lossy())
}

fn normalize_url(url: &str) -> Result<String, AppError> {
    let trimmed = url.trim();
    let Some((scheme, rest)) = trimmed.split_once("://") else {
        return Err(invalid_url_error());
    };

    if scheme != "http" && scheme != "https" {
        return Err(invalid_url_error());
    }

    let host = rest.split('/').next().unwrap_or_default();
    if host.trim().is_empty() || host.contains(' ') {
        return Err(invalid_url_error());
    }

    Ok(trimmed.to_string())
}

fn invalid_url_error() -> AppError {
    AppError::new(AppErrorCode::SourceUrlInvalid, "URL source is invalid.")
        .with_recovery_hint("Use a full http:// or https:// URL.")
}

fn source_type_to_db(source_type: &SourceType) -> &'static str {
    match source_type {
        SourceType::Markdown => "markdown",
        SourceType::Pdf => "pdf",
        SourceType::Url => "url",
        SourceType::GitRepo => "git_repo",
    }
}

fn source_status_to_db(status: &SourceStatus) -> &'static str {
    match status {
        SourceStatus::Registered => "registered",
        SourceStatus::Changed => "changed",
        SourceStatus::PermissionRevoked => "permission_revoked",
        SourceStatus::Failed => "failed",
    }
}

fn source_type_from_db(value: String) -> Result<SourceType, rusqlite::Error> {
    match value.as_str() {
        "markdown" => Ok(SourceType::Markdown),
        "pdf" => Ok(SourceType::Pdf),
        "url" => Ok(SourceType::Url),
        "git_repo" => Ok(SourceType::GitRepo),
        _ => Err(rusqlite::Error::InvalidQuery),
    }
}

fn source_status_from_db(value: String) -> Result<SourceStatus, rusqlite::Error> {
    match value.as_str() {
        "registered" => Ok(SourceStatus::Registered),
        "changed" => Ok(SourceStatus::Changed),
        "permission_revoked" => Ok(SourceStatus::PermissionRevoked),
        "failed" => Ok(SourceStatus::Failed),
        _ => Err(rusqlite::Error::InvalidQuery),
    }
}

fn source_record_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SourceRecord> {
    Ok(SourceRecord {
        id: row.get(0)?,
        source_type: source_type_from_db(row.get(1)?)?,
        uri: row.get(2)?,
        title: row.get(3)?,
        content_hash: row.get(4)?,
        imported_at: row.get(5)?,
        updated_at: row.get(6)?,
        status: source_status_from_db(row.get(7)?)?,
        metadata_json: row.get(8)?,
    })
}

fn registry_error(error: impl ToString) -> AppError {
    AppError::new(
        AppErrorCode::SourceRegistryFailed,
        "Source registry operation failed.",
    )
    .with_detail(error.to_string())
    .with_recovery_hint("Retry the operation. If it repeats, reopen the vault.")
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    use crate::{
        db::initialize_vault_database,
        errors::AppErrorCode,
        permissions::{PermissionScopeType, PermissionStore},
        sources::registry::{
            register_directory_sources, register_file_source, register_git_repo_source,
            register_url_source, SourceRegistry, SourceStatus, SourceType,
        },
    };

    fn unique_temp_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time should be after UNIX_EPOCH")
            .as_nanos();
        std::env::temp_dir().join(format!("bowerbird-sources-{name}-{nanos}"))
    }

    fn prepare_vault(name: &str) -> PathBuf {
        let vault_path = unique_temp_path(name);
        fs::create_dir_all(&vault_path).expect("test should create vault dir");
        initialize_vault_database(&vault_path).expect("test should initialize database");
        vault_path
    }

    #[test]
    fn markdown_source_is_deduped_by_uri_and_updates_when_hash_changes() {
        let vault_path = prepare_vault("dedupe");
        let source_dir = unique_temp_path("dedupe-source");
        fs::create_dir_all(&source_dir).expect("test should create source dir");
        let note_path = source_dir.join("project.md");
        fs::write(&note_path, "# Project").expect("test should write markdown");
        PermissionStore::new(&vault_path)
            .grant(
                PermissionScopeType::File,
                &note_path,
                "2026-05-30T00:00:00Z".to_string(),
            )
            .expect("grant should be persisted");

        let first = register_file_source(&vault_path, &note_path, "2026-05-30T00:00:01Z")
            .expect("first registration should pass");
        let second = register_file_source(&vault_path, &note_path, "2026-05-30T00:00:02Z")
            .expect("same file should be deduped");

        assert_eq!(first.id, second.id);
        assert_eq!(
            SourceRegistry::open(&vault_path)
                .expect("registry should open")
                .list_sources(None)
                .expect("source list should load")
                .len(),
            1
        );

        fs::write(&note_path, "# Project\n\nChanged").expect("test should update markdown");
        let changed = register_file_source(&vault_path, &note_path, "2026-05-30T00:00:03Z")
            .expect("changed file should update existing source");

        assert_eq!(first.id, changed.id);
        assert_eq!(changed.status, SourceStatus::Changed);
        assert_ne!(first.content_hash, changed.content_hash);

        let _ = fs::remove_dir_all(vault_path);
        let _ = fs::remove_dir_all(source_dir);
    }

    #[test]
    fn directory_scan_imports_supported_files_only() {
        let vault_path = prepare_vault("directory");
        let source_dir = unique_temp_path("directory-source");
        fs::create_dir_all(source_dir.join("nested")).expect("test should create source dir");
        fs::write(source_dir.join("index.md"), "# Index").expect("test should write markdown");
        fs::write(source_dir.join("nested/spec.pdf"), "%PDF").expect("test should write pdf");
        fs::write(source_dir.join("nested/ignore.txt"), "ignore").expect("test should write txt");
        PermissionStore::new(&vault_path)
            .grant(
                PermissionScopeType::Directory,
                &source_dir,
                "2026-05-30T00:00:00Z".to_string(),
            )
            .expect("grant should be persisted");

        let records = register_directory_sources(&vault_path, &source_dir, "2026-05-30T00:00:01Z")
            .expect("directory scan should pass");

        assert_eq!(records.len(), 2);
        assert!(records
            .iter()
            .any(|record| record.source_type == SourceType::Markdown));
        assert!(records
            .iter()
            .any(|record| record.source_type == SourceType::Pdf));

        let _ = fs::remove_dir_all(vault_path);
        let _ = fs::remove_dir_all(source_dir);
    }

    #[test]
    fn revoked_permission_blocks_rescan() {
        let vault_path = prepare_vault("revoked");
        let source_dir = unique_temp_path("revoked-source");
        fs::create_dir_all(&source_dir).expect("test should create source dir");
        let note_path = source_dir.join("project.md");
        fs::write(&note_path, "# Project").expect("test should write markdown");
        let store = PermissionStore::new(&vault_path);
        let grant = store
            .grant(
                PermissionScopeType::File,
                &note_path,
                "2026-05-30T00:00:00Z".to_string(),
            )
            .expect("grant should be persisted");

        store
            .revoke(&grant.id, "2026-05-30T00:01:00Z".to_string())
            .expect("revoke should pass");
        let error = register_file_source(&vault_path, &note_path, "2026-05-30T00:02:00Z")
            .expect_err("revoked permission should block reads");

        assert_eq!(error.code, AppErrorCode::PermissionDenied);

        let _ = fs::remove_dir_all(vault_path);
        let _ = fs::remove_dir_all(source_dir);
    }

    #[test]
    fn url_source_requires_http_or_https() {
        let vault_path = prepare_vault("url");

        let error = register_url_source(&vault_path, "ftp://example.com/file", "2026-05-30")
            .expect_err("unsupported scheme should fail");
        assert_eq!(error.code, AppErrorCode::SourceUrlInvalid);

        let record = register_url_source(
            &vault_path,
            "https://example.com/projects/bowerbird",
            "2026-05-30",
        )
        .expect("https URL should register");

        assert_eq!(record.source_type, SourceType::Url);
        assert_eq!(record.uri, "https://example.com/projects/bowerbird");

        let _ = fs::remove_dir_all(vault_path);
    }

    #[test]
    fn git_repo_source_records_repo_root_and_readme() {
        let vault_path = prepare_vault("git");
        let repo_path = unique_temp_path("git-repo");
        fs::create_dir_all(repo_path.join(".git")).expect("test should create git marker");
        fs::write(repo_path.join("README.md"), "# Repo").expect("test should write readme");
        PermissionStore::new(&vault_path)
            .grant(
                PermissionScopeType::GitRepo,
                &repo_path,
                "2026-05-30T00:00:00Z".to_string(),
            )
            .expect("grant should be persisted");

        let record = register_git_repo_source(&vault_path, &repo_path, "2026-05-30T00:00:01Z")
            .expect("git repo should register");

        assert_eq!(record.source_type, SourceType::GitRepo);
        assert!(record.metadata_json.contains("README.md"));

        let _ = fs::remove_dir_all(vault_path);
        let _ = fs::remove_dir_all(repo_path);
    }
}

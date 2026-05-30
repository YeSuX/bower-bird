use std::{
    fs,
    path::{Path, PathBuf},
};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    db::{initialize_vault_database, open_vault_database},
    errors::{AppError, AppErrorCode},
    permissions::stable_hash_hex,
    security::{mcp_client_config_without_tokens, redact_json, McpClientStore},
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VaultExportManifest {
    pub schema_version: u32,
    pub generated_at: String,
    pub source_count: i64,
    pub chunk_count: i64,
    pub memory_count: i64,
    pub conflict_count: i64,
    pub job_count: i64,
    pub mcp_call_count: i64,
    pub mcp_clients: Value,
    pub provider_settings: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VaultExportResult {
    pub path: String,
    pub manifest: VaultExportManifest,
}

pub fn export_vault_manifest(vault_path: &Path, now: &str) -> Result<VaultExportResult, AppError> {
    initialize_vault_database(vault_path)?;
    let connection = open_vault_database(vault_path)?;
    let clients_config = McpClientStore::new(vault_path).load()?;
    let provider_settings = load_redacted_provider_settings(vault_path)?;
    let manifest = VaultExportManifest {
        schema_version: 1,
        generated_at: now.to_string(),
        source_count: count_table(&connection, "sources")?,
        chunk_count: count_table(&connection, "chunks")?,
        memory_count: count_table(&connection, "memories")?,
        conflict_count: count_table(&connection, "conflicts")?,
        job_count: count_table(&connection, "jobs")?,
        mcp_call_count: count_table(&connection, "mcp_call_logs")?,
        mcp_clients: mcp_client_config_without_tokens(&clients_config),
        provider_settings,
    };
    let export_path = export_file_path(vault_path, now);
    let parent = export_path.parent().ok_or_else(|| {
        AppError::new(
            AppErrorCode::ConfigWriteFailed,
            "Vault export path has no parent directory.",
        )
    })?;
    fs::create_dir_all(parent).map_err(export_error)?;
    let content = serde_json::to_string_pretty(&manifest).map_err(export_error)?;
    fs::write(&export_path, content).map_err(export_error)?;

    Ok(VaultExportResult {
        path: export_path.to_string_lossy().to_string(),
        manifest,
    })
}

fn count_table(connection: &Connection, table_name: &str) -> Result<i64, AppError> {
    let sql = format!("SELECT COUNT(*) FROM {table_name}");
    connection
        .query_row(&sql, [], |row| row.get(0))
        .map_err(export_error)
}

fn load_redacted_provider_settings(vault_path: &Path) -> Result<Value, AppError> {
    let path = vault_path.join("config/providers.json");
    if !path.exists() {
        return Ok(serde_json::json!({ "providers": [] }));
    }

    let raw = fs::read_to_string(path).map_err(export_error)?;
    if raw.trim().is_empty() {
        return Ok(serde_json::json!({ "providers": [] }));
    }

    let value = serde_json::from_str(&raw).map_err(export_error)?;
    Ok(redact_json(&value))
}

fn export_file_path(vault_path: &Path, now: &str) -> PathBuf {
    vault_path
        .join("exports")
        .join(format!("vault-export-{}.json", stable_hash_hex(now)))
}

fn export_error(error: impl ToString) -> AppError {
    AppError::new(AppErrorCode::ConfigWriteFailed, "Vault export failed.")
        .with_detail(error.to_string())
        .with_recovery_hint("Check that the vault exports folder is writable.")
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    use rusqlite::params;

    use super::export_vault_manifest;
    use crate::{
        db::{initialize_vault_database, open_vault_database},
        security::McpClientStore,
        vault::bootstrap::{bootstrap_vault, VaultBootstrapRequest},
    };

    fn unique_temp_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time should be after UNIX_EPOCH")
            .as_nanos();
        std::env::temp_dir().join(format!("bowerbird-export-{name}-{nanos}"))
    }

    #[test]
    fn vault_export_manifest_excludes_mcp_tokens_and_provider_keys() {
        let vault_path = unique_temp_path("manifest");
        let request = VaultBootstrapRequest::new(
            vault_path.clone(),
            "vault_export".to_string(),
            "2026-05-31T00:00:00Z".to_string(),
        );
        bootstrap_vault(&request).expect("vault should bootstrap");
        initialize_vault_database(&vault_path).expect("database should initialize");
        insert_source(&vault_path);
        fs::write(
            vault_path.join("config/providers.json"),
            r#"{"providers":[{"name":"openai","api_key":"sk-secret-1234567890"}]}"#,
        )
        .expect("provider config should write");
        let rotation = McpClientStore::new(&vault_path)
            .rotate_token("cursor", Some("Cursor"), "2026-05-31T00:01:00Z")
            .expect("token should rotate");

        let result = export_vault_manifest(&vault_path, "2026-05-31T00:02:00Z")
            .expect("export should succeed");
        let exported = fs::read_to_string(result.path).expect("export should be readable");

        assert_eq!(result.manifest.source_count, 1);
        assert!(!exported.contains(&rotation.token));
        assert!(!exported.contains("token_hash"));
        assert!(!exported.contains("sk-secret-1234567890"));
        assert!(exported.contains("[redacted]"));

        let _ = fs::remove_dir_all(vault_path);
    }

    fn insert_source(vault_path: &PathBuf) {
        let connection = open_vault_database(vault_path).expect("database should open");
        connection
            .execute(
                "INSERT INTO sources (id, source_type, uri, title, content_hash, imported_at, updated_at, status, metadata_json) VALUES ('src_export', 'markdown', 'file:///tmp/export.md', 'export', 'hash', 'now', 'now', 'registered', '{}')",
                params![],
            )
            .expect("source should insert");
    }
}

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{
    db::{initialize_vault_database, open_vault_database},
    errors::{AppError, AppErrorCode},
    memory::{search_memories, MemorySearchResult},
    permissions::stable_hash_hex,
};

pub const MCP_CLIENTS_SCHEMA_VERSION: u32 = 1;
const MCP_CLIENTS_FILE_PATH: &str = "config/mcp-clients.json";
const REDACTED: &str = "[redacted]";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum McpClientStatus {
    Active,
    Disabled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpClientConfig {
    pub id: String,
    pub display_name: String,
    pub status: McpClientStatus,
    pub token_hash: Option<String>,
    pub source_ids: Vec<String>,
    pub memory_types: Vec<String>,
    pub allow_stale: bool,
    pub allow_conflicts: bool,
    pub created_at: String,
    pub updated_at: String,
    pub last_rotated_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpClientsConfig {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub clients: Vec<McpClientConfig>,
}

impl Default for McpClientsConfig {
    fn default() -> Self {
        Self {
            schema_version: MCP_CLIENTS_SCHEMA_VERSION,
            clients: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenRotationResult {
    pub client: McpClientConfig,
    pub token: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpClientScopeUpdate {
    pub client_id: String,
    pub source_ids: Vec<String>,
    pub memory_types: Vec<String>,
    pub allow_stale: bool,
    pub allow_conflicts: bool,
}

pub struct McpClientStore {
    vault_path: PathBuf,
}

impl McpClientStore {
    pub fn new(vault_path: impl Into<PathBuf>) -> Self {
        Self {
            vault_path: vault_path.into(),
        }
    }

    pub fn file_path(&self) -> PathBuf {
        self.vault_path.join(MCP_CLIENTS_FILE_PATH)
    }

    pub fn load(&self) -> Result<McpClientsConfig, AppError> {
        let path = self.file_path();
        if !path.exists() {
            return Ok(McpClientsConfig::default());
        }

        let raw = fs::read_to_string(&path).map_err(|error| security_read_error(error))?;
        if raw.trim().is_empty() || raw.trim() == "{}" {
            return Ok(McpClientsConfig::default());
        }

        serde_json::from_str(&raw).map_err(security_read_error)
    }

    pub fn save(&self, config: &McpClientsConfig) -> Result<(), AppError> {
        let path = self.file_path();
        let parent = path.parent().ok_or_else(|| {
            AppError::new(
                AppErrorCode::ConfigWriteFailed,
                "MCP clients config path has no parent directory.",
            )
        })?;
        fs::create_dir_all(parent).map_err(security_write_error)?;
        let content = serde_json::to_string_pretty(config).map_err(security_write_error)?;
        fs::write(path, content).map_err(security_write_error)
    }

    pub fn rotate_token(
        &self,
        client_id: &str,
        display_name: Option<&str>,
        now: &str,
    ) -> Result<TokenRotationResult, AppError> {
        let mut config = self.load()?;
        let token = generate_mcp_token(client_id, now);
        let token_hash = hash_mcp_token(&token);

        let client = match config
            .clients
            .iter_mut()
            .find(|client| client.id == client_id)
        {
            Some(client) => {
                if let Some(display_name) = display_name {
                    client.display_name = display_name.to_string();
                }
                client.status = McpClientStatus::Active;
                client.token_hash = Some(token_hash);
                client.updated_at = now.to_string();
                client.last_rotated_at = Some(now.to_string());
                client.clone()
            }
            None => {
                let client = McpClientConfig {
                    id: client_id.to_string(),
                    display_name: display_name.unwrap_or(client_id).to_string(),
                    status: McpClientStatus::Active,
                    token_hash: Some(token_hash),
                    source_ids: Vec::new(),
                    memory_types: Vec::new(),
                    allow_stale: false,
                    allow_conflicts: false,
                    created_at: now.to_string(),
                    updated_at: now.to_string(),
                    last_rotated_at: Some(now.to_string()),
                };
                config.clients.push(client.clone());
                client
            }
        };

        self.save(&config)?;
        Ok(TokenRotationResult { client, token })
    }

    pub fn verify_token(&self, token: &str) -> Result<McpClientConfig, AppError> {
        let token_hash = hash_mcp_token(token);
        self.load()?
            .clients
            .into_iter()
            .find(|client| {
                client.status == McpClientStatus::Active
                    && client
                        .token_hash
                        .as_ref()
                        .is_some_and(|stored| stored == &token_hash)
            })
            .ok_or_else(|| {
                AppError::new(AppErrorCode::PermissionDenied, "MCP client token is invalid.")
                    .with_recovery_hint("Rotate the client token and update the MCP client config.")
            })
    }

    pub fn update_scope(
        &self,
        update: McpClientScopeUpdate,
        now: &str,
    ) -> Result<McpClientConfig, AppError> {
        let mut config = self.load()?;
        let Some(client) = config
            .clients
            .iter_mut()
            .find(|client| client.id == update.client_id)
        else {
            return Err(AppError::new(
                AppErrorCode::PermissionDenied,
                "MCP client was not found.",
            )
            .with_recovery_hint("Create or rotate a token for this client first."));
        };

        client.source_ids = dedupe(update.source_ids);
        client.memory_types = dedupe(update.memory_types);
        client.allow_stale = update.allow_stale;
        client.allow_conflicts = update.allow_conflicts;
        client.updated_at = now.to_string();
        let client = client.clone();
        self.save(&config)?;
        Ok(client)
    }

    pub fn revoke_source_scope(
        &self,
        client_id: &str,
        source_id: &str,
        now: &str,
    ) -> Result<McpClientConfig, AppError> {
        let mut config = self.load()?;
        let Some(client) = config
            .clients
            .iter_mut()
            .find(|client| client.id == client_id)
        else {
            return Err(AppError::new(
                AppErrorCode::PermissionDenied,
                "MCP client was not found.",
            ));
        };

        client.source_ids.retain(|id| id != source_id);
        client.updated_at = now.to_string();
        let client = client.clone();
        self.save(&config)?;
        Ok(client)
    }
}

pub fn search_authorized_memories(
    vault_path: &Path,
    token: &str,
    query: &str,
    limit: usize,
    memory_types: &[String],
    now: &str,
) -> Result<Vec<MemorySearchResult>, AppError> {
    search_authorized_memories_for_tool(
        vault_path,
        token,
        query,
        limit,
        memory_types,
        "search_context",
        now,
    )
}

pub fn search_authorized_memories_for_tool(
    vault_path: &Path,
    token: &str,
    query: &str,
    limit: usize,
    memory_types: &[String],
    tool_name: &str,
    now: &str,
) -> Result<Vec<MemorySearchResult>, AppError> {
    let request_json = json!({
        "query": query,
        "limit": limit,
        "memory_types": memory_types,
        "token": token,
    });
    let client = match McpClientStore::new(vault_path).verify_token(token) {
        Ok(client) => client,
        Err(error) => {
            let _ = log_mcp_call(
                vault_path,
                tool_name,
                &request_json,
                None,
                "failed",
                Some(&json!({ "code": format!("{:?}", error.code), "message": error.message })),
                now,
            );
            return Err(error);
        }
    };

    let effective_types = effective_memory_types(&client, memory_types);
    if client.source_ids.is_empty() || effective_types.is_empty() {
        let results = Vec::new();
        log_mcp_call(
            vault_path,
            tool_name,
            &request_json,
            Some(&json!({ "result_count": 0 })),
            "succeeded",
            None,
            now,
        )?;
        return Ok(results);
    }

    let source_scope = client.source_ids.iter().cloned().collect::<HashSet<_>>();
    let mut results = search_memories(vault_path, query, limit.max(1).min(50), true, &effective_types)?
        .into_iter()
        .filter(|result| {
            result
                .memory
                .source_refs
                .iter()
                .any(|source_ref| source_scope.contains(&source_ref.source_id))
        })
        .filter(|result| {
            result
                .memory
                .source_refs
                .iter()
                .any(|source_ref| source_is_readable_for_mcp(vault_path, &source_ref.source_id))
        })
        .filter(|result| client.allow_stale || result.memory.freshness_score >= 0.45)
        .filter(|result| client.allow_conflicts || result.memory.status == "canonical")
        .collect::<Vec<_>>();
    results.truncate(limit.max(1).min(50));

    log_mcp_call(
        vault_path,
        tool_name,
        &request_json,
        Some(&json!({ "result_count": results.len(), "client_id": client.id })),
        "succeeded",
        None,
        now,
    )?;
    Ok(results)
}

pub fn log_mcp_call(
    vault_path: &Path,
    tool_name: &str,
    request_json: &Value,
    response_json: Option<&Value>,
    status: &str,
    error_json: Option<&Value>,
    now: &str,
) -> Result<(), AppError> {
    initialize_vault_database(vault_path)?;
    let connection = open_vault_database(vault_path)?;
    connection
        .execute(
            "INSERT INTO mcp_call_logs (id, tool_name, request_json, response_json, status, error_json, called_at, duration_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL)",
            params![
                format!("mcp_log_{}", stable_hash_hex(&format!("{tool_name}:{now}:{}", request_json))),
                tool_name,
                redact_json(request_json).to_string(),
                response_json.map(|value| redact_json(value).to_string()),
                status,
                error_json.map(|value| redact_json(value).to_string()),
                now,
            ],
        )
        .map_err(security_db_error)?;
    Ok(())
}

pub fn redact_json(value: &Value) -> Value {
    match value {
        Value::Object(object) => Value::Object(
            object
                .iter()
                .map(|(key, value)| {
                    if is_sensitive_key(key) {
                        (key.clone(), Value::String(REDACTED.to_string()))
                    } else {
                        (key.clone(), redact_json(value))
                    }
                })
                .collect(),
        ),
        Value::Array(values) => Value::Array(values.iter().map(redact_json).collect()),
        Value::String(value) if looks_like_secret(value) => Value::String(REDACTED.to_string()),
        other => other.clone(),
    }
}

pub fn mcp_client_config_without_tokens(config: &McpClientsConfig) -> Value {
    json!({
        "schema_version": config.schema_version,
        "clients": config.clients.iter().map(|client| {
            json!({
                "id": client.id,
                "display_name": client.display_name,
                "status": client.status,
                "source_ids": client.source_ids,
                "memory_types": client.memory_types,
                "allow_stale": client.allow_stale,
                "allow_conflicts": client.allow_conflicts,
                "created_at": client.created_at,
                "updated_at": client.updated_at,
                "last_rotated_at": client.last_rotated_at,
            })
        }).collect::<Vec<_>>()
    })
}

fn default_schema_version() -> u32 {
    MCP_CLIENTS_SCHEMA_VERSION
}

fn generate_mcp_token(client_id: &str, now: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let seed = format!("{client_id}:{now}:{nanos}:{}", std::process::id());
    format!("bb_mcp_{}", stable_hash_hex(&seed))
}

fn hash_mcp_token(token: &str) -> String {
    stable_hash_hex(&format!("bowerbird-mcp-token:{token}"))
}

fn effective_memory_types(client: &McpClientConfig, requested: &[String]) -> Vec<String> {
    if client.memory_types.is_empty() {
        return Vec::new();
    }

    if requested.is_empty() {
        return client.memory_types.clone();
    }

    let allowed = client.memory_types.iter().collect::<HashSet<_>>();
    requested
        .iter()
        .filter(|memory_type| allowed.contains(memory_type))
        .cloned()
        .collect()
}

fn source_is_readable_for_mcp(vault_path: &Path, source_id: &str) -> bool {
    let Ok(connection) = open_vault_database(vault_path) else {
        return false;
    };
    let Ok(status) = connection
        .query_row(
            "SELECT status FROM sources WHERE id = ?1 LIMIT 1",
            [source_id],
            |row| row.get::<_, String>(0),
        )
        .optional()
    else {
        return false;
    };

    status.is_some_and(|status| status != "permission_revoked")
}

fn is_sensitive_key(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    key.contains("token")
        || key.contains("api_key")
        || key.contains("apikey")
        || key.contains("secret")
        || key.contains("password")
}

fn looks_like_secret(value: &str) -> bool {
    value.starts_with("bb_mcp_")
        || value.starts_with("sk-")
        || value.starts_with("OPENAI_API_KEY=")
        || value.len() > 24 && value.chars().any(|character| character.is_ascii_digit())
}

fn dedupe(values: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    values
        .into_iter()
        .filter(|value| seen.insert(value.clone()))
        .collect()
}

fn security_read_error(error: impl ToString) -> AppError {
    AppError::new(
        AppErrorCode::ConfigReadFailed,
        "MCP clients config could not be read.",
    )
    .with_detail(error.to_string())
    .with_recovery_hint("Fix or remove config/mcp-clients.json, then retry.")
}

fn security_write_error(error: impl ToString) -> AppError {
    AppError::new(
        AppErrorCode::ConfigWriteFailed,
        "MCP clients config could not be written.",
    )
    .with_detail(error.to_string())
    .with_recovery_hint("Check that the vault folder is writable.")
}

fn security_db_error(error: impl ToString) -> AppError {
    AppError::new(AppErrorCode::SourceRegistryFailed, "MCP security log failed.")
        .with_detail(error.to_string())
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::{Path, PathBuf},
        time::{SystemTime, UNIX_EPOCH},
    };

    use rusqlite::params;

    use super::{
        mcp_client_config_without_tokens, redact_json, search_authorized_memories,
        McpClientScopeUpdate, McpClientStore,
    };
    use crate::{
        db::{initialize_vault_database, open_vault_database},
        vault::{
            bootstrap::{bootstrap_vault, VaultBootstrapRequest},
            manifest::VaultManifest,
        },
    };

    fn unique_temp_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time should be after UNIX_EPOCH")
            .as_nanos();
        std::env::temp_dir().join(format!("bowerbird-security-{name}-{nanos}"))
    }

    fn bootstrap_test_vault(name: &str) -> PathBuf {
        let vault_path = unique_temp_path(name);
        let request = VaultBootstrapRequest::new(
            vault_path.clone(),
            format!("vault_{name}"),
            "2026-05-31T00:00:00Z".to_string(),
        );
        bootstrap_vault(&request).expect("test vault should bootstrap");
        initialize_vault_database(&vault_path).expect("database should initialize");
        vault_path
    }

    #[test]
    fn rotated_mcp_token_is_hashed_and_old_token_is_rejected() {
        let vault_path = bootstrap_test_vault("token-rotate");
        let store = McpClientStore::new(&vault_path);

        let first = store
            .rotate_token("claude_desktop", Some("Claude Desktop"), "2026-05-31T00:01:00Z")
            .expect("first token should rotate");
        let second = store
            .rotate_token("claude_desktop", None, "2026-05-31T00:02:00Z")
            .expect("second token should rotate");

        assert_ne!(first.token, second.token);
        assert!(store.verify_token(&first.token).is_err());
        assert_eq!(
            store
                .verify_token(&second.token)
                .expect("new token should verify")
                .id,
            "claude_desktop"
        );

        let raw_config = fs::read_to_string(store.file_path()).expect("config should be readable");
        assert!(!raw_config.contains(&first.token));
        assert!(!raw_config.contains(&second.token));
        assert!(raw_config.contains("token_hash"));

        let _ = fs::remove_dir_all(vault_path);
    }

    #[test]
    fn source_scope_revocation_filters_mcp_memory_search() {
        let vault_path = bootstrap_test_vault("scope-revoke");
        insert_searchable_memory(&vault_path, "src_allowed", "mem_allowed", "Bowerbird uses MCP for external AI context");
        insert_searchable_memory(&vault_path, "src_private", "mem_private", "Private resume contains MCP keynote notes");
        let store = McpClientStore::new(&vault_path);
        let rotation = store
            .rotate_token("cursor", Some("Cursor"), "2026-05-31T00:03:00Z")
            .expect("token should rotate");
        store
            .update_scope(
                McpClientScopeUpdate {
                    client_id: "cursor".to_string(),
                    source_ids: vec!["src_allowed".to_string(), "src_private".to_string()],
                    memory_types: vec!["decision".to_string()],
                    allow_stale: false,
                    allow_conflicts: false,
                },
                "2026-05-31T00:04:00Z",
            )
            .expect("scope should update");

        let results = search_authorized_memories(
            &vault_path,
            &rotation.token,
            "MCP",
            10,
            &["decision".to_string()],
            "2026-05-31T00:05:00Z",
        )
        .expect("authorized search should run");
        assert_eq!(results.len(), 2);

        store
            .revoke_source_scope("cursor", "src_private", "2026-05-31T00:06:00Z")
            .expect("source scope should revoke");
        let results = search_authorized_memories(
            &vault_path,
            &rotation.token,
            "MCP",
            10,
            &["decision".to_string()],
            "2026-05-31T00:07:00Z",
        )
        .expect("authorized search should run after revoke");

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].memory.id, "mem_allowed");

        let _ = fs::remove_dir_all(vault_path);
    }

    #[test]
    fn redaction_and_exportable_client_config_do_not_expose_secrets() {
        let vault_path = bootstrap_test_vault("redaction");
        let store = McpClientStore::new(&vault_path);
        let rotation = store
            .rotate_token("cursor", Some("Cursor"), "2026-05-31T00:08:00Z")
            .expect("token should rotate");
        let config = store.load().expect("config should load");

        let exportable = mcp_client_config_without_tokens(&config).to_string();
        assert!(!exportable.contains(&rotation.token));
        assert!(!exportable.contains("token_hash"));

        let redacted = redact_json(&serde_json::json!({
            "provider": "openai",
            "api_key": "sk-secret-1234567890",
            "nested": { "client_token": rotation.token }
        }));
        assert_eq!(redacted["api_key"], "[redacted]");
        assert_eq!(redacted["nested"]["client_token"], "[redacted]");

        let _ = fs::remove_dir_all(vault_path);
    }

    fn insert_searchable_memory(vault_path: &Path, source_id: &str, memory_id: &str, text: &str) {
        let connection = open_vault_database(vault_path).expect("database should open");
        connection
            .execute(
                "INSERT INTO sources (id, source_type, uri, title, content_hash, imported_at, updated_at, status, metadata_json) VALUES (?1, 'markdown', ?2, ?3, 'hash', 'now', 'now', 'registered', '{}')",
                params![source_id, format!("file:///tmp/{source_id}.md"), source_id],
            )
            .expect("source should insert");
        connection
            .execute(
                "INSERT INTO memories (id, memory_type, canonical_text, confidence, freshness_score, status, created_at, updated_at, metadata_json) VALUES (?1, 'decision', ?2, 0.9, 0.9, 'canonical', 'now', 'now', '{}')",
                params![memory_id, text],
            )
            .expect("memory should insert");
        connection
            .execute(
                "INSERT INTO memory_sources (memory_id, source_id, chunk_id, quote, created_at) VALUES (?1, ?2, NULL, ?3, 'now')",
                params![memory_id, source_id, text],
            )
            .expect("memory source should insert");
    }

    #[allow(dead_code)]
    fn _manifest_for_docs() -> VaultManifest {
        VaultManifest::new(
            "vault".to_string(),
            "Vault".to_string(),
            "2026-05-31T00:00:00Z".to_string(),
        )
    }
}

use std::path::Path;

use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};

use crate::{
    db::{initialize_vault_database, open_vault_database},
    errors::{AppError, AppErrorCode},
    memory::MemorySearchResult,
    security::search_authorized_memories_for_tool,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpCitation {
    pub source_id: String,
    pub chunk_id: Option<String>,
    pub quote: String,
    pub locator_json: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct McpMemoryResult {
    pub memory_id: String,
    pub memory_type: String,
    pub statement: String,
    pub freshness_score: f64,
    pub confidence: f64,
    pub score: f64,
    pub citations: Vec<McpCitation>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchContextToolRequest {
    pub token: String,
    pub query: String,
    pub project: Option<String>,
    pub types: Vec<String>,
    pub limit: usize,
    pub canonical_only: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchContextToolResponse {
    pub results: Vec<McpMemoryResult>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectSummaryToolRequest {
    pub token: String,
    pub project: String,
    pub include: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectSummaryToolResponse {
    pub overview: Option<String>,
    pub current_status: Option<String>,
    pub key_decisions: Vec<McpMemoryResult>,
    pub open_todos: Vec<McpMemoryResult>,
    pub citations: Vec<McpCitation>,
    pub freshness_warnings: Vec<String>,
    pub unresolved_conflicts: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentDecisionsToolRequest {
    pub token: String,
    pub project: String,
    pub since: Option<String>,
    pub limit: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecentDecision {
    pub decision: String,
    pub date: String,
    pub project: String,
    pub rationale: Option<String>,
    pub impact: Option<String>,
    pub citations: Vec<McpCitation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecentDecisionsToolResponse {
    pub decisions: Vec<RecentDecision>,
}

pub fn search_context(
    vault_path: &Path,
    request: SearchContextToolRequest,
    now: &str,
) -> Result<SearchContextToolResponse, AppError> {
    let types = if request.types.is_empty() {
        vec![
            "project".to_string(),
            "decision".to_string(),
            "claim".to_string(),
            "todo".to_string(),
        ]
    } else {
        request.types
    };
    let results = search_authorized_memories_for_tool(
        vault_path,
        &request.token,
        &request.query,
        request.limit,
        &types,
        "search_context",
        now,
    )?;
    let warnings = if request.canonical_only {
        Vec::new()
    } else {
        vec!["MCP defaults to canonical memories; non-canonical facts require explicit client policy.".to_string()]
    };

    Ok(SearchContextToolResponse {
        results: results.into_iter().map(to_mcp_result).collect(),
        warnings,
    })
}

pub fn get_project_summary(
    vault_path: &Path,
    request: ProjectSummaryToolRequest,
    now: &str,
) -> Result<ProjectSummaryToolResponse, AppError> {
    let query = format!("{} project overview decision todo status", request.project);
    let results = search_authorized_memories_for_tool(
        vault_path,
        &request.token,
        &query,
        20,
        &[
            "project".to_string(),
            "claim".to_string(),
            "decision".to_string(),
            "todo".to_string(),
        ],
        "get_project_summary",
        now,
    )?;
    let mapped = results.into_iter().map(to_mcp_result).collect::<Vec<_>>();
    let overview = mapped
        .iter()
        .find(|result| result.memory_type == "project" || result.memory_type == "claim")
        .map(|result| result.statement.clone());
    let current_status = mapped
        .iter()
        .find(|result| result.statement.to_ascii_lowercase().contains("status"))
        .map(|result| result.statement.clone());
    let key_decisions = mapped
        .iter()
        .filter(|result| result.memory_type == "decision")
        .take(5)
        .cloned()
        .collect::<Vec<_>>();
    let open_todos = mapped
        .iter()
        .filter(|result| result.memory_type == "todo")
        .take(5)
        .cloned()
        .collect::<Vec<_>>();
    let citations = mapped
        .iter()
        .flat_map(|result| result.citations.clone())
        .take(12)
        .collect::<Vec<_>>();
    let freshness_warnings = mapped
        .iter()
        .filter(|result| result.freshness_score < 0.6)
        .map(|result| format!("{} has low freshness", result.memory_id))
        .collect::<Vec<_>>();

    Ok(ProjectSummaryToolResponse {
        overview,
        current_status,
        key_decisions,
        open_todos,
        citations,
        freshness_warnings,
        unresolved_conflicts: open_conflict_count(vault_path)?,
    })
}

pub fn list_recent_decisions(
    vault_path: &Path,
    request: RecentDecisionsToolRequest,
    now: &str,
) -> Result<RecentDecisionsToolResponse, AppError> {
    let limit = if request.limit == 0 { 10 } else { request.limit };
    let results = search_authorized_memories_for_tool(
        vault_path,
        &request.token,
        "decision",
        limit,
        &["decision".to_string()],
        "list_recent_decisions",
        now,
    )?;
    let since = request.since.unwrap_or_default();
    let decisions = results
        .into_iter()
        .filter(|result| since.is_empty() || result.memory.updated_at >= since)
        .map(|result| RecentDecision {
            decision: result.memory.canonical_text,
            date: result.memory.updated_at,
            project: request.project.clone(),
            rationale: metadata_field(&result.memory.metadata_json, "rationale"),
            impact: metadata_field(&result.memory.metadata_json, "impact"),
            citations: result
                .memory
                .source_refs
                .into_iter()
                .map(|source_ref| McpCitation {
                    source_id: source_ref.source_id,
                    chunk_id: source_ref.chunk_id,
                    quote: source_ref.quote,
                    locator_json: source_ref.locator_json,
                })
                .collect(),
        })
        .collect();

    Ok(RecentDecisionsToolResponse { decisions })
}

fn to_mcp_result(result: MemorySearchResult) -> McpMemoryResult {
    let warnings = if result.memory.freshness_score < 0.6 {
        vec!["freshness_below_threshold".to_string()]
    } else {
        Vec::new()
    };

    McpMemoryResult {
        memory_id: result.memory.id,
        memory_type: result.memory.memory_type,
        statement: result.memory.canonical_text,
        freshness_score: result.memory.freshness_score,
        confidence: result.memory.confidence,
        score: result.score,
        citations: result
            .memory
            .source_refs
            .into_iter()
            .map(|source_ref| McpCitation {
                source_id: source_ref.source_id,
                chunk_id: source_ref.chunk_id,
                quote: source_ref.quote,
                locator_json: source_ref.locator_json,
            })
            .collect(),
        warnings,
    }
}

fn open_conflict_count(vault_path: &Path) -> Result<usize, AppError> {
    initialize_vault_database(vault_path)?;
    let connection = open_vault_database(vault_path)?;
    let count = connection
        .query_row(
            "SELECT COUNT(*) FROM conflicts WHERE status = 'open'",
            [],
            |row| row.get::<_, i64>(0),
        )
        .optional()
        .map_err(mcp_error)?
        .unwrap_or(0);

    Ok(count as usize)
}

fn metadata_field(metadata_json: &str, field: &str) -> Option<String> {
    serde_json::from_str::<serde_json::Value>(metadata_json)
        .ok()
        .and_then(|value| value.get(field).cloned())
        .and_then(|value| value.as_str().map(str::to_string))
}

fn mcp_error(error: impl ToString) -> AppError {
    AppError::new(AppErrorCode::SourceRegistryFailed, "MCP tool operation failed.")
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
        get_project_summary, list_recent_decisions, search_context, ProjectSummaryToolRequest,
        RecentDecisionsToolRequest, SearchContextToolRequest,
    };
    use crate::{
        db::{initialize_vault_database, open_vault_database},
        security::{McpClientScopeUpdate, McpClientStore},
        vault::bootstrap::{bootstrap_vault, VaultBootstrapRequest},
    };

    fn unique_temp_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time should be after UNIX_EPOCH")
            .as_nanos();
        std::env::temp_dir().join(format!("bowerbird-mcp-{name}-{nanos}"))
    }

    fn setup_vault(name: &str) -> (PathBuf, String) {
        let vault_path = unique_temp_path(name);
        let request = VaultBootstrapRequest::new(
            vault_path.clone(),
            format!("vault_{name}"),
            "2026-05-31T00:00:00Z".to_string(),
        );
        bootstrap_vault(&request).expect("vault should bootstrap");
        initialize_vault_database(&vault_path).expect("database should initialize");
        insert_memory(
            &vault_path,
            "src_docs",
            "mem_project",
            "project",
            "Bowerbird is a local-first desktop context vault",
            "2026-05-31T00:01:00Z",
        );
        insert_memory(
            &vault_path,
            "src_docs",
            "mem_decision",
            "decision",
            "Decision: Bowerbird exposes search_context through MCP",
            "2026-05-31T00:02:00Z",
        );
        insert_memory(
            &vault_path,
            "src_docs",
            "mem_todo",
            "todo",
            "Todo: add external MCP client smoke test",
            "2026-05-31T00:03:00Z",
        );
        let store = McpClientStore::new(&vault_path);
        let rotation = store
            .rotate_token("cursor", Some("Cursor"), "2026-05-31T00:04:00Z")
            .expect("token should rotate");
        store
            .update_scope(
                McpClientScopeUpdate {
                    client_id: "cursor".to_string(),
                    source_ids: vec!["src_docs".to_string()],
                    memory_types: vec![
                        "project".to_string(),
                        "decision".to_string(),
                        "todo".to_string(),
                    ],
                    allow_stale: false,
                    allow_conflicts: false,
                },
                "2026-05-31T00:05:00Z",
            )
            .expect("scope should update");
        (vault_path, rotation.token)
    }

    #[test]
    fn search_context_rejects_unauthorized_client_and_logs_failure() {
        let (vault_path, _token) = setup_vault("unauthorized");

        let error = search_context(
            &vault_path,
            SearchContextToolRequest {
                token: "bad-token".to_string(),
                query: "MCP".to_string(),
                project: Some("Bowerbird".to_string()),
                types: vec!["decision".to_string()],
                limit: 5,
                canonical_only: true,
            },
            "2026-05-31T00:06:00Z",
        )
        .expect_err("bad token should be rejected");

        assert_eq!(format!("{:?}", error.code), "PermissionDenied");
        assert_eq!(call_log_count(&vault_path, "search_context", "failed"), 1);
        let _ = fs::remove_dir_all(vault_path);
    }

    #[test]
    fn search_context_returns_ranked_memories_with_citations() {
        let (vault_path, token) = setup_vault("search");

        let response = search_context(
            &vault_path,
            SearchContextToolRequest {
                token,
                query: "MCP".to_string(),
                project: Some("Bowerbird".to_string()),
                types: vec!["decision".to_string()],
                limit: 5,
                canonical_only: true,
            },
            "2026-05-31T00:06:00Z",
        )
        .expect("search_context should run");

        assert_eq!(response.results.len(), 1);
        assert_eq!(response.results[0].memory_id, "mem_decision");
        assert_eq!(response.results[0].citations[0].source_id, "src_docs");
        assert_eq!(call_log_count(&vault_path, "search_context", "succeeded"), 1);
        let _ = fs::remove_dir_all(vault_path);
    }

    #[test]
    fn project_summary_reports_open_conflicts_without_using_them_as_facts() {
        let (vault_path, token) = setup_vault("summary");
        insert_open_conflict(&vault_path);

        let response = get_project_summary(
            &vault_path,
            ProjectSummaryToolRequest {
                token,
                project: "Bowerbird".to_string(),
                include: vec!["overview".to_string(), "decisions".to_string()],
            },
            "2026-05-31T00:06:00Z",
        )
        .expect("project summary should run");

        assert_eq!(
            response.overview.as_deref(),
            Some("Bowerbird is a local-first desktop context vault")
        );
        assert_eq!(response.unresolved_conflicts, 1);
        assert!(!response
            .key_decisions
            .iter()
            .any(|result| result.statement.contains("candidate conflict")));
        assert_eq!(call_log_count(&vault_path, "get_project_summary", "succeeded"), 1);
        let _ = fs::remove_dir_all(vault_path);
    }

    #[test]
    fn list_recent_decisions_returns_canonical_decisions() {
        let (vault_path, token) = setup_vault("decisions");

        let response = list_recent_decisions(
            &vault_path,
            RecentDecisionsToolRequest {
                token,
                project: "Bowerbird".to_string(),
                since: Some("2026-05-31T00:00:00Z".to_string()),
                limit: 10,
            },
            "2026-05-31T00:06:00Z",
        )
        .expect("recent decisions should run");

        assert_eq!(response.decisions.len(), 1);
        assert!(response.decisions[0].decision.contains("search_context"));
        assert_eq!(response.decisions[0].citations[0].source_id, "src_docs");
        assert_eq!(call_log_count(&vault_path, "list_recent_decisions", "succeeded"), 1);
        let _ = fs::remove_dir_all(vault_path);
    }

    fn insert_memory(
        vault_path: &Path,
        source_id: &str,
        memory_id: &str,
        memory_type: &str,
        text: &str,
        updated_at: &str,
    ) {
        let connection = open_vault_database(vault_path).expect("database should open");
        connection
            .execute(
                "INSERT OR IGNORE INTO sources (id, source_type, uri, title, content_hash, imported_at, updated_at, status, metadata_json) VALUES (?1, 'markdown', ?2, ?3, 'hash', ?4, ?4, 'registered', '{}')",
                params![source_id, format!("file:///tmp/{source_id}.md"), source_id, updated_at],
            )
            .expect("source should insert");
        connection
            .execute(
                "INSERT INTO memories (id, memory_type, canonical_text, confidence, freshness_score, status, created_at, updated_at, metadata_json) VALUES (?1, ?2, ?3, 0.9, 0.9, 'canonical', ?4, ?4, '{}')",
                params![memory_id, memory_type, text, updated_at],
            )
            .expect("memory should insert");
        connection
            .execute(
                "INSERT INTO memory_sources (memory_id, source_id, chunk_id, quote, created_at) VALUES (?1, ?2, NULL, ?3, ?4)",
                params![memory_id, source_id, text, updated_at],
            )
            .expect("memory source should insert");
    }

    fn insert_open_conflict(vault_path: &Path) {
        let connection = open_vault_database(vault_path).expect("database should open");
        connection
            .execute(
                "INSERT INTO conflicts (id, conflict_type, status, canonical_memory_id, candidate_memory_ids_json, resolution_note, created_at, resolved_at) VALUES ('conflict_open', 'claim_status', 'open', NULL, '[]', NULL, 'now', NULL)",
                [],
            )
            .expect("conflict should insert");
    }

    fn call_log_count(vault_path: &Path, tool_name: &str, status: &str) -> i64 {
        open_vault_database(vault_path)
            .expect("database should open")
            .query_row(
                "SELECT COUNT(*) FROM mcp_call_logs WHERE tool_name = ?1 AND status = ?2",
                params![tool_name, status],
                |row| row.get(0),
            )
            .expect("call log count should read")
    }
}

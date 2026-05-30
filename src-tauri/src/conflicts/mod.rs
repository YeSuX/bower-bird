use std::path::Path;

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::{
    db::{initialize_vault_database, open_vault_database},
    errors::{AppError, AppErrorCode},
    memory::{MemoryRecord, MemoryStore},
    permissions::stable_hash_hex,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConflictRecord {
    pub id: String,
    pub conflict_type: String,
    pub status: String,
    pub canonical_memory_id: Option<String>,
    pub candidate_memory_ids: Vec<String>,
    pub candidate_memories: Vec<MemoryRecord>,
    pub resolution_note: Option<String>,
    pub created_at: String,
    pub resolved_at: Option<String>,
}

pub struct ResolveConflictOutcome {
    pub conflict: ConflictRecord,
    pub superseded_memory_ids: Vec<String>,
}

pub struct ConflictStore {
    connection: rusqlite::Connection,
}

impl ConflictStore {
    pub fn open(vault_path: &Path) -> Result<Self, AppError> {
        initialize_vault_database(vault_path)?;
        let connection = open_vault_database(vault_path)?;
        Ok(Self { connection })
    }

    pub fn detect_status_conflicts(
        &mut self,
        vault_path: &Path,
        memory_type: &str,
        now: &str,
    ) -> Result<Vec<ConflictRecord>, AppError> {
        let memories = MemoryStore::open(vault_path)?.list_by_type(memory_type, false)?;
        let status_memories = memories
            .into_iter()
            .filter(|memory| looks_like_status_memory(memory))
            .collect::<Vec<_>>();

        if status_memories.len() < 2 {
            return Ok(Vec::new());
        }

        let unique_statements = status_memories
            .iter()
            .map(|memory| normalize_statement(&memory.canonical_text))
            .collect::<std::collections::HashSet<_>>();

        if unique_statements.len() < 2 {
            return Ok(Vec::new());
        }

        let candidate_ids = status_memories
            .iter()
            .map(|memory| memory.id.clone())
            .collect::<Vec<_>>();
        let conflict_type = format!("{memory_type}_status");
        let id = format!(
            "conflict_{}",
            stable_hash_hex(&format!("{}:{}", conflict_type, candidate_ids.join(",")))
        );
        let candidate_memory_ids_json =
            serde_json::to_string(&candidate_ids).map_err(conflict_error)?;

        self.connection
            .execute(
                "INSERT INTO conflicts (id, conflict_type, status, canonical_memory_id, candidate_memory_ids_json, resolution_note, created_at, resolved_at) VALUES (?1, ?2, 'open', NULL, ?3, NULL, ?4, NULL) ON CONFLICT(id) DO UPDATE SET status = CASE WHEN conflicts.status = 'resolved' THEN conflicts.status ELSE 'open' END, candidate_memory_ids_json = excluded.candidate_memory_ids_json",
                params![id, conflict_type, candidate_memory_ids_json, now],
            )
            .map_err(conflict_error)?;

        self.list_open_by_type(vault_path, &conflict_type)
    }

    pub fn resolve(
        &mut self,
        vault_path: &Path,
        conflict_id: &str,
        canonical_memory_id: &str,
        resolution_note: Option<String>,
        now: &str,
    ) -> Result<ResolveConflictOutcome, AppError> {
        let conflict = self.get_conflict(vault_path, conflict_id)?;

        if !conflict
            .candidate_memory_ids
            .iter()
            .any(|memory_id| memory_id == canonical_memory_id)
        {
            return Err(AppError::new(
                AppErrorCode::SourceRegistryFailed,
                "Canonical memory is not part of this conflict.",
            )
            .with_recovery_hint("Refresh the conflict and choose one of its candidate memories."));
        }

        let superseded_memory_ids = conflict
            .candidate_memory_ids
            .iter()
            .filter(|memory_id| memory_id.as_str() != canonical_memory_id)
            .cloned()
            .collect::<Vec<_>>();
        let transaction = self.connection.transaction().map_err(conflict_error)?;

        transaction
            .execute(
                "UPDATE memories SET status = 'canonical', updated_at = ?1 WHERE id = ?2",
                params![now, canonical_memory_id],
            )
            .map_err(conflict_error)?;

        for memory_id in &superseded_memory_ids {
            transaction
                .execute(
                    "UPDATE memories SET status = 'superseded', updated_at = ?1 WHERE id = ?2",
                    params![now, memory_id],
                )
                .map_err(conflict_error)?;
        }

        transaction
            .execute(
                "UPDATE conflicts SET status = 'resolved', canonical_memory_id = ?1, resolution_note = ?2, resolved_at = ?3 WHERE id = ?4",
                params![canonical_memory_id, resolution_note, now, conflict_id],
            )
            .map_err(conflict_error)?;
        transaction.commit().map_err(conflict_error)?;

        Ok(ResolveConflictOutcome {
            conflict: self.get_conflict(vault_path, conflict_id)?,
            superseded_memory_ids,
        })
    }

    fn list_open_by_type(
        &self,
        vault_path: &Path,
        conflict_type: &str,
    ) -> Result<Vec<ConflictRecord>, AppError> {
        let mut statement = self
            .connection
            .prepare(
                "SELECT id FROM conflicts WHERE conflict_type = ?1 AND status = 'open' ORDER BY created_at DESC",
            )
            .map_err(conflict_error)?;
        let ids = statement
            .query_map([conflict_type], |row| row.get::<_, String>(0))
            .map_err(conflict_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(conflict_error)?;
        let mut conflicts = Vec::new();

        for id in ids {
            conflicts.push(self.get_conflict(vault_path, &id)?);
        }

        Ok(conflicts)
    }

    fn get_conflict(&self, vault_path: &Path, conflict_id: &str) -> Result<ConflictRecord, AppError> {
        let row = self
            .connection
            .query_row(
                "SELECT id, conflict_type, status, canonical_memory_id, candidate_memory_ids_json, resolution_note, created_at, resolved_at FROM conflicts WHERE id = ?1 LIMIT 1",
                [conflict_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, Option<String>>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, Option<String>>(5)?,
                        row.get::<_, String>(6)?,
                        row.get::<_, Option<String>>(7)?,
                    ))
                },
            )
            .optional()
            .map_err(conflict_error)?
            .ok_or_else(|| {
                AppError::new(AppErrorCode::SourceRegistryFailed, "Conflict was not found.")
                    .with_detail(conflict_id.to_string())
                    .with_recovery_hint("Refresh the conflict list.")
            })?;
        let candidate_memory_ids = serde_json::from_str::<Vec<String>>(&row.4)
            .map_err(conflict_error)?;
        let memory_store = MemoryStore::open(vault_path)?;
        let candidate_memories = candidate_memory_ids
            .iter()
            .filter_map(|memory_id| memory_store.get_by_id(memory_id).ok())
            .collect::<Vec<_>>();

        Ok(ConflictRecord {
            id: row.0,
            conflict_type: row.1,
            status: row.2,
            canonical_memory_id: row.3,
            candidate_memory_ids,
            candidate_memories,
            resolution_note: row.5,
            created_at: row.6,
            resolved_at: row.7,
        })
    }
}

pub fn detect_conflicts(
    vault_path: &Path,
    memory_type: &str,
    now: &str,
) -> Result<Vec<ConflictRecord>, AppError> {
    ConflictStore::open(vault_path)?.detect_status_conflicts(vault_path, memory_type, now)
}

pub fn resolve_conflict(
    vault_path: &Path,
    conflict_id: &str,
    canonical_memory_id: &str,
    resolution_note: Option<String>,
    now: &str,
) -> Result<ResolveConflictOutcome, AppError> {
    ConflictStore::open(vault_path)?.resolve(
        vault_path,
        conflict_id,
        canonical_memory_id,
        resolution_note,
        now,
    )
}

fn looks_like_status_memory(memory: &MemoryRecord) -> bool {
    let text = memory.canonical_text.to_ascii_lowercase();
    text.contains("status") || text.contains("当前") || text.contains("状态")
}

fn normalize_statement(value: &str) -> String {
    value
        .to_ascii_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn conflict_error(error: impl ToString) -> AppError {
    AppError::new(AppErrorCode::SourceRegistryFailed, "Conflict operation failed.")
        .with_detail(error.to_string())
        .with_recovery_hint("Refresh conflicts and retry the operation.")
}

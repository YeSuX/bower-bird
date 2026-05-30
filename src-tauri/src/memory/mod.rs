use std::path::Path;

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    chunking::{ChunkRecord, ChunkStore},
    db::{initialize_vault_database, open_vault_database},
    errors::{AppError, AppErrorCode},
    permissions::stable_hash_hex,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemorySourceRef {
    pub source_id: String,
    pub chunk_id: Option<String>,
    pub quote: String,
    pub locator_json: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryRecord {
    pub id: String,
    pub memory_type: String,
    pub canonical_text: String,
    pub confidence: f64,
    pub freshness_score: f64,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
    pub metadata_json: String,
    pub source_refs: Vec<MemorySourceRef>,
    pub version_count: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemorySearchResult {
    pub memory: MemoryRecord,
    pub score: f64,
    pub reason: String,
}

pub struct MemoryStore {
    connection: rusqlite::Connection,
}

impl MemoryStore {
    pub fn open(vault_path: &Path) -> Result<Self, AppError> {
        initialize_vault_database(vault_path)?;
        let connection = open_vault_database(vault_path)?;
        Ok(Self { connection })
    }

    pub fn extract_from_source_chunks(
        &mut self,
        source_id: &str,
        chunks: &[ChunkRecord],
        now: &str,
    ) -> Result<Vec<MemoryRecord>, AppError> {
        let mut memories = Vec::new();

        for chunk in chunks {
            for candidate in extract_candidates(chunk) {
                let memory = self.upsert_memory_from_chunk(source_id, chunk, candidate, now)?;
                memories.push(memory);
            }
        }

        Ok(memories)
    }

    pub fn search(
        &self,
        query: &str,
        limit: usize,
        canonical_only: bool,
        memory_types: &[String],
    ) -> Result<Vec<MemorySearchResult>, AppError> {
        let query_tokens = tokenize(query);
        let mut memories = self.list_memories(canonical_only, memory_types)?;
        let mut results = Vec::new();

        for memory in memories.drain(..) {
            let haystack = tokenize(&format!(
                "{} {} {}",
                memory.memory_type,
                memory.canonical_text,
                memory
                    .source_refs
                    .iter()
                    .map(|source_ref| source_ref.quote.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            ));
            let keyword_hits = query_tokens
                .iter()
                .filter(|token| haystack.iter().any(|word| word.contains(token.as_str())))
                .count();

            if keyword_hits == 0 && !query_tokens.is_empty() {
                continue;
            }

            let score = keyword_hits as f64 * 0.4
                + memory.confidence * 0.25
                + memory.freshness_score * 0.25
                + if memory.status == "canonical" { 0.1 } else { 0.0 };

            results.push(MemorySearchResult {
                memory,
                score: round_score(score),
                reason: format!("{keyword_hits} keyword hits with freshness/confidence boost"),
            });
        }

        results.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        results.truncate(limit);

        Ok(results)
    }

    pub fn list_by_type(
        &self,
        memory_type: &str,
        canonical_only: bool,
    ) -> Result<Vec<MemoryRecord>, AppError> {
        self.list_memories(canonical_only, &[memory_type.to_string()])
    }

    pub fn get_by_id(&self, memory_id: &str) -> Result<MemoryRecord, AppError> {
        self.get_memory(memory_id)
    }

    fn list_memories(
        &self,
        canonical_only: bool,
        memory_types: &[String],
    ) -> Result<Vec<MemoryRecord>, AppError> {
        let mut statement = self
            .connection
            .prepare(
                "SELECT id, memory_type, canonical_text, confidence, freshness_score, status, created_at, updated_at, metadata_json FROM memories ORDER BY updated_at DESC",
            )
            .map_err(memory_error)?;
        let rows = statement
            .query_map([], memory_row_without_refs)
            .map_err(memory_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(memory_error)?;
        let type_filter = memory_types
            .iter()
            .map(|value| value.as_str())
            .collect::<std::collections::HashSet<_>>();
        let mut memories = Vec::new();

        for mut memory in rows {
            if canonical_only && memory.status != "canonical" {
                continue;
            }

            if !type_filter.is_empty() && !type_filter.contains(memory.memory_type.as_str()) {
                continue;
            }

            memory.source_refs = self.source_refs_for_memory(&memory.id)?;
            memory.version_count = self.version_count_for_memory(&memory.id)?;
            memories.push(memory);
        }

        Ok(memories)
    }

    fn upsert_memory_from_chunk(
        &mut self,
        source_id: &str,
        chunk: &ChunkRecord,
        candidate: MemoryCandidate,
        now: &str,
    ) -> Result<MemoryRecord, AppError> {
        let memory_id = format!(
            "mem_{}",
            stable_hash_hex(&format!(
                "{}:{}:{}",
                candidate.memory_type, candidate.statement, source_id
            ))
        );
        let transaction = self.connection.transaction().map_err(memory_error)?;
        let existing_id = transaction
            .query_row(
                "SELECT id FROM memories WHERE id = ?1 LIMIT 1",
                [&memory_id],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(memory_error)?;
        let metadata_json = json!({
            "project_id": "proj_bowerbird",
            "extractor": "heuristic_v1",
            "source_chunk": chunk.id
        })
        .to_string();

        if existing_id.is_some() {
            transaction
                .execute(
                    "UPDATE memories SET canonical_text = ?1, confidence = ?2, freshness_score = ?3, status = 'canonical', updated_at = ?4, metadata_json = ?5 WHERE id = ?6",
                    params![
                        candidate.statement,
                        candidate.confidence,
                        candidate.freshness_score,
                        now,
                        metadata_json,
                        memory_id
                    ],
                )
                .map_err(memory_error)?;
        } else {
            transaction
                .execute(
                    "INSERT INTO memories (id, memory_type, canonical_text, confidence, freshness_score, status, created_at, updated_at, metadata_json) VALUES (?1, ?2, ?3, ?4, ?5, 'canonical', ?6, ?6, ?7)",
                    params![
                        memory_id,
                        candidate.memory_type,
                        candidate.statement,
                        candidate.confidence,
                        candidate.freshness_score,
                        now,
                        metadata_json
                    ],
                )
                .map_err(memory_error)?;
            transaction
                .execute(
                    "INSERT INTO memory_versions (id, memory_id, version, canonical_text, change_reason, created_at, created_by, metadata_json) VALUES (?1, ?2, 1, ?3, 'initial extraction', ?4, 'extractor:heuristic_v1', '{}')",
                    params![
                        format!("ver_{}", stable_hash_hex(&format!("{memory_id}:1"))),
                        memory_id,
                        candidate.statement,
                        now
                    ],
                )
                .map_err(memory_error)?;
        }

        transaction
            .execute(
                "INSERT OR REPLACE INTO memory_sources (memory_id, source_id, chunk_id, quote, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![memory_id, source_id, chunk.id, candidate.quote, now],
            )
            .map_err(memory_error)?;
        transaction.commit().map_err(memory_error)?;

        self.get_memory(&memory_id)
    }

    fn get_memory(&self, memory_id: &str) -> Result<MemoryRecord, AppError> {
        let mut memory = self
            .connection
            .query_row(
                "SELECT id, memory_type, canonical_text, confidence, freshness_score, status, created_at, updated_at, metadata_json FROM memories WHERE id = ?1 LIMIT 1",
                [memory_id],
                memory_row_without_refs,
            )
            .map_err(memory_error)?;
        memory.source_refs = self.source_refs_for_memory(memory_id)?;
        memory.version_count = self.version_count_for_memory(memory_id)?;
        Ok(memory)
    }

    fn source_refs_for_memory(&self, memory_id: &str) -> Result<Vec<MemorySourceRef>, AppError> {
        let mut statement = self
            .connection
            .prepare(
                "SELECT ms.source_id, ms.chunk_id, ms.quote, COALESCE(c.locator_json, '{}') FROM memory_sources ms LEFT JOIN chunks c ON c.id = ms.chunk_id WHERE ms.memory_id = ?1 ORDER BY ms.created_at ASC",
            )
            .map_err(memory_error)?;
        let refs = statement
            .query_map([memory_id], |row| {
                Ok(MemorySourceRef {
                    source_id: row.get(0)?,
                    chunk_id: row.get(1)?,
                    quote: row.get(2)?,
                    locator_json: row.get(3)?,
                })
            })
            .map_err(memory_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(memory_error)?;

        Ok(refs)
    }

    fn version_count_for_memory(&self, memory_id: &str) -> Result<i64, AppError> {
        self.connection
            .query_row(
                "SELECT COUNT(*) FROM memory_versions WHERE memory_id = ?1",
                [memory_id],
                |row| row.get(0),
            )
            .map_err(memory_error)
    }
}

pub fn extract_memories_for_source(
    vault_path: &Path,
    source_id: &str,
    now: &str,
) -> Result<Vec<MemoryRecord>, AppError> {
    let chunks = ChunkStore::open(vault_path)?.list_source_chunks(source_id)?;
    let mut store = MemoryStore::open(vault_path)?;
    store.extract_from_source_chunks(source_id, &chunks, now)
}

pub fn search_memories(
    vault_path: &Path,
    query: &str,
    limit: usize,
    canonical_only: bool,
    memory_types: &[String],
) -> Result<Vec<MemorySearchResult>, AppError> {
    MemoryStore::open(vault_path)?.search(query, limit, canonical_only, memory_types)
}

#[derive(Debug, Clone)]
struct MemoryCandidate {
    memory_type: String,
    statement: String,
    quote: String,
    confidence: f64,
    freshness_score: f64,
}

fn extract_candidates(chunk: &ChunkRecord) -> Vec<MemoryCandidate> {
    chunk
        .text
        .lines()
        .flat_map(split_sentences)
        .filter_map(|statement| candidate_from_statement(&statement, &chunk.text))
        .collect()
}

fn split_sentences(line: &str) -> Vec<String> {
    line.split(['.', '。', '\n'])
        .map(str::trim)
        .filter(|part| part.len() > 8)
        .map(|part| part.trim_start_matches("- ").to_string())
        .collect()
}

fn candidate_from_statement(statement: &str, chunk_text: &str) -> Option<MemoryCandidate> {
    let normalized = statement
        .trim_start_matches('#')
        .trim()
        .trim_start_matches("- ")
        .to_string();
    if normalized.is_empty() {
        return None;
    }

    let lower = normalized.to_ascii_lowercase();
    let (memory_type, canonical_text, confidence) =
        if let Some(value) = strip_label(&normalized, "Decision:") {
            ("decision", value, 0.86)
        } else if let Some(value) = strip_label(&normalized, "Todo:") {
            ("todo", value, 0.74)
        } else if let Some(value) = strip_label(&normalized, "Claim:") {
            ("claim", value, 0.78)
        } else if lower.contains("decision") || lower.contains("choose") || lower.contains("uses")
        {
            ("decision", normalized.as_str(), 0.72)
        } else if lower.contains("todo") || lower.contains("next") {
            ("todo", normalized.as_str(), 0.66)
        } else {
            ("project", normalized.as_str(), 0.62)
        };

    Some(MemoryCandidate {
        memory_type: memory_type.to_string(),
        statement: canonical_text.trim().to_string(),
        quote: quote_for_statement(chunk_text, canonical_text),
        confidence,
        freshness_score: 0.88,
    })
}

fn strip_label<'a>(value: &'a str, label: &str) -> Option<&'a str> {
    value.strip_prefix(label).map(str::trim)
}

fn quote_for_statement(chunk_text: &str, statement: &str) -> String {
    let normalized_statement = statement
        .trim()
        .trim_end_matches('.')
        .trim_end_matches('。');

    chunk_text
        .lines()
        .find(|line| {
            let normalized_line = line.trim().trim_end_matches('.').trim_end_matches('。');
            normalized_line.contains(normalized_statement)
                || normalized_line
                    .strip_prefix("Decision:")
                    .map(str::trim)
                    .is_some_and(|value| value.contains(normalized_statement))
                || normalized_line
                    .strip_prefix("Todo:")
                    .map(str::trim)
                    .is_some_and(|value| value.contains(normalized_statement))
                || normalized_line
                    .strip_prefix("Claim:")
                    .map(str::trim)
                    .is_some_and(|value| value.contains(normalized_statement))
        })
        .unwrap_or(normalized_statement)
        .trim()
        .to_string()
}

fn tokenize(value: &str) -> Vec<String> {
    value
        .to_ascii_lowercase()
        .split(|character: char| !character.is_alphanumeric())
        .filter(|token| token.len() > 1)
        .map(str::to_string)
        .collect()
}

fn round_score(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn memory_row_without_refs(row: &rusqlite::Row<'_>) -> rusqlite::Result<MemoryRecord> {
    Ok(MemoryRecord {
        id: row.get(0)?,
        memory_type: row.get(1)?,
        canonical_text: row.get(2)?,
        confidence: row.get(3)?,
        freshness_score: row.get(4)?,
        status: row.get(5)?,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
        metadata_json: row.get(8)?,
        source_refs: Vec::new(),
        version_count: 0,
    })
}

fn memory_error(error: impl ToString) -> AppError {
    AppError::new(AppErrorCode::SourceRegistryFailed, "Memory store operation failed.")
        .with_detail(error.to_string())
        .with_recovery_hint("Retry the memory operation. If it repeats, reopen the vault.")
}

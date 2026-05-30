use std::{fs, path::Path};

use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    db::{initialize_vault_database, open_vault_database},
    errors::{AppError, AppErrorCode},
    permissions::stable_hash_hex,
    sources::registry::{SourceRecord, SourceRegistry, SourceType},
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChunkRecord {
    pub id: String,
    pub source_id: String,
    pub chunk_index: i64,
    pub text: String,
    pub token_count: Option<i64>,
    pub locator_json: String,
    pub content_hash: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedChunk {
    text: String,
    locator_json: String,
}

pub struct ChunkStore {
    connection: rusqlite::Connection,
}

impl ChunkStore {
    pub fn open(vault_path: &Path) -> Result<Self, AppError> {
        initialize_vault_database(vault_path)?;
        let connection = open_vault_database(vault_path)?;
        Ok(Self { connection })
    }

    fn replace_source_chunks(
        &mut self,
        source_id: &str,
        parsed_chunks: &[ParsedChunk],
        now: &str,
    ) -> Result<Vec<ChunkRecord>, AppError> {
        let transaction = self.connection.transaction().map_err(chunk_error)?;

        transaction
            .execute("DELETE FROM chunks WHERE source_id = ?1", [source_id])
            .map_err(chunk_error)?;

        for (index, chunk) in parsed_chunks.iter().enumerate() {
            let content_hash = stable_hash_hex(&chunk.text);
            let id = format!(
                "chunk_{}",
                stable_hash_hex(&format!("{source_id}:{index}:{content_hash}"))
            );
            transaction
                .execute(
                    "INSERT INTO chunks (id, source_id, chunk_index, text, token_count, locator_json, content_hash, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        id,
                        source_id,
                        index as i64,
                        chunk.text,
                        token_count(&chunk.text),
                        chunk.locator_json,
                        content_hash,
                        now
                    ],
                )
                .map_err(chunk_error)?;
        }

        transaction.commit().map_err(chunk_error)?;
        self.list_source_chunks(source_id)
    }

    pub fn list_source_chunks(&self, source_id: &str) -> Result<Vec<ChunkRecord>, AppError> {
        let mut statement = self
            .connection
            .prepare(
                "SELECT id, source_id, chunk_index, text, token_count, locator_json, content_hash, created_at FROM chunks WHERE source_id = ?1 ORDER BY chunk_index ASC",
            )
            .map_err(chunk_error)?;

        let chunks = statement
            .query_map([source_id], chunk_record_from_row)
            .map_err(chunk_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(chunk_error)?;

        Ok(chunks)
    }
}

pub fn parse_source_to_chunks(
    vault_path: &Path,
    source_id: &str,
    now: &str,
) -> Result<Vec<ChunkRecord>, AppError> {
    let registry = SourceRegistry::open(vault_path)?;
    let source = registry.get_source(source_id)?;
    let parsed_chunks = parse_source(&source)?;
    let mut store = ChunkStore::open(vault_path)?;
    store.replace_source_chunks(source_id, &parsed_chunks, now)
}

pub fn preview_text(chunks: &[ChunkRecord]) -> String {
    chunks
        .iter()
        .take(3)
        .map(|chunk| chunk.text.trim())
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn parse_source(source: &SourceRecord) -> Result<Vec<ParsedChunk>, AppError> {
    match source.source_type {
        SourceType::Markdown => parse_markdown_file(&path_from_file_uri(&source.uri)?),
        SourceType::GitRepo => parse_git_readme(source),
        SourceType::Pdf => parse_pdf_file(&path_from_file_uri(&source.uri)?),
        SourceType::Url => parse_url_snapshot(source),
    }
}

fn parse_markdown_file(path: &Path) -> Result<Vec<ParsedChunk>, AppError> {
    let text = fs::read_to_string(path).map_err(|error| {
        AppError::new(
            AppErrorCode::SourceRegistryFailed,
            "Markdown source could not be read.",
        )
        .with_detail(error.to_string())
        .with_recovery_hint("Check that the file is still readable and authorized.")
    })?;

    Ok(split_markdown_into_chunks(
        &text,
        &path.to_string_lossy(),
        path.file_name()
            .map(|name| name.to_string_lossy().to_string())
            .as_deref(),
    ))
}

fn parse_git_readme(source: &SourceRecord) -> Result<Vec<ParsedChunk>, AppError> {
    let metadata: serde_json::Value = serde_json::from_str(&source.metadata_json).map_err(|error| {
        AppError::new(
            AppErrorCode::SourceRegistryFailed,
            "Git source metadata is not valid JSON.",
        )
        .with_detail(error.to_string())
        .with_recovery_hint("Rescan the Git repository source.")
    })?;
    let readme_path = metadata
        .get("readme_path")
        .and_then(|value| value.as_str())
        .ok_or_else(|| unsupported_parse_error("Git repository has no README to parse."))?;
    let path = Path::new(readme_path);
    let text = fs::read_to_string(path).map_err(|error| {
        AppError::new(AppErrorCode::SourceRegistryFailed, "Git README could not be read.")
            .with_detail(error.to_string())
            .with_recovery_hint("Check that the repository README is still readable.")
    })?;

    Ok(split_markdown_into_chunks(&text, readme_path, Some("README.md")))
}

fn parse_pdf_file(path: &Path) -> Result<Vec<ParsedChunk>, AppError> {
    let bytes = fs::read(path).map_err(|error| {
        AppError::new(AppErrorCode::SourceRegistryFailed, "PDF source could not be read.")
            .with_detail(error.to_string())
            .with_recovery_hint("Check that the PDF is still readable and authorized.")
    })?;
    let extracted = extract_readable_pdf_text(&bytes);
    let text = if extracted.trim().is_empty() {
        format!(
            "PDF source {} was imported, but no embedded text stream was found by the local parser.",
            path.file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| path.to_string_lossy().to_string())
        )
    } else {
        extracted
    };

    Ok(vec![ParsedChunk {
        text,
        locator_json: json!({
            "kind": "pdf",
            "source": path.file_name().map(|name| name.to_string_lossy().to_string()),
            "path": path,
            "page": 1
        })
        .to_string(),
    }])
}

fn parse_url_snapshot(source: &SourceRecord) -> Result<Vec<ParsedChunk>, AppError> {
    let metadata: serde_json::Value = serde_json::from_str(&source.metadata_json).map_err(|error| {
        AppError::new(
            AppErrorCode::SourceRegistryFailed,
            "URL source metadata is not valid JSON.",
        )
        .with_detail(error.to_string())
        .with_recovery_hint("Re-add the URL source.")
    })?;
    let snapshot_text = metadata
        .get("snapshot_text")
        .and_then(|value| value.as_str())
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let title = source.title.as_deref().unwrap_or(&source.uri);
    let text = snapshot_text
        .map(str::to_string)
        .unwrap_or_else(|| format!("URL source: {title}\nCanonical URL: {}", source.uri));

    Ok(vec![ParsedChunk {
        text,
        locator_json: json!({
            "kind": "url",
            "source": title,
            "url": source.uri
        })
        .to_string(),
    }])
}

fn extract_readable_pdf_text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .lines()
        .map(str::trim)
        .filter(|segment| segment.len() > 12)
        .filter(|segment| {
            !segment.starts_with('%')
                && !segment.starts_with("xref")
                && !segment.starts_with("trailer")
                && !segment.contains(" obj")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn split_markdown_into_chunks(
    text: &str,
    source_path: &str,
    source_label: Option<&str>,
) -> Vec<ParsedChunk> {
    let mut chunks = Vec::new();
    let mut current_lines: Vec<(usize, &str)> = Vec::new();
    let mut current_heading: Option<String> = None;

    for (zero_index, line) in text.lines().enumerate() {
        let line_number = zero_index + 1;
        let is_heading = line.trim_start().starts_with('#');

        if is_heading && !current_lines.is_empty() {
            push_markdown_chunk(
                &mut chunks,
                &current_lines,
                source_path,
                source_label,
                current_heading.as_deref(),
            );
            current_lines.clear();
        }

        if is_heading {
            current_heading = Some(line.trim_start_matches('#').trim().to_string());
        }
        current_lines.push((line_number, line));
    }

    if !current_lines.is_empty() {
        push_markdown_chunk(
            &mut chunks,
            &current_lines,
            source_path,
            source_label,
            current_heading.as_deref(),
        );
    }

    chunks
}

fn push_markdown_chunk(
    chunks: &mut Vec<ParsedChunk>,
    lines: &[(usize, &str)],
    source_path: &str,
    source_label: Option<&str>,
    heading: Option<&str>,
) {
    let text = lines
        .iter()
        .map(|(_, line)| *line)
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string();

    if text.is_empty() {
        return;
    }

    let start_line = lines.first().map(|(line, _)| *line).unwrap_or(1);
    let end_line = lines.last().map(|(line, _)| *line).unwrap_or(start_line);

    chunks.push(ParsedChunk {
        text,
        locator_json: json!({
            "kind": "markdown",
            "source": source_label.unwrap_or(source_path),
            "path": source_path,
            "heading": heading,
            "start_line": start_line,
            "end_line": end_line
        })
        .to_string(),
    });
}

fn path_from_file_uri(uri: &str) -> Result<std::path::PathBuf, AppError> {
    let Some(path) = uri.strip_prefix("file://") else {
        return Err(unsupported_parse_error("Local source URI is not a file URI."));
    };

    Ok(std::path::PathBuf::from(path))
}

fn token_count(text: &str) -> i64 {
    text.split_whitespace().count() as i64
}

fn chunk_record_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ChunkRecord> {
    Ok(ChunkRecord {
        id: row.get(0)?,
        source_id: row.get(1)?,
        chunk_index: row.get(2)?,
        text: row.get(3)?,
        token_count: row.get(4)?,
        locator_json: row.get(5)?,
        content_hash: row.get(6)?,
        created_at: row.get(7)?,
    })
}

fn unsupported_parse_error(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::SourceUnsupportedType, message)
        .with_recovery_hint("Use Markdown or a Git repository README for this parser pass.")
}

fn chunk_error(error: impl ToString) -> AppError {
    AppError::new(AppErrorCode::SourceRegistryFailed, "Chunk store operation failed.")
        .with_detail(error.to_string())
        .with_recovery_hint("Retry parsing the source. If it repeats, reopen the vault.")
}

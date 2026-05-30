use std::path::Path;

use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::{
    db::{initialize_vault_database, open_vault_database},
    errors::{AppError, AppErrorCode},
    permissions::stable_hash_hex,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobRecord {
    pub id: String,
    pub job_type: String,
    pub status: String,
    pub payload_json: String,
    pub error_json: Option<String>,
    pub attempts: i64,
    pub created_at: String,
    pub updated_at: String,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
}

pub struct JobStore {
    connection: rusqlite::Connection,
}

impl JobStore {
    pub fn open(vault_path: &Path) -> Result<Self, AppError> {
        initialize_vault_database(vault_path)?;
        let connection = open_vault_database(vault_path)?;
        Ok(Self { connection })
    }

    pub fn create_queued(
        &self,
        job_type: &str,
        payload_json: &str,
        now: &str,
    ) -> Result<JobRecord, AppError> {
        let id = format!("job_{}", stable_hash_hex(&format!("{job_type}:{payload_json}:{now}")));

        self.connection
            .execute(
                "INSERT INTO jobs (id, job_type, status, payload_json, attempts, created_at, updated_at) VALUES (?1, ?2, 'queued', ?3, 0, ?4, ?4)",
                params![id, job_type, payload_json, now],
            )
            .map_err(job_error)?;

        self.find_by_id(&id)
    }

    pub fn mark_running(&self, job_id: &str, now: &str) -> Result<JobRecord, AppError> {
        self.connection
            .execute(
                "UPDATE jobs SET status = 'running', attempts = attempts + 1, updated_at = ?1, started_at = ?1 WHERE id = ?2 AND status = 'queued'",
                params![now, job_id],
            )
            .map_err(job_error)?;

        self.find_by_id(job_id)
    }

    pub fn mark_succeeded(&self, job_id: &str, now: &str) -> Result<JobRecord, AppError> {
        self.connection
            .execute(
                "UPDATE jobs SET status = 'succeeded', updated_at = ?1, finished_at = ?1 WHERE id = ?2 AND status = 'running'",
                params![now, job_id],
            )
            .map_err(job_error)?;

        self.find_by_id(job_id)
    }

    pub fn mark_failed(
        &self,
        job_id: &str,
        error_json: &str,
        now: &str,
    ) -> Result<JobRecord, AppError> {
        self.connection
            .execute(
                "UPDATE jobs SET status = 'failed', error_json = ?1, updated_at = ?2, finished_at = ?2 WHERE id = ?3",
                params![error_json, now, job_id],
            )
            .map_err(job_error)?;

        self.find_by_id(job_id)
    }

    fn find_by_id(&self, id: &str) -> Result<JobRecord, AppError> {
        self.connection
            .query_row(
                "SELECT id, job_type, status, payload_json, error_json, attempts, created_at, updated_at, started_at, finished_at FROM jobs WHERE id = ?1 LIMIT 1",
                [id],
                job_record_from_row,
            )
            .map_err(job_error)
    }
}

fn job_record_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<JobRecord> {
    Ok(JobRecord {
        id: row.get(0)?,
        job_type: row.get(1)?,
        status: row.get(2)?,
        payload_json: row.get(3)?,
        error_json: row.get(4)?,
        attempts: row.get(5)?,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
        started_at: row.get(8)?,
        finished_at: row.get(9)?,
    })
}

fn job_error(error: impl ToString) -> AppError {
    AppError::new(AppErrorCode::SourceRegistryFailed, "Job store operation failed.")
        .with_detail(error.to_string())
        .with_recovery_hint("Retry the job. If it repeats, reopen the vault.")
}

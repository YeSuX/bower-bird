pub mod migrations;

use std::path::{Path, PathBuf};

use crate::errors::{AppError, AppErrorCode};

pub const DATABASE_FILE_NAME: &str = "bowerbird.sqlite";

pub fn database_path(vault_path: &Path) -> PathBuf {
    vault_path.join(DATABASE_FILE_NAME)
}

pub fn open_vault_database(vault_path: &Path) -> Result<rusqlite::Connection, AppError> {
    let path = database_path(vault_path);
    let connection = rusqlite::Connection::open(&path).map_err(|error| {
        AppError::new(
            AppErrorCode::DatabaseOpenFailed,
            "Vault database could not be opened.",
        )
        .with_detail(error.to_string())
        .with_recovery_hint("Check that the vault folder is readable and writable.")
    })?;

    configure_connection(&connection)?;
    Ok(connection)
}

pub fn initialize_vault_database(vault_path: &Path) -> Result<i32, AppError> {
    let mut connection = open_vault_database(vault_path)?;
    migrations::run_migrations(&mut connection)?;
    migrations::schema_version(&connection)
}

pub fn current_schema_version(vault_path: &Path) -> Result<i32, AppError> {
    let connection = open_vault_database(vault_path)?;
    migrations::schema_version(&connection)
}

fn configure_connection(connection: &rusqlite::Connection) -> Result<(), AppError> {
    connection
        .execute_batch(
            r#"
            PRAGMA foreign_keys = ON;
            PRAGMA journal_mode = WAL;
            "#,
        )
        .map_err(|error| {
            AppError::new(
                AppErrorCode::DatabaseOpenFailed,
                "Vault database connection could not be configured.",
            )
            .with_detail(error.to_string())
            .with_recovery_hint("Close Bowerbird and reopen the vault to retry database setup.")
        })
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::{Path, PathBuf},
        time::{SystemTime, UNIX_EPOCH},
    };

    use super::{
        current_schema_version, database_path, initialize_vault_database, open_vault_database,
        DATABASE_FILE_NAME,
    };

    const CORE_TABLES: &[&str] = &[
        "schema_migrations",
        "sources",
        "chunks",
        "memories",
        "memory_sources",
        "memory_versions",
        "conflicts",
        "jobs",
        "mcp_call_logs",
    ];
    const CORE_INDEXES: &[&str] = &[
        "idx_sources_status",
        "idx_chunks_source_id",
        "idx_memories_type_status",
        "idx_memory_sources_source_id",
        "idx_conflicts_status",
        "idx_jobs_status_type",
        "idx_mcp_call_logs_tool_called_at",
    ];

    fn unique_temp_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time should be after UNIX_EPOCH")
            .as_nanos();
        std::env::temp_dir().join(format!("bowerbird-db-{name}-{nanos}"))
    }

    fn table_exists(connection: &rusqlite::Connection, table_name: &str) -> bool {
        sqlite_master_object_exists(connection, "table", table_name)
    }

    fn index_exists(connection: &rusqlite::Connection, index_name: &str) -> bool {
        sqlite_master_object_exists(connection, "index", index_name)
    }

    fn sqlite_master_object_exists(
        connection: &rusqlite::Connection,
        object_type: &str,
        object_name: &str,
    ) -> bool {
        connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = ?1 AND name = ?2)",
                (object_type, object_name),
                |row| row.get::<_, i32>(0),
            )
            .expect("sqlite_master existence query should work")
            == 1
    }

    #[test]
    fn database_path_points_to_vault_sqlite_file() {
        let path = database_path(Path::new("/tmp/bowerbird-vault"));

        assert!(path.ends_with(DATABASE_FILE_NAME));
        assert_eq!(
            path.to_string_lossy(),
            "/tmp/bowerbird-vault/bowerbird.sqlite"
        );
    }

    #[test]
    fn initialize_vault_database_migrates_empty_database() {
        let vault_path = unique_temp_path("empty");
        fs::create_dir_all(&vault_path).expect("test should create vault dir");

        let version = initialize_vault_database(&vault_path)
            .expect("empty database should migrate to latest schema");
        let connection = open_vault_database(&vault_path).expect("database should open");

        assert_eq!(version, 1);
        assert_eq!(
            current_schema_version(&vault_path).expect("schema version should be readable"),
            1
        );
        for table_name in CORE_TABLES {
            assert!(
                table_exists(&connection, table_name),
                "{table_name} table should exist"
            );
        }
        for index_name in CORE_INDEXES {
            assert!(
                index_exists(&connection, index_name),
                "{index_name} index should exist"
            );
        }

        let _ = fs::remove_dir_all(vault_path);
    }

    #[test]
    fn initialize_vault_database_is_idempotent() {
        let vault_path = unique_temp_path("idempotent");
        fs::create_dir_all(&vault_path).expect("test should create vault dir");

        initialize_vault_database(&vault_path).expect("first migration should pass");
        initialize_vault_database(&vault_path).expect("second migration should be a no-op");

        let connection = open_vault_database(&vault_path).expect("database should open");
        let migration_count: i32 = connection
            .query_row("SELECT COUNT(*) FROM schema_migrations", [], |row| {
                row.get(0)
            })
            .expect("migration count should be readable");

        assert_eq!(migration_count, 1);
        assert_eq!(
            current_schema_version(&vault_path).expect("schema version should be readable"),
            1
        );

        let _ = fs::remove_dir_all(vault_path);
    }
}

use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::OptionalExtension;

use crate::errors::{AppError, AppErrorCode};

pub struct Migration {
    pub version: i32,
    pub name: &'static str,
    pub sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    name: "initial_schema",
    sql: include_str!("../../migrations/0001_initial.sql"),
}];

pub fn run_migrations(connection: &mut rusqlite::Connection) -> Result<(), AppError> {
    run_migrations_with(connection, MIGRATIONS)
}

pub fn schema_version(connection: &rusqlite::Connection) -> Result<i32, AppError> {
    connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|error| {
            AppError::new(
                AppErrorCode::DatabaseSchemaInvalid,
                "Database schema version could not be read.",
            )
            .with_detail(error.to_string())
            .with_recovery_hint("Close Bowerbird and reopen the vault to retry schema inspection.")
        })
}

fn run_migrations_with(
    connection: &mut rusqlite::Connection,
    migrations: &[Migration],
) -> Result<(), AppError> {
    ensure_schema_migrations_table(connection)?;

    for migration in migrations {
        if let Some(applied_checksum) = applied_checksum(connection, migration.version)? {
            let expected_checksum = checksum_sql(migration.sql);

            if applied_checksum != expected_checksum {
                return Err(AppError::new(
                    AppErrorCode::DatabaseSchemaInvalid,
                    "Database migration checksum does not match the bundled migration.",
                )
                .with_detail(format!(
                    "version={} name={} expected={} actual={}",
                    migration.version, migration.name, expected_checksum, applied_checksum
                ))
                .with_recovery_hint(
                    "Back up the vault and inspect the database before continuing.",
                ));
            }

            continue;
        }

        apply_migration(connection, migration)?;
    }

    Ok(())
}

fn ensure_schema_migrations_table(connection: &rusqlite::Connection) -> Result<(), AppError> {
    connection
        .execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS schema_migrations (
              version INTEGER PRIMARY KEY,
              name TEXT NOT NULL,
              checksum TEXT NOT NULL,
              applied_at TEXT NOT NULL
            );
            "#,
        )
        .map_err(|error| migration_error("Schema migration table could not be created.", error))
}

fn applied_checksum(
    connection: &rusqlite::Connection,
    version: i32,
) -> Result<Option<String>, AppError> {
    connection
        .query_row(
            "SELECT checksum FROM schema_migrations WHERE version = ?1",
            [version],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| migration_error("Applied migration state could not be read.", error))
}

fn apply_migration(
    connection: &mut rusqlite::Connection,
    migration: &Migration,
) -> Result<(), AppError> {
    let checksum = checksum_sql(migration.sql);
    let applied_at = current_timestamp();
    let transaction = connection.transaction().map_err(|error| {
        migration_error("Database migration transaction could not start.", error)
    })?;

    transaction.execute_batch(migration.sql).map_err(|error| {
        migration_error(
            format!(
                "Database migration {} ({}) failed.",
                migration.version, migration.name
            ),
            error,
        )
    })?;

    transaction
        .execute(
            "INSERT INTO schema_migrations (version, name, checksum, applied_at) VALUES (?1, ?2, ?3, ?4)",
            (migration.version, migration.name, checksum, applied_at),
        )
        .map_err(|error| migration_error("Migration record could not be written.", error))?;

    transaction
        .pragma_update(None, "user_version", migration.version)
        .map_err(|error| migration_error("Database schema version could not be updated.", error))?;

    transaction
        .commit()
        .map_err(|error| migration_error("Database migration transaction could not commit.", error))
}

fn checksum_sql(sql: &str) -> String {
    let mut hash = 0xcbf29ce484222325_u64;

    for byte in sql.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }

    format!("{hash:016x}")
}

fn current_timestamp() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time should be after UNIX_EPOCH")
        .as_nanos();

    format!("unix:{nanos}")
}

fn migration_error(message: impl Into<String>, error: rusqlite::Error) -> AppError {
    AppError::new(AppErrorCode::DatabaseMigrationFailed, message)
        .with_detail(error.to_string())
        .with_recovery_hint(
            "Close Bowerbird, back up the vault, then reopen the vault to retry migration.",
        )
}

#[cfg(test)]
mod tests {
    use super::{run_migrations, schema_version, Migration};

    fn migration_count(connection: &rusqlite::Connection) -> i32 {
        connection
            .query_row("SELECT COUNT(*) FROM schema_migrations", [], |row| {
                row.get(0)
            })
            .expect("migration count should be readable")
    }

    #[test]
    fn empty_database_migrates_to_schema_version_one() {
        let mut connection =
            rusqlite::Connection::open_in_memory().expect("in-memory database should open");

        run_migrations(&mut connection).expect("empty database should migrate");

        assert_eq!(schema_version(&connection).expect("version should read"), 1);
        assert_eq!(migration_count(&connection), 1);
    }

    #[test]
    fn repeated_migration_does_not_insert_duplicate_records() {
        let mut connection =
            rusqlite::Connection::open_in_memory().expect("in-memory database should open");

        run_migrations(&mut connection).expect("first migration should pass");
        run_migrations(&mut connection).expect("second migration should pass");

        assert_eq!(schema_version(&connection).expect("version should read"), 1);
        assert_eq!(migration_count(&connection), 1);
    }

    #[test]
    fn migration_failure_rolls_back_current_migration() {
        let mut connection =
            rusqlite::Connection::open_in_memory().expect("in-memory database should open");
        let migrations = [
            Migration {
                version: 1,
                name: "valid",
                sql: "CREATE TABLE rollback_probe (id TEXT PRIMARY KEY);",
            },
            Migration {
                version: 2,
                name: "broken",
                sql: "CREATE TABLE broken (id TEXT PRIMARY KEY); INSERT INTO missing_table VALUES (1);",
            },
        ];

        let error = super::run_migrations_with(&mut connection, &migrations)
            .expect_err("broken migration should fail");

        assert_eq!(
            error.code,
            crate::errors::AppErrorCode::DatabaseMigrationFailed
        );
        assert_eq!(schema_version(&connection).expect("version should read"), 1);
        assert!(
            table_exists(&connection, "rollback_probe"),
            "committed migration should remain"
        );
        assert!(
            !table_exists(&connection, "broken"),
            "failed migration should roll back created table"
        );
    }

    fn table_exists(connection: &rusqlite::Connection, table_name: &str) -> bool {
        connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
                [table_name],
                |row| row.get::<_, i32>(0),
            )
            .expect("table existence query should work")
            == 1
    }
}

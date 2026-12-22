//! SQLite pool creation and embedded migrations.

use std::str::FromStr;

use sqlx::SqlitePool;
use sqlx::migrate::Migrator;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use thiserror::Error;

/// Migrations embedded at compile time from the workspace `migrations/` folder.
static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");

/// Number of pooled connections for file-backed databases.
const FILE_DATABASE_POOL_SIZE: u32 = 5;
/// In-memory SQLite databases are per-connection, so keep exactly one connection.
const MEMORY_DATABASE_POOL_SIZE: u32 = 1;

/// Errors returned while connecting to or migrating the database.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum DatabaseError {
    /// The URL did not start with the `sqlite:` scheme.
    #[error("DATABASE_URL must start with sqlite: (got {0:?})")]
    InvalidUrl(String),
    /// `SQLx` failed to parse the URL, connect, or run a statement.
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    /// An embedded migration failed.
    #[error("migration error: {0}")]
    Migration(#[from] sqlx::migrate::MigrateError),
}

/// Connects to SQLite and applies every embedded migration.
///
/// Accepts `SQLx` `SQLite` URLs such as `sqlite::memory:`,
/// `sqlite://tasks.db?mode=rwc`, or `sqlite://data/tasks.db`.
///
/// # Errors
///
/// Returns [`DatabaseError`] when the URL is invalid, the connection fails, or a
/// migration fails.
pub async fn connect(database_url: &str) -> Result<SqlitePool, DatabaseError> {
    if !database_url.starts_with("sqlite:") {
        return Err(DatabaseError::InvalidUrl(database_url.to_owned()));
    }
    let options = SqliteConnectOptions::from_str(database_url)?
        .create_if_missing(true)
        .foreign_keys(true);
    let max_connections =
        if database_url.contains(":memory:") || database_url.contains("mode=memory") {
            MEMORY_DATABASE_POOL_SIZE
        } else {
            FILE_DATABASE_POOL_SIZE
        };
    let pool = SqlitePoolOptions::new()
        .max_connections(max_connections)
        .connect_with(options)
        .await?;
    MIGRATOR.run(&pool).await?;
    Ok(pool)
}

/// Executes a trivial query to verify that the database is reachable.
///
/// # Errors
///
/// Returns the `SQLx` error message when the query fails.
pub async fn ping(pool: &SqlitePool) -> Result<(), String> {
    sqlx::query_scalar::<_, i64>("SELECT 1")
        .fetch_one(pool)
        .await
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn memory_database_connects_and_applies_migrations() {
        let pool = connect("sqlite::memory:")
            .await
            .expect("memory database connects");
        ping(&pool).await.expect("ping succeeds");
        let tables: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'tasks'",
        )
        .fetch_one(&pool)
        .await
        .expect("query succeeds");
        assert_eq!(tables, 1, "tasks table must exist after migrations");
    }

    #[tokio::test]
    async fn invalid_database_url_is_rejected() {
        let result = connect("not-a-sqlite-url").await;
        assert!(
            matches!(result, Err(DatabaseError::InvalidUrl(_))),
            "URLs without the sqlite: scheme must be rejected"
        );
    }
}

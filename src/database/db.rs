use crate::utils::{paths, Result, StrikerError};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::SqlitePool;
use std::str::FromStr;

pub fn options() -> Result<SqliteConnectOptions> {
    let db_path = paths::db_path()?;
    Ok(
        SqliteConnectOptions::from_str(&format!("sqlite:{}", db_path.display()))?
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .foreign_keys(true)
            .busy_timeout(std::time::Duration::from_secs(30)),
    )
}

/// Create a pool without connecting (for UI init); migrations still required.
pub fn lazy_pool() -> Result<SqlitePool> {
    Ok(SqlitePoolOptions::new()
        .max_connections(8)
        .connect_lazy_with(options()?))
}

pub async fn connect() -> Result<SqlitePool> {
    let pool = SqlitePoolOptions::new()
        .max_connections(8)
        .connect_with(options()?)
        .await
        .map_err(StrikerError::Database)?;

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .map_err(|e| StrikerError::Database(sqlx::Error::Migrate(Box::new(e))))?;

    Ok(pool)
}

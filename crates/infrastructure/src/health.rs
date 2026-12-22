//! SQLite-backed readiness probe.

use async_trait::async_trait;
use crud_application::HealthProbe;
use sqlx::SqlitePool;

use crate::database::ping;

/// [`HealthProbe`] implementation that pings SQLite with `SELECT 1`.
#[derive(Debug, Clone)]
pub struct SqliteHealthProbe {
    pool: SqlitePool,
}

impl SqliteHealthProbe {
    /// Creates a probe on top of an existing pool.
    #[must_use]
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl HealthProbe for SqliteHealthProbe {
    async fn ping(&self) -> Result<(), String> {
        ping(&self.pool).await
    }
}

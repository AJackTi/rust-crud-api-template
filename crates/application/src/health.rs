//! Readiness probe port.

use async_trait::async_trait;

/// Port used by the readiness endpoint to verify critical dependencies.
///
/// Infrastructure adapters implement it (for example a `SQLx` `SELECT 1`), which
/// keeps the API layer independent from the database driver.
#[async_trait]
pub trait HealthProbe: Send + Sync {
    /// Verifies that the dependency is reachable.
    ///
    /// # Errors
    ///
    /// Returns a human-readable message when the dependency is unavailable.
    async fn ping(&self) -> Result<(), String>;
}

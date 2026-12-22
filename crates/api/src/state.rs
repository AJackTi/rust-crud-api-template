//! Shared application state injected into handlers.

use std::fmt;
use std::sync::Arc;

use crud_application::{HealthProbe, TaskService};

/// State shared by every Axum handler.
///
/// Holds only application ports/services, never concrete infrastructure types;
/// tests can inject fakes and the server crate injects SQLite adapters.
#[derive(Clone)]
pub struct AppState {
    tasks: Arc<TaskService>,
    health: Arc<dyn HealthProbe>,
}

impl fmt::Debug for AppState {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("AppState")
    }
}

impl AppState {
    /// Creates the state from the task service and a readiness probe.
    #[must_use]
    pub fn new(tasks: Arc<TaskService>, health: Arc<dyn HealthProbe>) -> Self {
        Self { tasks, health }
    }

    pub(crate) fn tasks(&self) -> &TaskService {
        &self.tasks
    }

    pub(crate) fn health(&self) -> &dyn HealthProbe {
        self.health.as_ref()
    }
}

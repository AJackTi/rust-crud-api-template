//! Repository port for persistent tasks.

use async_trait::async_trait;
use uuid::Uuid;

use crate::error::RepositoryError;
use crate::task::{Task, TaskStatus};

/// Filter and pagination for listing tasks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskFilter {
    /// Restrict results to this status, when set.
    pub status: Option<TaskStatus>,
    /// Maximum number of items to return.
    pub limit: u32,
    /// Number of items to skip.
    pub offset: u32,
}

/// A page of tasks plus the total number of rows matching the filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskPage {
    /// Tasks in the requested order (newest first).
    pub items: Vec<Task>,
    /// Total number of tasks matching the filter, ignoring pagination.
    pub total: u64,
}

/// Persistence port for [`Task`] aggregates.
///
/// The application layer depends on this trait only; the infrastructure layer
/// provides concrete implementations (for example `SQLx` with `SQLite`).
#[async_trait]
pub trait TaskRepository: Send + Sync {
    /// Stores a new task.
    ///
    /// # Errors
    ///
    /// Returns [`RepositoryError`] when the backing store fails.
    async fn create(&self, task: &Task) -> Result<(), RepositoryError>;

    /// Loads a task by `id`, or `None` when it does not exist.
    ///
    /// # Errors
    ///
    /// Returns [`RepositoryError`] when the backing store fails.
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Task>, RepositoryError>;

    /// Replaces an existing task with the supplied state.
    ///
    /// # Errors
    ///
    /// Returns [`RepositoryError::NotFound`] when the row no longer exists, or
    /// [`RepositoryError::Unexpected`] when the backing store fails.
    async fn update(&self, task: &Task) -> Result<(), RepositoryError>;

    /// Deletes a task, returning `true` when a row was removed.
    ///
    /// # Errors
    ///
    /// Returns [`RepositoryError`] when the backing store fails.
    async fn delete(&self, id: Uuid) -> Result<bool, RepositoryError>;

    /// Lists tasks matching `filter`, ordered newest first.
    ///
    /// # Errors
    ///
    /// Returns [`RepositoryError`] when the backing store fails.
    async fn list(&self, filter: &TaskFilter) -> Result<TaskPage, RepositoryError>;
}

//! Domain and repository error types.

use thiserror::Error;

/// Errors raised when domain invariants are violated.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum DomainError {
    /// A field failed validation; the message is safe to return to API clients.
    #[error("{0}")]
    Validation(String),
}

impl DomainError {
    /// Creates a validation error from any displayable message.
    pub fn validation(message: impl Into<String>) -> Self {
        Self::Validation(message.into())
    }
}

/// Errors returned by [`crate::TaskRepository`] implementations.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum RepositoryError {
    /// The requested record does not exist.
    #[error("record not found")]
    NotFound,
    /// The backing store failed; the message is intended for logs, not clients.
    #[error("repository failure: {0}")]
    Unexpected(String),
}

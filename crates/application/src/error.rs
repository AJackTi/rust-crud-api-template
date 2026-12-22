//! Application-level errors.

use crud_domain::{DomainError, RepositoryError};
use thiserror::Error;

/// Errors returned by use cases.
///
/// Presentation layers map these variants to transport-specific responses:
/// validation → 400, not found → 404, internal → 500 (without leaking details).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum ApplicationError {
    /// Input failed a domain or application validation rule.
    #[error("{0}")]
    Validation(String),
    /// The requested resource does not exist.
    #[error("task not found")]
    NotFound,
    /// An unexpected infrastructure failure; details belong in logs only.
    #[error("internal error: {0}")]
    Internal(String),
}

impl ApplicationError {
    /// Creates a validation error from any displayable message.
    pub fn validation(message: impl Into<String>) -> Self {
        Self::Validation(message.into())
    }
}

impl From<DomainError> for ApplicationError {
    fn from(error: DomainError) -> Self {
        match &error {
            DomainError::Validation(message) => Self::Validation(message.clone()),
            _ => Self::Validation(error.to_string()),
        }
    }
}

impl From<RepositoryError> for ApplicationError {
    fn from(error: RepositoryError) -> Self {
        match &error {
            RepositoryError::NotFound => Self::NotFound,
            RepositoryError::Unexpected(message) => Self::Internal(message.clone()),
            _ => Self::Internal(error.to_string()),
        }
    }
}

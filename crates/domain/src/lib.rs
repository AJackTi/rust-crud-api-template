//! Domain layer of the CRUD API template.
//!
//! This crate is the innermost layer of the clean architecture: it contains the
//! `Task` entity, its invariants, domain errors, and the repository port. It has
//! no dependency on web frameworks, databases, or serialization formats.
//!
//! Dependency rule: **nothing here depends on outer layers**. Outer layers
//! (`application`, `infrastructure`, `api`, `server`) depend on this crate.

#![forbid(unsafe_code)]

mod error;
mod repository;
mod task;

pub use error::{DomainError, RepositoryError};
pub use repository::{TaskFilter, TaskPage, TaskRepository};
pub use task::{DESCRIPTION_MAX_LEN, TITLE_MAX_LEN, Task, TaskChanges, TaskStatus};

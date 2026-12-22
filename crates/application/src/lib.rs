//! Application layer of the CRUD API template.
//!
//! Use cases live here: they orchestrate domain objects and repository ports,
//! enforce application-level rules (pagination bounds) and translate errors
//! into [`ApplicationError`]. This crate depends only on `crud-domain`, never
//! on `Axum`, `SQLx` or any presentation detail.
//!
//! Dependency rule: `application` → `domain`.

#![forbid(unsafe_code)]

mod error;
mod health;
mod task_service;

pub use error::ApplicationError;
pub use health::HealthProbe;
pub use task_service::{
    CreateTaskInput, DEFAULT_LIST_LIMIT, ListTasksInput, MAX_LIST_LIMIT, MAX_LIST_OFFSET, TaskList,
    TaskService, UpdateTaskInput,
};

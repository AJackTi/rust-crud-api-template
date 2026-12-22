//! Infrastructure layer of the CRUD API template.
//!
//! Contains adapter implementations for the ports declared by the inner layers:
//! [`sqlite_task_repository::SqliteTaskRepository`] implements
//! [`crud_domain::TaskRepository`], [`health::SqliteHealthProbe`] implements
//! [`crud_application::HealthProbe`], and [`database`] owns `SQLx` pool creation
//! plus embedded migrations. [`config`] loads environment configuration.
//!
//! Dependency rule: `infrastructure` → `application` → `domain`.

#![forbid(unsafe_code)]

pub mod config;
pub mod database;
pub mod health;
pub mod sqlite_task_repository;

pub use config::{AppConfig, ConfigError};
pub use database::{DatabaseError, connect};
pub use health::SqliteHealthProbe;
pub use sqlite_task_repository::SqliteTaskRepository;

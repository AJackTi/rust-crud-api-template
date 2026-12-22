//! Request and response DTOs for the HTTP API.

use crud_application::{
    CreateTaskInput, DEFAULT_LIST_LIMIT, ListTasksInput, TaskList, UpdateTaskInput,
};
use crud_domain::{Task, TaskStatus};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// Task status in API payloads (`todo`, `in_progress`, `done`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[expect(
    clippy::exhaustive_enums,
    reason = "mirrors the closed TaskStatus domain ontology"
)]
pub enum TaskStatusDto {
    /// Not started yet.
    Todo,
    /// Currently in progress.
    InProgress,
    /// Finished.
    Done,
}

impl From<TaskStatus> for TaskStatusDto {
    fn from(status: TaskStatus) -> Self {
        match status {
            TaskStatus::Todo => Self::Todo,
            TaskStatus::InProgress => Self::InProgress,
            TaskStatus::Done => Self::Done,
        }
    }
}

impl From<TaskStatusDto> for TaskStatus {
    fn from(status: TaskStatusDto) -> Self {
        match status {
            TaskStatusDto::Todo => Self::Todo,
            TaskStatusDto::InProgress => Self::InProgress,
            TaskStatusDto::Done => Self::Done,
        }
    }
}

/// Request body for `POST /api/v1/tasks`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, ToSchema)]
pub struct CreateTaskRequest {
    /// Task title, trimmed and validated to 1–120 characters.
    #[schema(example = "Write API documentation", min_length = 1, max_length = 120)]
    pub title: String,
    /// Optional description, up to 2000 characters.
    #[serde(default)]
    #[schema(example = "Document every endpoint and error code", max_length = 2000)]
    pub description: String,
}

impl From<CreateTaskRequest> for CreateTaskInput {
    fn from(request: CreateTaskRequest) -> Self {
        Self {
            title: request.title,
            description: request.description,
        }
    }
}

/// Request body for `PATCH /api/v1/tasks/{id}`; omitted fields stay unchanged.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, ToSchema)]
pub struct UpdateTaskRequest {
    /// New title, when it should change.
    #[serde(default)]
    #[schema(example = "Ship the template", min_length = 1, max_length = 120)]
    pub title: Option<String>,
    /// New description, when it should change.
    #[serde(default)]
    #[schema(max_length = 2000)]
    pub description: Option<String>,
    /// New status, when it should change.
    #[serde(default)]
    pub status: Option<TaskStatusDto>,
}

impl From<UpdateTaskRequest> for UpdateTaskInput {
    fn from(request: UpdateTaskRequest) -> Self {
        Self {
            title: request.title,
            description: request.description,
            status: request.status.map(TaskStatus::from),
        }
    }
}

/// Task representation returned by every task endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct TaskResponse {
    /// Unique task id.
    pub id: Uuid,
    /// Task title.
    pub title: String,
    /// Task description.
    pub description: String,
    /// Current workflow state.
    pub status: TaskStatusDto,
    /// Creation timestamp in UTC (RFC 3339).
    #[schema(example = "2026-01-02T03:04:05Z")]
    pub created_at: String,
    /// Last update timestamp in UTC (RFC 3339).
    #[schema(example = "2026-01-02T03:04:05Z")]
    pub updated_at: String,
}

fn format_timestamp(timestamp: OffsetDateTime) -> String {
    timestamp
        .format(&Rfc3339)
        .expect("UTC timestamps always format as RFC 3339")
}

impl From<Task> for TaskResponse {
    fn from(task: Task) -> Self {
        Self {
            id: task.id(),
            title: task.title().to_owned(),
            description: task.description().to_owned(),
            status: TaskStatusDto::from(task.status()),
            created_at: format_timestamp(task.created_at()),
            updated_at: format_timestamp(task.updated_at()),
        }
    }
}

/// Query parameters for `GET /api/v1/tasks`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListTasksQuery {
    /// Filter by status.
    #[serde(default)]
    pub status: Option<TaskStatusDto>,
    /// Page size, 1–100 (default 20).
    #[serde(default)]
    pub limit: Option<u32>,
    /// Number of rows to skip (default 0).
    #[serde(default)]
    pub offset: Option<u32>,
}

impl From<ListTasksQuery> for ListTasksInput {
    fn from(query: ListTasksQuery) -> Self {
        Self {
            status: query.status.map(TaskStatus::from),
            limit: query.limit.unwrap_or(DEFAULT_LIST_LIMIT),
            offset: query.offset.unwrap_or(0),
        }
    }
}

/// Paginated list of tasks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct ListTasksResponse {
    /// Tasks in the requested page, newest first.
    pub items: Vec<TaskResponse>,
    /// Total number of tasks matching the filter.
    pub total: u64,
    /// Applied page size.
    pub limit: u32,
    /// Applied offset.
    pub offset: u32,
}

impl From<TaskList> for ListTasksResponse {
    fn from(list: TaskList) -> Self {
        Self {
            items: list.items.into_iter().map(TaskResponse::from).collect(),
            total: list.total,
            limit: list.limit,
            offset: list.offset,
        }
    }
}

/// Body returned by the health endpoints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct HealthResponse {
    /// `ok` when healthy.
    pub status: String,
}

impl HealthResponse {
    /// Creates an `{"status":"ok"}` body.
    #[must_use]
    pub fn ok() -> Self {
        Self {
            status: "ok".to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_roundtrips_between_domain_and_dto() {
        for status in TaskStatus::ALL {
            let dto = TaskStatusDto::from(status);
            assert_eq!(TaskStatus::from(dto), status);
        }
    }

    #[test]
    fn status_serializes_as_snake_case() {
        assert_eq!(
            serde_json::to_string(&TaskStatusDto::InProgress).expect("serializes"),
            "\"in_progress\""
        );
        let parsed: TaskStatusDto =
            serde_json::from_str("\"done\"").expect("deserializes known status");
        assert_eq!(parsed, TaskStatusDto::Done);
        assert!(
            serde_json::from_str::<TaskStatusDto>("\"paused\"").is_err(),
            "unknown statuses are rejected"
        );
    }

    #[test]
    fn create_request_maps_to_input_with_default_description() {
        let request: CreateTaskRequest =
            serde_json::from_str(r#"{"title":"Only a title"}"#).expect("description is optional");
        assert_eq!(request.description, "");
        let input: CreateTaskInput = request.into();
        assert_eq!(input.title, "Only a title");
        assert_eq!(input.description, "");
    }

    #[test]
    fn list_query_defaults_match_application_defaults() {
        let query = ListTasksQuery::default();
        let input: ListTasksInput = query.into();
        assert_eq!(input, ListTasksInput::default());
        assert_eq!(input.limit, DEFAULT_LIST_LIMIT);
    }

    #[test]
    fn task_response_maps_every_field() {
        let timestamp =
            OffsetDateTime::from_unix_timestamp(1_767_323_045).expect("fixed timestamp is valid");
        let task = Task::new("Title", "Description", timestamp).expect("valid task");
        let response = TaskResponse::from(task.clone());
        assert_eq!(response.id, task.id());
        assert_eq!(response.title, "Title");
        assert_eq!(response.description, "Description");
        assert_eq!(response.status, TaskStatusDto::Todo);
        assert_eq!(response.created_at, "2026-01-02T03:04:05Z");
        assert_eq!(response.updated_at, "2026-01-02T03:04:05Z");
    }
}

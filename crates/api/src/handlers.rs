//! Axum handlers for tasks and health endpoints.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Html;
use utoipa::OpenApi as _;
use uuid::Uuid;

use crate::dto::{
    CreateTaskRequest, HealthResponse, ListTasksQuery, ListTasksResponse, TaskResponse,
    UpdateTaskRequest,
};
use crate::error::{ApiError, ErrorResponse};
use crate::extract::{ApiJson, ApiPath, ApiQuery};
use crate::state::AppState;

fn parse_task_id(raw: &str) -> Result<Uuid, ApiError> {
    Uuid::parse_str(raw).map_err(|_| ApiError::validation("id must be a valid UUID"))
}

/// Creates a task (`POST /api/v1/tasks`).
///
/// Returns `201 Created` with the created task, or `400` when the title or
/// description is invalid.
#[utoipa::path(
    post,
    path = "/api/v1/tasks",
    tag = "tasks",
    request_body = CreateTaskRequest,
    responses(
        (status = 201, description = "Task created", body = TaskResponse),
        (status = 400, description = "Validation error", body = ErrorResponse),
        (status = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub(crate) async fn create_task(
    State(state): State<AppState>,
    ApiJson(payload): ApiJson<CreateTaskRequest>,
) -> Result<(StatusCode, Json<TaskResponse>), ApiError> {
    let task = state.tasks().create_task(payload.into()).await?;
    Ok((StatusCode::CREATED, Json(TaskResponse::from(task))))
}

/// Lists tasks (`GET /api/v1/tasks`) with optional status filter and pagination.
///
/// Returns `200 OK` with `{items, total, limit, offset}` or `400` when the
/// query parameters are invalid.
#[utoipa::path(
    get,
    path = "/api/v1/tasks",
    tag = "tasks",
    params(ListTasksQuery),
    responses(
        (status = 200, description = "Page of tasks", body = ListTasksResponse),
        (status = 400, description = "Validation error", body = ErrorResponse),
        (status = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub(crate) async fn list_tasks(
    State(state): State<AppState>,
    ApiQuery(query): ApiQuery<ListTasksQuery>,
) -> Result<Json<ListTasksResponse>, ApiError> {
    let tasks = state.tasks().list_tasks(query.into()).await?;
    Ok(Json(ListTasksResponse::from(tasks)))
}

/// Returns a task by id (`GET /api/v1/tasks/{id}`).
///
/// Returns `200 OK`, `400` when the id is not a UUID, or `404` when no task
/// exists with that id.
#[utoipa::path(
    get,
    path = "/api/v1/tasks/{id}",
    tag = "tasks",
    params(("id" = String, Path, description = "Task id (UUID)")),
    responses(
        (status = 200, description = "Task found", body = TaskResponse),
        (status = 400, description = "Invalid id", body = ErrorResponse),
        (status = 404, description = "Task not found", body = ErrorResponse)
    )
)]
pub(crate) async fn get_task(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<String>,
) -> Result<Json<TaskResponse>, ApiError> {
    let task = state.tasks().get_task(parse_task_id(&id)?).await?;
    Ok(Json(TaskResponse::from(task)))
}

/// Applies partial changes to a task (`PATCH /api/v1/tasks/{id}`).
///
/// Omitted fields stay unchanged. Returns `200 OK` with the updated task,
/// `400` on invalid input or `404` when the task does not exist.
#[utoipa::path(
    patch,
    path = "/api/v1/tasks/{id}",
    tag = "tasks",
    params(("id" = String, Path, description = "Task id (UUID)")),
    request_body = UpdateTaskRequest,
    responses(
        (status = 200, description = "Task updated", body = TaskResponse),
        (status = 400, description = "Validation error", body = ErrorResponse),
        (status = 404, description = "Task not found", body = ErrorResponse),
        (status = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub(crate) async fn update_task(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<String>,
    ApiJson(payload): ApiJson<UpdateTaskRequest>,
) -> Result<Json<TaskResponse>, ApiError> {
    let task = state
        .tasks()
        .update_task(parse_task_id(&id)?, payload.into())
        .await?;
    Ok(Json(TaskResponse::from(task)))
}

/// Deletes a task (`DELETE /api/v1/tasks/{id}`).
///
/// Returns `204 No Content`, `400` when the id is not a UUID or `404` when the
/// task does not exist.
#[utoipa::path(
    delete,
    path = "/api/v1/tasks/{id}",
    tag = "tasks",
    params(("id" = String, Path, description = "Task id (UUID)")),
    responses(
        (status = 204, description = "Task deleted"),
        (status = 400, description = "Invalid id", body = ErrorResponse),
        (status = 404, description = "Task not found", body = ErrorResponse)
    )
)]
pub(crate) async fn delete_task(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<String>,
) -> Result<StatusCode, ApiError> {
    state.tasks().delete_task(parse_task_id(&id)?).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Liveness probe (`GET /health/live`); always returns `200 {"status":"ok"}`.
#[utoipa::path(
    get,
    path = "/health/live",
    tag = "health",
    responses((status = 200, description = "Service is alive", body = HealthResponse))
)]
pub(crate) async fn health_live() -> Json<HealthResponse> {
    Json(HealthResponse::ok())
}

/// Readiness probe (`GET /health/ready`); returns `200` when the database
/// answers, or `503` with a JSON error envelope when it does not.
#[utoipa::path(
    get,
    path = "/health/ready",
    tag = "health",
    responses(
        (status = 200, description = "Dependencies are ready", body = HealthResponse),
        (status = 503, description = "Dependency unavailable", body = ErrorResponse)
    )
)]
pub(crate) async fn health_ready(
    State(state): State<AppState>,
) -> Result<Json<HealthResponse>, ApiError> {
    match state.health().ping().await {
        Ok(()) => Ok(Json(HealthResponse::ok())),
        Err(error) => {
            tracing::warn!(error = %error, "readiness probe failed");
            Err(ApiError::service_unavailable("database is unavailable"))
        }
    }
}

/// Swagger UI page (`GET /swagger-ui`) that renders the `OpenAPI` document.
///
/// The page loads the Swagger UI assets from the unpkg CDN, so the binary stays
/// small and no build-time download or vulnerable archive extraction is needed.
pub(crate) async fn swagger_ui() -> Html<&'static str> {
    Html(SWAGGER_UI_HTML)
}

/// Serves the generated `OpenAPI` document (`GET /api-docs/openapi.json`).
pub(crate) async fn openapi_json() -> Json<utoipa::openapi::OpenApi> {
    Json(crate::openapi::ApiDoc::openapi())
}

const SWAGGER_UI_HTML: &str = r##"<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>CRUD API Template - Swagger UI</title>
    <link rel="stylesheet" href="https://unpkg.com/swagger-ui-dist@5/swagger-ui.css" />
  </head>
  <body>
    <div id="swagger-ui"></div>
    <script src="https://unpkg.com/swagger-ui-dist@5/swagger-ui-bundle.js" crossorigin></script>
    <script>
      window.onload = () => {
        window.ui = SwaggerUIBundle({
          url: "/api-docs/openapi.json",
          dom_id: "#swagger-ui",
          deepLinking: true,
        });
      };
    </script>
  </body>
</html>
"##;

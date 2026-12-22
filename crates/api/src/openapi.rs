//! `OpenAPI` document served at `/api-docs/openapi.json` and Swagger UI.

use utoipa::OpenApi;

use crate::dto::{
    CreateTaskRequest, HealthResponse, ListTasksResponse, TaskResponse, TaskStatusDto,
    UpdateTaskRequest,
};
use crate::error::{ErrorBody, ErrorResponse};

/// `OpenAPI` description of every endpoint, schema and error envelope.
#[derive(Debug, OpenApi)]
#[openapi(
    info(
        title = "CRUD API Template",
        version = "0.1.0",
        description = "Clean-architecture CRUD API template built with Axum, SQLx and SQLite."
    ),
    paths(
        crate::handlers::create_task,
        crate::handlers::list_tasks,
        crate::handlers::get_task,
        crate::handlers::update_task,
        crate::handlers::delete_task,
        crate::handlers::health_live,
        crate::handlers::health_ready
    ),
    components(schemas(
        CreateTaskRequest,
        UpdateTaskRequest,
        TaskResponse,
        TaskStatusDto,
        ListTasksResponse,
        HealthResponse,
        ErrorResponse,
        ErrorBody
    ))
)]
pub struct ApiDoc;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openapi_document_contains_every_route_and_schema() {
        let document = ApiDoc::openapi();
        let json = document
            .to_json()
            .expect("OpenAPI document serializes to JSON");
        for path in [
            "/api/v1/tasks",
            "/api/v1/tasks/{id}",
            "/health/live",
            "/health/ready",
        ] {
            assert!(json.contains(path), "OpenAPI must document {path}");
        }
        for schema in [
            "CreateTaskRequest",
            "UpdateTaskRequest",
            "TaskResponse",
            "ListTasksResponse",
            "ErrorResponse",
        ] {
            assert!(
                json.contains(schema),
                "OpenAPI must include schema {schema}"
            );
        }
    }
}

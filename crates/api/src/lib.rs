//! Presentation layer of the CRUD API template.
//!
//! Owns everything HTTP-facing: `Axum` routers, request/response DTOs, the JSON
//! error envelope, request-id propagation, `OpenAPI` metadata and Swagger UI.
//! Handlers translate HTTP input into application use-case calls and map
//! [`crud_application::ApplicationError`] to HTTP status codes.
//!
//! Dependency rule: `api` → `application` → `domain`.

#![forbid(unsafe_code)]

pub mod dto;
pub mod error;
pub mod extract;
mod handlers;
pub mod openapi;
mod state;

pub use state::AppState;

use axum::Router;
use axum::routing::get;
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::trace::TraceLayer;

/// Builds the HTTP application: REST routes, health endpoints, `OpenAPI` JSON and
/// Swagger UI, wrapped with request-id propagation and tracing.
pub fn app(state: AppState) -> Router {
    let routes = Router::new()
        .route(
            "/api/v1/tasks",
            get(handlers::list_tasks).post(handlers::create_task),
        )
        .route(
            "/api/v1/tasks/{id}",
            get(handlers::get_task)
                .patch(handlers::update_task)
                .delete(handlers::delete_task),
        )
        .route("/health/live", get(handlers::health_live))
        .route("/health/ready", get(handlers::health_ready))
        .route("/api-docs/openapi.json", get(handlers::openapi_json))
        .route("/swagger-ui", get(handlers::swagger_ui));

    Router::new()
        .merge(routes)
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

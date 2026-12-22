//! End-to-end HTTP tests against the full stack (Axum + use cases + SQLite).

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use crud_api::AppState;
use crud_application::{HealthProbe, TaskService};
use crud_domain::{RepositoryError, Task, TaskFilter, TaskPage, TaskRepository};
use http_body_util::BodyExt as _;
use serde_json::{Value, json};
use tower::ServiceExt as _;
use uuid::Uuid;

async fn test_app() -> Router {
    crud_server::build_app("sqlite::memory:")
        .await
        .expect("in-memory app builds")
}

async fn send(app: &Router, request: Request<Body>) -> (StatusCode, HeaderMap, Value) {
    let response = app
        .clone()
        .oneshot(request)
        .await
        .expect("request is routed");
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("response body collects")
        .to_bytes();
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()))
    };
    (status, headers, body)
}

fn json_request(method: Method, uri: &str, body: Option<Value>) -> Request<Body> {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::ACCEPT, "application/json");
    let body = match body {
        Some(value) => {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
            Body::from(value.to_string())
        }
        None => Body::empty(),
    };
    builder.body(body).expect("request builds")
}

async fn create_task(app: &Router, title: &str) -> Value {
    let (status, _, body) = send(
        app,
        json_request(
            Method::POST,
            "/api/v1/tasks",
            Some(json!({"title": title, "description": "details"})),
        ),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::CREATED,
        "create must return 201: {body}"
    );
    body
}

#[tokio::test]
async fn full_crud_lifecycle() {
    let app = test_app().await;

    // Create
    let created = create_task(&app, "  Write tests  ").await;
    assert_eq!(created["title"], "Write tests", "title is trimmed");
    assert_eq!(created["description"], "details");
    assert_eq!(created["status"], "todo");
    let id = created["id"].as_str().expect("id is a string").to_owned();
    Uuid::parse_str(&id).expect("id is a UUID");

    // Read one
    let (status, headers, fetched) = send(
        &app,
        json_request(Method::GET, &format!("/api/v1/tasks/{id}"), None),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched["id"], id);
    assert!(
        headers.contains_key("x-request-id"),
        "responses carry a request id"
    );

    // Partial update
    let (status, _, updated) = send(
        &app,
        json_request(
            Method::PATCH,
            &format!("/api/v1/tasks/{id}"),
            Some(json!({"status": "in_progress"})),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["status"], "in_progress");
    assert_eq!(
        updated["title"], "Write tests",
        "omitted fields stay unchanged"
    );

    // List with filter and pagination
    let (status, _, listed) = send(
        &app,
        json_request(
            Method::GET,
            "/api/v1/tasks?status=in_progress&limit=10&offset=0",
            None,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(listed["total"], 1);
    assert_eq!(listed["items"].as_array().expect("items array").len(), 1);
    assert_eq!(listed["limit"], 10);
    assert_eq!(listed["offset"], 0);

    // Delete
    let (status, _, body) = send(
        &app,
        json_request(Method::DELETE, &format!("/api/v1/tasks/{id}"), None),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(body, Value::Null);

    // Deleted task is gone
    let (status, _, missing) = send(
        &app,
        json_request(Method::GET, &format!("/api/v1/tasks/{id}"), None),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(missing["error"]["code"], "not_found");
    assert_eq!(missing["error"]["message"], "task not found");

    let (status, _, _) = send(
        &app,
        json_request(Method::DELETE, &format!("/api/v1/tasks/{id}"), None),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "deleting twice returns 404");
}

#[tokio::test]
async fn validation_errors_use_the_json_envelope() {
    let app = test_app().await;

    let (status, _, body) = send(
        &app,
        json_request(Method::POST, "/api/v1/tasks", Some(json!({"title": "   "}))),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "validation_error");
    assert!(
        body["error"]["message"]
            .as_str()
            .expect("message string")
            .contains("title")
    );

    let too_long = "x".repeat(121);
    let (status, _, body) = send(
        &app,
        json_request(
            Method::POST,
            "/api/v1/tasks",
            Some(json!({"title": too_long})),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "validation_error");

    // Malformed JSON body -> JSON envelope, not plain text.
    let malformed = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/tasks")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("{not json"))
        .expect("request builds");
    let (status, _, body) = send(&app, malformed).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "validation_error");

    // Invalid UUID path parameter.
    let (status, _, body) = send(
        &app,
        json_request(Method::GET, "/api/v1/tasks/not-a-uuid", None),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "validation_error");

    // Unknown status filter.
    let (status, _, body) = send(
        &app,
        json_request(Method::GET, "/api/v1/tasks?status=paused", None),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "validation_error");

    // Out-of-range pagination.
    for query in ["limit=0", "limit=101", "offset=1000001", "limit=abc"] {
        let (status, _, body) = send(
            &app,
            json_request(Method::GET, &format!("/api/v1/tasks?{query}"), None),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "query {query} must fail");
        assert_eq!(body["error"]["code"], "validation_error");
    }

    // Patching a missing task returns 404.
    let missing = Uuid::new_v4();
    let (status, _, body) = send(
        &app,
        json_request(
            Method::PATCH,
            &format!("/api/v1/tasks/{missing}"),
            Some(json!({"title": "new"})),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], "not_found");
}

#[tokio::test]
async fn list_returns_newest_first_with_total_and_pagination() {
    let app = test_app().await;
    let first = create_task(&app, "first").await;
    tokio::time::sleep(Duration::from_millis(5)).await;
    let second = create_task(&app, "second").await;
    tokio::time::sleep(Duration::from_millis(5)).await;
    let _third = create_task(&app, "third").await;

    let (status, _, page) = send(
        &app,
        json_request(Method::GET, "/api/v1/tasks?limit=2&offset=1", None),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page["total"], 3);
    assert_eq!(page["limit"], 2);
    assert_eq!(page["offset"], 1);
    let items = page["items"].as_array().expect("items array");
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["id"], second["id"], "second newest comes first");
    assert_eq!(items[1]["id"], first["id"], "oldest visible item is second");

    let (status, _, defaults) = send(&app, json_request(Method::GET, "/api/v1/tasks", None)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(defaults["limit"], 20, "default page size is 20");
    assert_eq!(defaults["offset"], 0);
}

#[tokio::test]
async fn health_and_documentation_endpoints_work() {
    let app = test_app().await;

    for path in ["/health/live", "/health/ready"] {
        let (status, _, body) = send(&app, json_request(Method::GET, path, None)).await;
        assert_eq!(status, StatusCode::OK, "{path} must be healthy");
        assert_eq!(body["status"], "ok");
    }

    let (status, _, document) = send(
        &app,
        json_request(Method::GET, "/api-docs/openapi.json", None),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let document_text = document.to_string();
    assert!(document_text.contains("/api/v1/tasks"));
    assert!(document_text.contains("CreateTaskRequest"));
    assert!(
        document
            .get("paths")
            .and_then(|paths| paths.get("/api/v1/tasks/{id}"))
            .is_some(),
        "OpenAPI must document the item route"
    );

    let response = app
        .clone()
        .oneshot(json_request(Method::GET, "/swagger-ui", None))
        .await
        .expect("swagger route is served");
    let status = response.status();
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("swagger body collects")
        .to_bytes();
    let html = String::from_utf8_lossy(&bytes);
    assert!(
        status.is_success() || status.is_redirection(),
        "swagger UI must be reachable, got {status} ({content_type})"
    );
    assert!(
        html.contains("SwaggerUIBundle") && html.contains("/api-docs/openapi.json"),
        "swagger UI must return HTML wired to the OpenAPI document"
    );
}

#[tokio::test]
async fn request_ids_are_propagated_and_generated() {
    let app = test_app().await;

    let request = Request::builder()
        .method(Method::GET)
        .uri("/health/live")
        .header("x-request-id", "client-request-id")
        .body(Body::empty())
        .expect("request builds");
    let (status, headers, _) = send(&app, request).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers
            .get("x-request-id")
            .and_then(|value| value.to_str().ok()),
        Some("client-request-id"),
        "client request ids are echoed"
    );

    let (status, headers, _) = send(
        &app,
        json_request(
            Method::GET,
            &format!("/api/v1/tasks/{}", Uuid::new_v4()),
            None,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(
        headers
            .get("x-request-id")
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| !value.is_empty()),
        "error responses still carry a generated request id"
    );
}

#[derive(Debug)]
struct FailingRepository;

#[async_trait]
impl TaskRepository for FailingRepository {
    async fn create(&self, _task: &Task) -> Result<(), RepositoryError> {
        Err(RepositoryError::Unexpected("disk on fire".to_owned()))
    }

    async fn find_by_id(&self, _id: Uuid) -> Result<Option<Task>, RepositoryError> {
        Err(RepositoryError::Unexpected("disk on fire".to_owned()))
    }

    async fn update(&self, _task: &Task) -> Result<(), RepositoryError> {
        Err(RepositoryError::Unexpected("disk on fire".to_owned()))
    }

    async fn delete(&self, _id: Uuid) -> Result<bool, RepositoryError> {
        Err(RepositoryError::Unexpected("disk on fire".to_owned()))
    }

    async fn list(&self, _filter: &TaskFilter) -> Result<TaskPage, RepositoryError> {
        Err(RepositoryError::Unexpected("disk on fire".to_owned()))
    }
}

#[derive(Debug)]
struct UnhealthyProbe;

#[async_trait]
impl HealthProbe for UnhealthyProbe {
    async fn ping(&self) -> Result<(), String> {
        Err("database unreachable".to_owned())
    }
}

#[tokio::test]
async fn infrastructure_failures_return_safe_errors() {
    let state = AppState::new(
        Arc::new(TaskService::new(Arc::new(FailingRepository))),
        Arc::new(UnhealthyProbe),
    );
    let app = crud_api::app(state);

    let (status, _, body) = send(
        &app,
        json_request(
            Method::POST,
            "/api/v1/tasks",
            Some(json!({"title": "task"})),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(body["error"]["code"], "internal_error");
    assert_eq!(
        body["error"]["message"], "internal server error",
        "internal details must not leak to clients"
    );
    assert!(
        !body.to_string().contains("disk on fire"),
        "repository details must stay in logs"
    );

    let (status, _, body) = send(&app, json_request(Method::GET, "/health/ready", None)).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["error"]["code"], "service_unavailable");
}

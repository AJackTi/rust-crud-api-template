# Architecture

This document explains how the template applies Clean Architecture to a CRUD HTTP API,
how a request travels through the layers and how to extend it safely.

## 1. Layers and the dependency rule

```
┌──────────────────────────────────────────────────────────────┐
│ crud-server  (composition root + binary + HTTP tests)        │
└──────────────┬───────────────────────┬───────────────────────┘
               ▼                       ▼
┌────────────────────────┐   ┌─────────────────────────────────┐
│ crud-api               │   │ crud-infrastructure             │
│ Axum routes/handlers   │   │ SQLx repository, config, probe  │
│ DTOs, error envelope   │   │ migrations, SQLite pool          │
└───────────┬────────────┘   └───────────────┬─────────────────┘
            ▼                                ▼
┌──────────────────────────────────────────────────────────────┐
│ crud-application  use cases, inputs, ports, AppError        │
└──────────────────────────────┬───────────────────────────────┘
                               ▼
┌──────────────────────────────────────────────────────────────┐
│ crud-domain  Task entity, invariants, repository trait      │
│ (uuid, time, thiserror, async-trait only)                    │
└──────────────────────────────────────────────────────────────┘
```

| Crate | Knows about | Must not know about |
|---|---|---|
| `crud-domain` | `Task`, `TaskStatus`, `TaskChanges`, `TaskFilter`, `TaskPage`, `DomainError`, `RepositoryError`, `TaskRepository` trait | Axum, SQLx, serde, config, HTTP |
| `crud-application` | use cases (`TaskService`), input structs, `ApplicationError`, `HealthProbe` port | Axum, SQLx, HTTP types |
| `crud-infrastructure` | `SqliteTaskRepository`, migrations, `AppConfig`, `SqliteHealthProbe` | Axum, handlers |
| `crud-api` | Axum router/handlers, DTOs (serde + utoipa), `ApiError`, extractors, OpenAPI | SQLx, SQLite, config |
| `crud-server` | wiring everything, listener, graceful shutdown | business rules |

The rule is enforced by Cargo: inner crates do not list outer crates as dependencies, so an
illegal import is a compile error, not a review comment.

## 2. Request flow

Take `POST /api/v1/tasks`:

1. `crud-api::app` matches the route. Middleware layers attach/propagate `x-request-id`
   and trace the request.
2. `handlers::create_task` extracts `AppState` and deserializes `CreateTaskRequest` via
   `ApiJson`, which converts any JSON rejection into the `{"error":{...}}` envelope.
3. The handler calls `TaskService::create_task`, mapping the DTO to `CreateTaskInput`.
4. `Task::new` trims and validates title/description, assigns a UUIDv4 and `todo` status.
5. `SqliteTaskRepository::create` inserts the row through SQLx.
6. The handler maps the entity to `TaskResponse` and returns `201 Created`.
7. Any `ApplicationError` is converted by `ApiError` into the matching status/code.

### Error mapping

| Source | `ApplicationError` | `ApiError` HTTP | `error.code` | Message shown |
|---|---|---|---|---|
| `DomainError::Validation` / list bounds | `Validation` | `400` | `validation_error` | original validation message |
| missing row / delete false | `NotFound` | `404` | `not_found` | `task not found` |
| extractor rejection (JSON, query, path) | — | `400` | `validation_error` | rejection description |
| `RepositoryError::Unexpected` | `Internal` | `500` | `internal_error` | `internal server error` (details logged) |
| health probe failure | — | `503` | `service_unavailable` | `database is unavailable` |

`ErrorResponse { error: ErrorBody { code, message } }` is shared by every failing
endpoint, including Axum extractor rejections (`ApiJson`, `ApiQuery`, `ApiPath`).

## 3. Domain model

`Task` is an aggregate with private fields and invariant-preserving methods:

- `Task::new(title, description, now)` — trims inputs, enforces title `1..=120` chars and
  description `<= 2000` chars, starts in `TaskStatus::Todo`.
- `Task::update(changes, now)` — validates every provided field first, then applies all
  changes atomically; `updated_at` moves only when at least one field was supplied.
- `Task::rehydrate(...)` — rebuilds a persisted task without re-validation; used by the
  repository adapter only.

`TaskStatus` is a closed three-state workflow (`todo`, `in_progress`, `done`) with stable
string representations used by both the database and the API.

## 4. Persistence

- `migrations/0001_create_tasks.sql` creates the `tasks` table (UUID text primary key,
  RFC 3339 timestamps as text, status check constraint) and indexes for status and
  newest-first listing.
- `sqlx::migrate!("../../migrations")` embeds migrations in the binary — no CLI needed.
- All SQL uses runtime `sqlx::query` / `query_as` (no compile-time `DATABASE_URL`), so
  `cargo test` and `cargo build` work offline from any clean checkout.
- `DATABASE_URL=sqlite::memory:` is supported for tests; the pool uses one connection for
  memory databases and five for files.
- `AppConfig` validates `PORT` (1–65535) and requires `DATABASE_URL` to start with
  `sqlite:`.

### Swapping to PostgreSQL

1. Add the `postgres` feature to `sqlx` and a `PostgresTaskRepository` implementing the
   same `crud_domain::TaskRepository` trait (the trait is database-agnostic).
2. Replace `connect` / `SqliteHealthProbe` in `crud-server::build_state` with the Postgres
   pool and probe. `crud-api` and `crud-application` do not change.
3. Add Postgres migrations and adapt placeholders (`$1` instead of `?`).

## 5. API layer

- `AppState` holds `Arc<TaskService>` and `Arc<dyn HealthProbe>`; tests inject fakes.
- `ApiJson<T>`, `ApiQuery<T>`, `ApiPath<T>` wrap Axum extractors so malformed input still
  produces the JSON error envelope.
- `openapi::ApiDoc` derives the OpenAPI document from handler annotations and DTO schemas;
  Swagger UI is served at `/swagger-ui` (HTML loading the Swagger UI assets from the unpkg
  CDN) and the document at `/api-docs/openapi.json` (served dynamically, no build-time
  archive extraction).
- Layers: `SetRequestIdLayer` (generate when absent), `PropagateRequestIdLayer` (echo
  into the response), `TraceLayer` (`tracing` spans for every request).

## 6. Testing strategy

| Level | Location | Fake/real infrastructure |
|---|---|---|
| Domain unit tests | `crates/domain/src/task.rs` | pure, fixed timestamps |
| Use-case tests | `crates/application/src/task_service.rs` | in-memory `TaskRepository` + failing repository |
| Repository tests | `crates/infrastructure/src/sqlite_task_repository.rs`, `database.rs` | real SQLite in memory + migrations |
| Config tests | `crates/infrastructure/src/config.rs` | closure-based lookup |
| API unit tests | `crates/api/src/{dto,error,openapi}.rs` | serde round-trips, mapping, OpenAPI coverage |
| End-to-end HTTP tests | `crates/server/tests/crud_api.rs` | `tower::ServiceExt::oneshot` + full stack on SQLite in memory |
| Smoke test | `scripts/smoke-test.sh` | real binary on an ephemeral port + `curl` |

Run everything with `make check`.

## 7. Adding a new resource

1. **Domain**: add `crates/domain/src/<resource>.rs` with the entity, value objects,
   validation and repository trait (or extend `TaskRepository` only if it truly belongs to
   the same aggregate).
2. **Application**: add a service with input structs and error mapping reusing
   `ApplicationError`.
3. **Infrastructure**: add a SQLx repository implementing the domain port, a migration in
   `migrations/`, and wire it in `crud-server`.
4. **API**: add DTOs (serde + `ToSchema`), handlers annotated with `#[utoipa::path]`,
   routes in `crates/api/src/lib.rs`, and register schemas/paths in
   `crates/api/src/openapi.rs`.
5. **Tests**: domain/unit tests, use-case tests with an in-memory repository, HTTP tests
   in `crates/server/tests/`, and extend `scripts/smoke-test.sh`.

## 8. Dependency and security notes

- `cargo deny check` is enforced in CI. The only documented advisory exception in
  `deny.toml` is `RUSTSEC-2026-0459` (`libsqlite3-sys 0.30.x` bundled with sqlx 0.8):
  sqlx 0.9 requires Rust 1.94 (above this template's MSRV 1.88), and the issue only
  affects processes that open SQLite files writable by an untrusted party. Keep database
  files operator-controlled and revisit the exception when upgrading sqlx.
- Timestamps use the maintained `time` crate (MSRV 1.88 for the patched 0.3.47+ release).
- Swagger UI assets come from the unpkg CDN; for air-gapped deployments vendor
  `swagger-ui-dist` and serve it from your own static route.

## 9. Configuration

| Variable | Default | Notes |
|---|---|---|
| `HOST` | `127.0.0.1` | bind address |
| `PORT` | `3000` | must be `1..=65535` |
| `DATABASE_URL` | `sqlite://tasks.db?mode=rwc` | must start with `sqlite:`; `sqlite::memory:` works |
| `RUST_LOG` | `info` | `tracing_subscriber::EnvFilter` directives |

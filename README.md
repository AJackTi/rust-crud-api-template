![Rust Clean Architecture CRUD API Template banner](assets/banner.svg)

# Rust Clean Architecture CRUD API Template

![Rust 1.88+](https://img.shields.io/badge/rust-1.88%2B-orange?logo=rust&logoColor=white)
![License MIT](https://img.shields.io/badge/license-MIT-blue.svg)
![Axum 0.8](https://img.shields.io/badge/Axum-0.8-blue)
![SQLx 0.8](https://img.shields.io/badge/SQLx-0.8%20%2B%20SQLite-003B57)
![OpenAPI](https://img.shields.io/badge/OpenAPI-Swagger%20UI-85EA2D)
![PRs welcome](https://img.shields.io/badge/PRs-welcome-brightgreen.svg)
[![CI](https://github.com/AJackTi/rust-crud-api-template/actions/workflows/ci.yml/badge.svg)](https://github.com/AJackTi/rust-crud-api-template/actions/workflows/ci.yml)
[![Docs](https://img.shields.io/badge/docs-rustdoc-blue)](https://ajackti.github.io/rust-crud-api-template/)

A production-ready **Clean Architecture CRUD API** template in Rust — five small crates
with a one-way dependency rule, a complete validated `Task` resource (create, read,
update, delete, filter, paginate), JSON error envelope, request-id propagation, OpenAPI +
Swagger UI, SQLx migrations on SQLite (zero external services to start), and layered tests
from pure domain unit tests up to end-to-end HTTP tests.

**Use this template** with GitHub's *Use this template* button, then rename everything in
one command:

```bash
./scripts/fill-template.sh my-service
```

## Features

- **Clean Architecture enforced by Cargo** — `domain`, `application`, `infrastructure`,
  `api`, `server` crates. Inner layers never depend on outer ones; the domain crate has
  no web/DB/serialization dependencies.
- **Full CRUD for the `Task` aggregate** — `POST`, `GET` one, `GET` list with `status`
  filter + `limit`/`offset` pagination, `PATCH` partial update, `DELETE`.
- **Domain invariants** — trimmed non-empty title ≤ 120 chars, description ≤ 2000 chars,
  closed `TaskStatus` workflow (`todo` → `in_progress` → `done`), atomic validated updates.
- **Consistent JSON error envelope** — every handler, JSON, query and path rejection
  returns `{"error":{"code","message"}}`; internal details are logged, never leaked.
- **Production plumbing** — `x-request-id` propagation/generation, `tracing` HTTP
  tracing, liveness (`/health/live`) and readiness (`/health/ready` pings the database).
- **OpenAPI + Swagger UI** — generated from handlers/DTOs with `utoipa`, served at
  `/api-docs/openapi.json` and `/swagger-ui`.
- **SQLx + SQLite with embedded migrations** — `sqlite::memory:` for tests, file URL for
  runtime; swap in PostgreSQL by implementing the same repository port.
- **Layered test suite** — domain unit tests, use-case tests with an in-memory repository,
  repository tests against in-memory SQLite, API unit tests, and end-to-end HTTP tests;
  plus `scripts/smoke-test.sh` against a real running server.
- **Strict tooling** — edition 2024, MSRV 1.88, pedantic clippy as errors, rustfmt,
  `-D warnings` docs, `cargo-deny`, `typos`, CI + Dependabot.

## Architecture

```mermaid
flowchart LR
    subgraph Outer["Outer layers"]
        S["crud-server<br/>composition root"]
        A["crud-api<br/>Axum routes · DTOs · error envelope"]
        I["crud-infrastructure<br/>SQLx repository · config · health probe"]
    end
    subgraph Inner["Inner layers"]
        AP["crud-application<br/>use cases · ports"]
        D["crud-domain<br/>Task entity · invariants · repository trait"]
    end
    S --> A & I & AP & D
    A --> AP
    I --> AP & D
    AP --> D
```

**Dependency rule:** source-code dependencies point inwards only
(`server → api → application → domain`, `server → infrastructure → application → domain`).
The domain knows nothing about Axum, SQLx, JSON or configuration.

See [docs/architecture.md](docs/architecture.md) for the request flow, layer-by-layer
responsibilities, error mapping table and extension guide.

### Request flow

```
HTTP request
  → Axum router (request-id + tracing layers)
  → crud-api handler + extractors + DTO validation
  → crud-application TaskService (use case)
  → crud-domain Task entity invariants + TaskRepository port
  → crud-infrastructure SqliteTaskRepository (SQLx) → SQLite
  ← DTO ← ApiError JSON envelope
```

## Project layout

```
crates/
  domain/           Task, TaskStatus, TaskChanges, DomainError, TaskRepository port
  application/      TaskService use cases, inputs, ApplicationError, HealthProbe port
  infrastructure/   SqliteTaskRepository, migrations, AppConfig, SqliteHealthProbe
  api/              Axum router, handlers, DTOs, ApiJson/ApiQuery/ApiPath, OpenAPI
  server/           composition root (lib + binary) and end-to-end HTTP tests
migrations/         0001_create_tasks.sql (embedded with sqlx::migrate!)
scripts/            smoke-test.sh, fill-template.sh
docs/               architecture.md, publishing.md
```

## Quick start

Requirements: Rust 1.88+ (`rustup` recommended). No Docker or external database needed.

```bash
cargo run -p crud-server
# 2026-.. INFO crud_server: CRUD API listening address=127.0.0.1:3000 (docs at /swagger-ui)
```

Defaults: `HOST=127.0.0.1`, `PORT=3000`, `DATABASE_URL=sqlite://tasks.db?mode=rwc`
(a file `tasks.db` is created in the working directory). Override with environment
variables:

```bash
HOST=0.0.0.0 PORT=8080 DATABASE_URL='sqlite://data/tasks.db' cargo run -p crud-server
```

Open Swagger UI at <http://127.0.0.1:3000/swagger-ui>.

### API examples

```bash
# Create (201)
curl -s -X POST http://127.0.0.1:3000/api/v1/tasks \
  -H 'content-type: application/json' \
  -d '{"title":"Write API docs","description":"Document every endpoint"}'

# Get one (200) / list with filter + pagination (200)
curl -s http://127.0.0.1:3000/api/v1/tasks/<id>
curl -s 'http://127.0.0.1:3000/api/v1/tasks?status=todo&limit=20&offset=0'

# Partial update (200) — omitted fields stay unchanged
curl -s -X PATCH http://127.0.0.1:3000/api/v1/tasks/<id> \
  -H 'content-type: application/json' -d '{"status":"in_progress"}'

# Delete (204) / health checks (200)
curl -s -o /dev/null -w '%{http_code}\n' -X DELETE http://127.0.0.1:3000/api/v1/tasks/<id>
curl -s http://127.0.0.1:3000/health/live
curl -s http://127.0.0.1:3000/health/ready
```

| Method | Path | Success | Errors |
|---|---|---|---|
| `POST` | `/api/v1/tasks` | `201` task | `400` validation |
| `GET` | `/api/v1/tasks` | `200` `{items,total,limit,offset}` | `400` query validation |
| `GET` | `/api/v1/tasks/{id}` | `200` task | `400` bad UUID, `404` not found |
| `PATCH` | `/api/v1/tasks/{id}` | `200` updated task | `400` validation, `404` not found |
| `DELETE` | `/api/v1/tasks/{id}` | `204` | `400` bad UUID, `404` not found |
| `GET` | `/health/live` | `200 {"status":"ok"}` | — |
| `GET` | `/health/ready` | `200 {"status":"ok"}` | `503` dependency down |
| `GET` | `/api-docs/openapi.json` | `200` OpenAPI 3 document | — |
| `GET` | `/swagger-ui` | Swagger UI | — |

Error envelope (every failing request):

```json
{ "error": { "code": "validation_error", "message": "title must not be empty" } }
```

Codes: `validation_error` (400), `not_found` (404), `service_unavailable` (503),
`internal_error` (500 — details are logged only). Every response carries an
`x-request-id` header (the incoming one is echoed, otherwise a UUID is generated).

## Testing and checks

```bash
cargo test --workspace --all-features   # domain, use cases, repository, API and HTTP tests
make check                              # fmt-check + clippy + test + doc + smoke
make audit                              # cargo deny check + typos (optional tools)
bash scripts/smoke-test.sh              # builds, starts the server, runs CRUD over real HTTP
```

The test suite covers:

| Layer | What is verified |
|---|---|
| `crud-domain` | `Task::new` trimming/limits, atomic `Task::update`, `TaskStatus` round-trip |
| `crud-application` | CRUD lifecycle, not-found mapping, pagination bounds, filter/pagination, repository failure mapping |
| `crud-infrastructure` | config defaults/overrides/validation, migrations, SQLite CRUD round-trip, ordering/filter/pagination, missing-row errors |
| `crud-api` | application-error → HTTP mapping, DTO/status conversions, OpenAPI route/schema coverage |
| `crud-server` (HTTP) | full CRUD lifecycle over `tower::ServiceExt::oneshot`, JSON envelope for malformed JSON/UUID/query, newest-first pagination, health + OpenAPI + Swagger, request-id propagation, 500/503 safe errors |

## Make it your own

```bash
./scripts/fill-template.sh my-service [my-repo-name]
```

The script rewrites crate names (`crud-*` → `<name>-*`), identifiers (`crud_*` →
`<name>_*`), the repository URL and runs `cargo fmt` + `cargo test`. Then:

1. Rename the `Task` aggregate (see "Adding a new resource" in
   [docs/architecture.md](docs/architecture.md)) or replace its fields.
2. Update `README.md`, `CHANGELOG.md`, `LICENSE`, `.github/` links and the database
   migration.
3. Run `make check`.

## Documentation

- Hosted API docs (rustdoc): <https://ajackti.github.io/rust-crud-api-template/>
- [docs/architecture.md](docs/architecture.md) — layers, dependency rule, request flow,
  error handling, database, testing strategy, extending the template.
- [docs/publishing.md](docs/publishing.md) — checklist to publish and promote the repo.

## Prior art

The layout follows ideas proven by popular Rust templates such as
[`sukjaelee/clean_axum_demo`](https://github.com/sukjaelee/clean_axum_demo) (vertical
clean-architecture slices with Axum/SQLx/utoipa),
[`rust10x/rust-web-app`](https://github.com/rust10x/rust-web-app) (workspace separation of
domain, service and web concerns) and
[`ndelvalle/rustapi`](https://github.com/ndelvalle/rustapi) / `robatipoor/rustfulapi`
(request tracing, consistent errors, tests). This template uses a compile-time-enforced
five-crate dependency rule, SQLite by default so it runs with zero setup, and exhaustive
HTTP tests including the error envelope.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) and
[SECURITY.md](SECURITY.md). Release history lives in [CHANGELOG.md](CHANGELOG.md).

## License

MIT — see [LICENSE](LICENSE).

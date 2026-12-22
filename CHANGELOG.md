# Changelog

All notable changes to this template are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project adheres to
[Semantic Versioning](https://semver.org/).

## [0.1.0] - 2026-12-23

### Added

- Five-crate Clean Architecture workspace: `crud-domain`, `crud-application`,
  `crud-infrastructure`, `crud-api`, `crud-server` (compile-time dependency rule).
- `Task` aggregate with validated creation, atomic partial updates and a closed
  `TaskStatus` workflow (`todo`, `in_progress`, `done`).
- REST CRUD API under `/api/v1/tasks`: create, get by id, list with status filter and
  `limit`/`offset` pagination, patch, delete.
- Consistent JSON error envelope for domain errors and Axum extractor rejections
  (`ApiJson`, `ApiQuery`, `ApiPath`), request-id propagation/generation, `tracing`.
- Liveness and readiness endpoints (`/health/live`, `/health/ready` with SQLite ping).
- SQLx SQLite repository with embedded migrations (`sqlx::migrate!`), in-memory support
  for tests, and validated environment configuration (`HOST`, `PORT`, `DATABASE_URL`).
- OpenAPI 3 document generated with `utoipa` (`/api-docs/openapi.json`) and a Swagger UI
  page (`/swagger-ui`) loading assets from the unpkg CDN — no zip/rust-embed build deps.
- Timestamps use the maintained `time` crate (RFC 3339 strings in JSON), MSRV 1.88.
- Layered tests: domain unit tests, use-case tests with in-memory/failing repositories,
  repository + migration tests, API mapping tests, end-to-end HTTP tests via
  `tower::ServiceExt::oneshot`, and `scripts/smoke-test.sh`.
- README banner (`assets/banner.svg`) and hosted-rustdoc landing workflow (`docs.yml`).
- Template tooling: `scripts/fill-template.sh`, `Makefile`, strict lint policy,
  `cargo-deny`, `typos`, CI (fmt, clippy, test, docs, package, smoke, MSRV, cross-platform,
  cargo-deny, typos, template rename), Dependabot and community files.

# Contributing

Thanks for improving this template! Bug reports, documentation fixes, new tests and CI
improvements are all welcome.

## Development setup

Requirements: Rust 1.88+ via [rustup](https://rustup.rs). Optional tools used by
`make audit`: [`cargo-deny`](https://github.com/EmbarkStudios/cargo-deny) and
[`typos`](https://github.com/crate-ci/typos). `bash`, `curl` and `python3` are used by
`scripts/smoke-test.sh` (`make smoke`).

```bash
cargo test --workspace --all-features   # unit, repository and end-to-end HTTP tests
make check                              # fmt-check, clippy, test, doc, smoke
make audit                              # cargo deny check + typos
```

No database server is required: tests use SQLite in memory and the default runtime database
is a local file (`tasks.db`).

## Rules of the architecture

- Dependencies point inwards only: `server → api → application → domain` and
  `server → infrastructure → application → domain`. Never add Axum/SQLx/serde to
  `crud-domain`, and never add Axum to `crud-application` or `crud-infrastructure`.
- Ports (traits) are declared by inner layers (`TaskRepository`, `HealthProbe`) and
  implemented by `crud-infrastructure`.
- Every public item has docs (`missing_docs` is denied in CI) and every fallible public
  function documents its `# Errors`.
- Handler input uses `ApiJson` / `ApiQuery` / `ApiPath` so rejections become the JSON
  error envelope.
- New endpoints need an OpenAPI annotation, a handler test (HTTP) and a line in
  `docs/architecture.md` when behaviour changes.

## Pull requests

1. Fork the repository and create a topic branch from `main`.
2. Keep changes focused and use [Conventional Commits](https://www.conventionalcommits.org/)
   (`feat:`, `fix:`, `docs:`, `ci:`, `refactor:`, `test:`, `chore:`).
3. Run `make check` (and `make audit` when the optional tools are installed).
4. Fill in the pull request template, including the verification commands you ran.

## Reporting bugs and security issues

Use the GitHub issue templates for bugs and feature requests. For security problems,
follow [SECURITY.md](SECURITY.md) instead of opening a public issue.

## Code of conduct

Participation is governed by the [Code of Conduct](CODE_OF_CONDUCT.md).

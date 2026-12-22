# Publishing this template

Checklist for turning this repository into a public template that people can find, trust
and use.

## 1. Create the public repository

- Push `main`.
- **Settings → General → Template repository** ✅.
- Description: `Production-ready Rust Clean Architecture CRUD API template: Axum, SQLx,
  SQLite, OpenAPI, layered tests, error envelope.`
- Topics: `rust`, `rust-template`, `clean-architecture`, `crud`, `crud-api`, `axum`,
  `sqlx`, `sqlite`, `rest-api`, `openapi`, `swagger`, `template-repository`.
- Enable **Issues** and **Discussions**.
- The CI/Docs badges and the discussions link in `.github/ISSUE_TEMPLATE/config.yml`
  already point to `AJackTi/rust-crud-api-template`; update them if you fork/rename.
- Upload the social preview image (1280x640, rendered from `assets/banner.svg`).

## 2. Verify CI and Pages

- Confirm every job is green: quality, msrv (1.88), cross-platform (macOS, Windows),
  supply-chain (`cargo-deny`), spellcheck (`typos`), template rename.
- Set **Pages → Build and deployment → GitHub Actions** if you enable `docs.yml`.

## 3. Tag the first release

```bash
git tag -a v0.1.0 -m "v0.1.0"
git push origin v0.1.0
```

`.github/workflows/release.yml` runs tests, builds the workspace packages and creates a
GitHub Release for the tag.

## 4. Share it

- Write a short post explaining the design: compile-time dependency rule between five
  crates, SQLite by default (zero setup), consistent JSON error envelope, extractor
  wrappers, OpenAPI, and the layered test suite.
- Submit to curated lists (`awesome-rust`, `awesome-axum`, `awesome-rest`,
  `awesome-clean-architecture`, `awesome-rust-templates` if present).
- Cross-post to r/rust, r/rust_gamedev-adjacent backend communities, Hacker News
  (Show HN), dev.to/Medium and Rust Discord/forum showcase channels.
- Keep it maintained: Dependabot PRs, changelog entries, responsive issues.

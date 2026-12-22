#!/usr/bin/env bash
# Renames the template for a new project.
#
# Usage:
#   ./scripts/fill-template.sh <name> [repo-name] [--no-test]
#
# Example:
#   ./scripts/fill-template.sh my-service-api
#   # crud-domain -> my-service-domain, crud-application -> my-service-application,
#   # crud-infrastructure -> my-service-infrastructure, crud-api -> my-service-api,
#   # crud-server -> my-service-server (and crud_* identifiers likewise),
#   # rust-crud-api-template -> my-service-api
#
# `repo-name` defaults to `<name>-api`? No: defaults to `<name>-api-template`? See below.
# Pass `--no-test` to skip `cargo fmt` / `cargo test` (used by hooks or previews).
set -euo pipefail

usage() {
    echo "usage: $0 <name> [repo-name] [--no-test]" >&2
    exit 1
}

NAME=""
REPO_NAME=""
RUN_TESTS=1
for arg in "$@"; do
    case "$arg" in
        --no-test) RUN_TESTS=0 ;;
        -*) echo "error: unknown option: $arg" >&2; usage ;;
        *)
            if [[ -z "$NAME" ]]; then
                NAME="$arg"
            elif [[ -z "$REPO_NAME" ]]; then
                REPO_NAME="$arg"
            else
                echo "error: too many arguments" >&2
                usage
            fi
            ;;
    esac
done
[[ -n "$NAME" ]] || usage

if [[ ! "$NAME" =~ ^[a-z][a-z0-9]*(-[a-z0-9]+)*$ ]]; then
    echo "error: name must be kebab-case, e.g. my-service-api (got: $NAME)" >&2
    exit 1
fi
REPO_NAME="${REPO_NAME:-$NAME}"
if [[ ! "$REPO_NAME" =~ ^[A-Za-z0-9._-]+$ ]]; then
    echo "error: repo name contains unsupported characters (got: $REPO_NAME)" >&2
    exit 1
fi
IDENTS="${NAME//-/_}"
if [[ "$IDENTS" == "crud" ]]; then
    echo "error: name is already the template prefix 'crud'" >&2
    exit 1
fi
if ! command -v python3 >/dev/null 2>&1; then
    echo "error: python3 is required to rewrite the files" >&2
    exit 1
fi

cd "$(dirname "${BASH_SOURCE[0]}")/.."

python3 - "$NAME" "$IDENTS" "$REPO_NAME" <<'PY'
import pathlib
import sys

name, ident, repo = sys.argv[1:4]
root = pathlib.Path(".")
skip_dirs = {".git", "target", ".agents"}
skip_files = {pathlib.Path("scripts/fill-template.sh")}
replacements = {
    "crud-domain": f"{name}-domain",
    "crud-application": f"{name}-application",
    "crud-infrastructure": f"{name}-infrastructure",
    "crud-api": f"{name}-api",
    "crud-server": f"{name}-server",
    "crud_domain": f"{ident}_domain",
    "crud_application": f"{ident}_application",
    "crud_infrastructure": f"{ident}_infrastructure",
    "crud_api": f"{ident}_api",
    "crud_server": f"{ident}_server",
    "rust-crud-api-template": repo,
}

changed = 0
for path in sorted(root.rglob("*")):
    if not path.is_file():
        continue
    rel = path.relative_to(root)
    if any(part in skip_dirs for part in rel.parts) or rel in skip_files:
        continue
    try:
        text = path.read_text(encoding="utf-8")
    except UnicodeDecodeError:
        continue
    updated = text
    for old, new in replacements.items():
        updated = updated.replace(old, new)
    if updated != text:
        path.write_text(updated, encoding="utf-8")
        changed += 1
print(f"updated {changed} file(s): crud-* -> {name}-*, crud_* -> {ident}_*")
PY

if [[ "$RUN_TESTS" -eq 1 ]]; then
    cargo fmt --all
    cargo test --workspace --all-features
    echo "done: crates are now ${NAME}-* (${IDENTS}_*)"
else
    echo "renamed to ${NAME}-* (${IDENTS}_*); run 'cargo test' to verify"
fi

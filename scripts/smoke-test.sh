#!/usr/bin/env bash
# End-to-end smoke test: builds the server, starts it on an ephemeral port with
# a temporary SQLite database and exercises the API over real HTTP with curl.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

if ! command -v python3 >/dev/null 2>&1; then
    echo "python3 is required to pick a free port and parse JSON" >&2
    exit 1
fi

if [[ -z "${PORT:-}" ]]; then
    PORT="$(python3 -c 'import socket
s = socket.socket()
s.bind(("127.0.0.1", 0))
print(s.getsockname()[1])
s.close()')"
fi

TMP_DIR="$(mktemp -d)"
SERVER_PID=""
cleanup() {
    if [[ -n "$SERVER_PID" ]]; then
        kill "$SERVER_PID" 2>/dev/null || true
        wait "$SERVER_PID" 2>/dev/null || true
    fi
    rm -rf "$TMP_DIR"
}
trap cleanup EXIT

cargo build -p crud-server

HOST=127.0.0.1 PORT="$PORT" DATABASE_URL="sqlite://${TMP_DIR}/tasks.db?mode=rwc" \
    ./target/debug/crud-server &
SERVER_PID=$!
BASE="http://127.0.0.1:${PORT}"

for _ in $(seq 1 50); do
    if curl -fsS "$BASE/health/ready" >/dev/null 2>&1; then
        break
    fi
    sleep 0.2
done

curl -fsS "$BASE/health/live" | grep -q '"ok"'
curl -fsS "$BASE/health/ready" | grep -q '"ok"'

created="$(curl -fsS -X POST "$BASE/api/v1/tasks" \
    -H 'content-type: application/json' \
    -d '{"title":"Smoke test task","description":"created by scripts/smoke-test.sh"}')"
id="$(printf '%s' "$created" | python3 -c 'import json, sys; print(json.load(sys.stdin)["id"])')"
printf '%s' "$created" | python3 -c 'import json, sys
task = json.load(sys.stdin)
assert task["title"] == "Smoke test task", task
assert task["status"] == "todo", task
'

fetched="$(curl -fsS "$BASE/api/v1/tasks/${id}")"
printf '%s' "$fetched" | python3 -c 'import json, sys
task = json.load(sys.stdin)
assert task["description"] == "created by scripts/smoke-test.sh", task
'

updated="$(curl -fsS -X PATCH "$BASE/api/v1/tasks/${id}" \
    -H 'content-type: application/json' -d '{"status":"done"}')"
printf '%s' "$updated" | python3 -c 'import json, sys
task = json.load(sys.stdin)
assert task["status"] == "done", task
assert task["title"] == "Smoke test task", task
'

listed="$(curl -fsS "$BASE/api/v1/tasks?status=done&limit=10&offset=0")"
printf '%s' "$listed" | python3 -c 'import json, sys
page = json.load(sys.stdin)
assert page["total"] == 1, page
assert len(page["items"]) == 1, page
'

invalid_status="$(curl -s -o /dev/null -w '%{http_code}' -X POST "$BASE/api/v1/tasks" \
    -H 'content-type: application/json' -d '{"title":" "}')"
[[ "$invalid_status" == "400" ]]

delete_status="$(curl -s -o /dev/null -w '%{http_code}' -X DELETE "$BASE/api/v1/tasks/${id}")"
[[ "$delete_status" == "204" ]]

missing_status="$(curl -s -o /dev/null -w '%{http_code}' "$BASE/api/v1/tasks/${id}")"
[[ "$missing_status" == "404" ]]

openapi="$(curl -fsS "$BASE/api-docs/openapi.json")"
printf '%s' "$openapi" | grep -q '/api/v1/tasks'

echo "smoke test passed: CRUD, validation, health, OpenAPI on ${BASE}"

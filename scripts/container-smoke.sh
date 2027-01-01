#!/usr/bin/env bash
# Smoke-test built WPM API (FROM scratch) and UI OCI images under full hardening (WPM-R332, WPM-R333).
#
# Checks:
#   1. Production fail-closed refusals, each for its own reason (URL-less UI; keyless API, once its database is up).
#   2. Production API start with read-only /run/secrets/* mounts (DB_URL_FILE,
#      WORKFORCE_PLANNING_MANAGEMENT_CURSOR_KEY_FILE, WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS_FILE),
#      asserting /_posture returns {"auth_enforced":true} and /api/workers returns 401.
#   3. Full demo stack on isolated Podman network with hardened runtime flags
#      (--read-only, --cap-drop ALL, --security-opt no-new-privileges, --pids-limit, --memory, --cpus,
#      explicit numeric UID:GID, loopback-only ports):
#      - Postgres 19-alpine (with durable named volume), Redis 8-alpine, API, UI.
#      - Health/readiness probes (`/_health/live`, `/_health/ready`, `health --ready`).
#      - Seeding, DNS resolution across container network, and IANA time zone handling (Asia/Kolkata)
#        inside the FROM scratch API image.
#      - Durable persistence across container restart.
#      - End-to-end UI sign-in, read, save, and cross-site refusal (`scripts/demo-smoke.py`).
#      - Graceful SIGTERM shutdown (exit status 0).
#
# Cleans up only the wpm-smoke-* containers, network, volume, and temporary files it creates.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
engine="${CONTAINER_ENGINE:-podman}"
api_image="${API_IMAGE:-localhost/wpm-api:local}"
ui_image="${UI_IMAGE:-localhost/wpm-ui:local}"
pg_image="docker.io/library/postgres:19-alpine@sha256:6b82e2d3451fb17269ec8993e3aaad8e02f8d729c8c207a0a3cb83a3e938b6b8"
redis_image="docker.io/library/redis:8-alpine@sha256:7c001f908c1ff6b7cb87fabf75dce17abea4de0f4a4a1e26d94a43a7c2a4ddb2"

suffix="$$"
net="wpm-smoke-net-${suffix}"
vol="wpm-smoke-pgdata-${suffix}"
pg="wpm-smoke-pg-${suffix}"
redis="wpm-smoke-redis-${suffix}"
api_prod="wpm-smoke-api-prod-${suffix}"
api="wpm-smoke-api-${suffix}"
ui="wpm-smoke-ui-${suffix}"
secrets_dir="$(mktemp -d "${TMPDIR:-/tmp}/wpm-smoke-secrets.XXXXXX")"
chmod 0700 "$secrets_dir"

cleanup() {
  for c in "$ui" "$api" "$api_prod" "$redis" "$pg"; do
    "$engine" rm -f "$c" >/dev/null 2>&1 || true
  done
  "$engine" network rm "$net" >/dev/null 2>&1 || true
  "$engine" volume rm "$vol" >/dev/null 2>&1 || true
  rm -rf "$secrets_dir"
}
trap cleanup EXIT

free_port() {
  python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1]); s.close()'
}

wait_http() {
  local url="$1"
  local label="$2"
  local container="${3:-}"
  local tries="${4:-45}"
  for _ in $(seq 1 "$tries"); do
    if curl -fsS -o /dev/null "$url" 2>/dev/null; then
      return 0
    fi
    sleep 1
  done
  echo "FAIL: timed out waiting for ${label} at ${url}" >&2
  if [ -n "$container" ]; then
    "$engine" logs "$container" >&2 || true
  fi
  return 1
}

# A refusal is this refusal: the service says why. 125 to 127 are the engine failing to run it, and 137 is the time limit
# (`podman run --timeout`) ending a container that started after all.
expect_refusal() {
  local label="$1" reason="$2"
  shift 2
  set +e
  local output rc
  output="$("$@" 2>&1)"
  rc=$?
  set -e
  if [ "$rc" -eq 0 ] || [ "$rc" -ge 125 ] || ! grep -qF -- "$reason" <<<"$output"; then
    echo "FAIL: ${label}: expected a refusal saying '${reason}', got exit ${rc}" >&2
    printf '%s\n' "$output" | tail -n 20 >&2
    exit 1
  fi
  echo "ok: ${label} refused (exit ${rc})"
}

# SIGTERM ends the process by itself, with status 0: `stop` succeeds just as well when it has to kill it.
stop_gracefully() {
  local label="$1" container="$2" code
  "$engine" stop --time 15 "$container" >/dev/null
  code="$("$engine" inspect "$container" --format '{{ .State.ExitCode }}')"
  if [ "$code" != "0" ]; then
    echo "FAIL: ${label} did not stop gracefully on SIGTERM (exit ${code})" >&2
    "$engine" logs "$container" 2>&1 | tail -n 20 >&2
    exit 1
  fi
  echo "ok: ${label} stopped gracefully on SIGTERM (exit 0)"
}

api_prod_port="$(free_port)"
api_port="$(free_port)"
ui_port="$(free_port)"

hardened_common=(
  --read-only
  --cap-drop=ALL
  --security-opt=no-new-privileges
  --tmpfs=/tmp:rw,noexec,nosuid,size=32m
)

echo "== 1. production fail-closed check of the UI"
expect_refusal "UI without WORKFORCE_PLANNING_MANAGEMENT_PUBLIC_URL" \
  "WORKFORCE_PLANNING_MANAGEMENT_PUBLIC_URL must be set" \
  "$engine" run --rm --timeout 30 "${hardened_common[@]}" --user=10001:10001 --pids-limit=128 --memory=256m \
  -e APP_ENV=production -e PORT=3000 "$ui_image"

echo "== 2. starting hardened postgres and redis on isolated network"
"$engine" network create "$net" >/dev/null
"$engine" volume create "$vol" >/dev/null

"$engine" run -d --name "$pg" --network "$net" --network-alias postgres \
  --user=70:70 --read-only --cap-drop=ALL --security-opt=no-new-privileges \
  --pids-limit=256 --memory=512m --cpus=2 \
  -v "${vol}:/var/lib/postgresql:rw,Z,U" \
  --tmpfs=/var/run/postgresql:rw,noexec,nosuid,mode=1777 \
  --tmpfs=/tmp:rw,noexec,nosuid,size=64m \
  -e POSTGRES_USER=postgres -e POSTGRES_PASSWORD=postgres -e POSTGRES_DB=wpm_smoke \
  "$pg_image" >/dev/null

for _ in $(seq 1 40); do
  "$engine" exec "$pg" pg_isready -h 127.0.0.1 -U postgres -d wpm_smoke >/dev/null 2>&1 && break
  sleep 1
done
"$engine" exec "$pg" pg_isready -h 127.0.0.1 -U postgres -d wpm_smoke >/dev/null

"$engine" run -d --name "$redis" --network "$net" --network-alias redis \
  --user=999:1000 --read-only --cap-drop=ALL --security-opt=no-new-privileges \
  --pids-limit=128 --memory=256m --cpus=1 \
  --tmpfs=/data:rw,noexec,nosuid,mode=1777 \
  --tmpfs=/tmp:rw,noexec,nosuid,size=32m \
  "$redis_image" redis-server --save "" --appendonly no >/dev/null

for _ in $(seq 1 20); do
  "$engine" exec "$redis" redis-cli ping >/dev/null 2>&1 && break
  sleep 1
done
"$engine" exec "$redis" redis-cli ping >/dev/null

echo "== 3. production API with read-only secret mounts (<SETTING>_FILE)"
printf 'postgres://postgres:postgres@postgres:5432/wpm_smoke' > "${secrets_dir}/db_url"
python3 -c 'import base64, os; print(base64.urlsafe_b64encode(os.urandom(32)).decode().rstrip("="))' > "${secrets_dir}/cursor_key"
printf '{"keys":[]}\n' > "${secrets_dir}/paseto_keys"
chmod 0444 "${secrets_dir}/db_url" "${secrets_dir}/cursor_key" "${secrets_dir}/paseto_keys"

"$engine" run --rm --network "$net" "${hardened_common[@]}" --user=10001:10001 \
  --pids-limit=128 --memory=256m \
  -v "${secrets_dir}/db_url:/run/secrets/db_url:ro,Z" \
  -e APP_ENV=production -e DB_URL_FILE=/run/secrets/db_url \
  -e DB_ALLOW_INSECURE=true \
  -e WORKFORCE_PLANNING_MANAGEMENT_ALLOW_PLAINTEXT_DATABASE=1 \
  -e WORKFORCE_PLANNING_MANAGEMENT_DEPLOYMENT_ID=smoke-prod \
  -e WORKFORCE_PLANNING_MANAGEMENT_CORS_ORIGIN=https://smoke.example \
  "$api_image" db migrate >/dev/null

expect_refusal "API without a token key source in production" "no token key source is configured" \
  "$engine" run --rm --timeout 30 --network "$net" "${hardened_common[@]}" --user=10001:10001 --pids-limit=128 --memory=256m \
  -v "${secrets_dir}/db_url:/run/secrets/db_url:ro,Z" \
  -v "${secrets_dir}/cursor_key:/run/secrets/cursor_key:ro,Z" \
  -e APP_ENV=production -e DB_URL_FILE=/run/secrets/db_url -e DB_ALLOW_INSECURE=true \
  -e WORKFORCE_PLANNING_MANAGEMENT_ALLOW_PLAINTEXT_DATABASE=1 \
  -e WORKFORCE_PLANNING_MANAGEMENT_DEPLOYMENT_ID=smoke-prod \
  -e WORKFORCE_PLANNING_MANAGEMENT_CORS_ORIGIN=https://smoke.example \
  -e WORKFORCE_PLANNING_MANAGEMENT_CURSOR_KEY_FILE=/run/secrets/cursor_key \
  "$api_image"

"$engine" run -d --name "$api_prod" --network "$net" "${hardened_common[@]}" --user=10001:10001 \
  --pids-limit=256 --memory=512m --cpus=2 \
  -p "127.0.0.1:${api_prod_port}:1241" \
  -v "${secrets_dir}/db_url:/run/secrets/db_url:ro,Z" \
  -v "${secrets_dir}/cursor_key:/run/secrets/cursor_key:ro,Z" \
  -v "${secrets_dir}/paseto_keys:/run/secrets/paseto_keys:ro,Z" \
  -e APP_ENV=production \
  -e DB_ALLOW_INSECURE=true \
  -e WORKFORCE_PLANNING_MANAGEMENT_ALLOW_PLAINTEXT_DATABASE=1 \
  -e WORKFORCE_PLANNING_MANAGEMENT_DEPLOYMENT_ID=smoke-prod \
  -e WORKFORCE_PLANNING_MANAGEMENT_CORS_ORIGIN=https://smoke.example \
  -e DB_URL_FILE=/run/secrets/db_url \
  -e WORKFORCE_PLANNING_MANAGEMENT_CURSOR_KEY_FILE=/run/secrets/cursor_key \
  -e WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS_FILE=/run/secrets/paseto_keys \
  "$api_image" >/dev/null

wait_http "http://127.0.0.1:${api_prod_port}/_health/ready" "production API" "$api_prod"
curl -fsS "http://127.0.0.1:${api_prod_port}/_posture" | grep -q '"auth_enforced":true'
test "$(curl -sS -o /dev/null -w '%{http_code}' "http://127.0.0.1:${api_prod_port}/api/workers")" = "401"
echo "ok: production API enforced auth with read-only /run/secrets/* mounts"

stop_gracefully "production API" "$api_prod"
"$engine" rm "$api_prod" >/dev/null

echo "== 4. demo API + UI stack with DNS, timezone, persistence, and end-to-end save"
"$engine" run -d --name "$api" --network "$net" --network-alias api "${hardened_common[@]}" --user=10001:10001 \
  --pids-limit=256 --memory=512m --cpus=2 \
  -p "127.0.0.1:${api_port}:1241" \
  -v "${secrets_dir}/db_url:/run/secrets/db_url:ro,Z" \
  -e APP_ENV=demo \
  -e REDIS_URL=redis://redis:6379 \
  -e DB_URL_FILE=/run/secrets/db_url \
  -e DB_ALLOW_INSECURE=true \
  -e WORKFORCE_PLANNING_MANAGEMENT_DEPLOYMENT_ID=smoke-prod \
  -e WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH=0 \
  -e WORKFORCE_PLANNING_MANAGEMENT_CORS_ORIGIN="http://127.0.0.1:${ui_port}" \
  "$api_image" >/dev/null

wait_http "http://127.0.0.1:${api_port}/_health/ready" "demo API" "$api"
"$engine" exec "$api" /app/workforce-planning-management health --ready >/dev/null
"$engine" exec -e APP_ENV=development -e WORKFORCE_PLANNING_MANAGEMENT_DEPLOYMENT_ID=smoke-prod "$api" /app/workforce-planning-management task seed >/dev/null

worker_pid="$(curl -fsS "http://127.0.0.1:${api_port}/api/workers?limit=1" | python3 -c 'import json,sys; print(json.load(sys.stdin)[0]["pid"])')"
# Exercise IANA time-zone lookup (Asia/Kolkata) inside FROM scratch.
tz_status="$(curl -sS -o /dev/null -w '%{http_code}' -X POST "http://127.0.0.1:${api_port}/api/workers/${worker_pid}/time-entries" \
  -H 'content-type: application/json' \
  -d '{"worked_on":"2026-12-20","minutes":480,"kind":"regular","time_zone":"Asia/Kolkata"}')"
test "$tz_status" = "200" || test "$tz_status" = "201"
echo "ok: FROM scratch API resolved IANA time zone Asia/Kolkata (HTTP ${tz_status})"

# Verify durable Postgres volume persistence across container restart.
"$engine" restart "$pg" >/dev/null
for _ in $(seq 1 30); do
  "$engine" exec "$pg" pg_isready -U postgres -d wpm_smoke >/dev/null 2>&1 && break
  sleep 1
done
persisted="$(curl -fsS "http://127.0.0.1:${api_port}/api/workers/${worker_pid}" | python3 -c 'import json,sys; print(json.load(sys.stdin)["pid"])')"
test "$persisted" = "$worker_pid"
echo "ok: durable database volume persisted across restart"

"$engine" run -d --name "$ui" --network "$net" "${hardened_common[@]}" --user=10001:10001 \
  --pids-limit=256 --memory=512m --cpus=1 \
  -p "127.0.0.1:${ui_port}:3000" \
  -e APP_ENV=demo \
  -e PORT=3000 \
  -e ORIGIN="http://127.0.0.1:${ui_port}" \
  -e WORKFORCE_PLANNING_MANAGEMENT_API_URL=http://api:1241 \
  -e AUTH_API_URL=http://api:1241 \
  -e WORKFORCE_PLANNING_MANAGEMENT_DEMO_API_URL=http://api:1241 \
  "$ui_image" >/dev/null

wait_http "http://127.0.0.1:${ui_port}/robots.txt" "UI" "$ui"
python3 "${root}/scripts/demo-smoke.py" "http://127.0.0.1:${ui_port}"

stop_gracefully "UI" "$ui"
stop_gracefully "demo API" "$api"
echo "ok: all hardened container smoke checks passed"

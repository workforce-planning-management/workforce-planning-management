#!/usr/bin/env bash
# Prove the least-privilege database roles (WPM-R123, WPM-T199): migrate as wpm_migrator, then run the service's request
# tests as wpm_app, which can read and write rows and cannot change the schema or the audit trail.
#
#   ADMIN_DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres scripts/verify-db-roles.sh
#
# Needs a PostgreSQL superuser URL (to create roles and databases), psql, openssl and cargo. The service's request tests reset their
# data by recreating the schema, which the runtime role must not be able to do, so each test here gets its own clone of a
# migrated template database (fast) and runs against it as wpm_app with the schema left alone.
set -euo pipefail

ADMIN_URL="${ADMIN_DATABASE_URL:-postgres://postgres:postgres@localhost:5432/postgres}"
MIGRATOR_PW="${WORKFORCE_PLANNING_MANAGEMENT_MIGRATOR_PASSWORD:-verify_migrator_pw}"
APP_PW="${WORKFORCE_PLANNING_MANAGEMENT_APP_PASSWORD:-verify_app_pw}"
HERE="$(cd "$(dirname "$0")/.." && pwd)"
SERVICE="$HERE/workforce-planning-management-service-with-rust"
# Each concurrent verification gets its own databases and login roles (WPM-R335).
unset DB_URL_FILE DATABASE_URL_FILE WORKFORCE_PLANNING_MANAGEMENT_TEST_DDL_URL
suffix=$(openssl rand -hex 8)
TEMPLATE=wpm_roles_template_$suffix
RUN_DB=wpm_roles_run_$suffix
migrator=wpm_migrator_$suffix
runtime=wpm_app_$suffix
own_template=0
own_clone=0
own_roles=0

# host:port and optional query string from the admin URL, for the role URLs
QUERY=""
case "$ADMIN_URL" in
  *\?*) QUERY="?${ADMIN_URL#*\?}" ;;
esac
BASE_URL="${ADMIN_URL%%\?*}"
HOSTPORT="$(printf '%s' "$BASE_URL" | sed -E 's#^[a-z]+://([^@/]*@)?([^/]+)/.*#\2#')"
admin() { psql -X "$ADMIN_URL" -v ON_ERROR_STOP=1 -qAt "$@"; }
in_db() { local db="$1"; shift; psql -X "${BASE_URL%/*}/$db$QUERY" -v ON_ERROR_STOP=1 -qAt "$@"; }
as() { local role="$1" pw="$2" db="$3"; shift 3; psql -X "postgres://$role:$pw@$HOSTPORT/$db$QUERY" -v ON_ERROR_STOP=1 -qAt "$@"; }
roles_sql() { in_db "$1" -v drill_suffix="$suffix" -v migrator_password="$MIGRATOR_PW" -v runtime_password="$APP_PW" -f "$SERVICE/postgres-roles/roles.sql" >/dev/null; }

drop_clone() {
  admin -c "DROP DATABASE $RUN_DB WITH (FORCE)" || return 1
  own_clone=0
}
cleanup() {
  local status=$?
  if [ "$own_clone" = 1 ]; then drop_clone || status=1; fi
  if [ "$own_template" = 1 ]; then admin -c "DROP DATABASE $TEMPLATE WITH (FORCE)" || status=1; fi
  if [ "$own_roles" = 1 ]; then admin -c "DROP ROLE $runtime, $migrator" || status=1; fi
  exit "$status"
}
trap cleanup EXIT

echo "== template: roles, migrations as wpm_migrator, grants"
admin -c "CREATE DATABASE $TEMPLATE"
own_template=1
# One transaction, so a collision with either name leaves both untouched.
admin -c "CREATE ROLE $migrator LOGIN; CREATE ROLE $runtime LOGIN"
own_roles=1
roles_sql "$TEMPLATE"
migration_url="postgres://$migrator:$MIGRATOR_PW@$HOSTPORT/$TEMPLATE$QUERY"
(cd "$SERVICE" && APP_ENV=test WORKFORCE_PLANNING_MANAGEMENT_TEST_FRESH_SCHEMA=false WORKFORCE_PLANNING_MANAGEMENT_TEST_TRUNCATE=false \
  DB_URL="$migration_url" DATABASE_URL="$migration_url" cargo run -q -- db migrate >/dev/null)
roles_sql "$TEMPLATE"
echo "   $(in_db "$TEMPLATE" -c 'select count(*) from _sqlx_migrations') migrations applied"

echo "== what wpm_app must NOT be able to do"
fail=0
refused() {
  local what="$1" sql="$2"
  if as "$runtime" "$APP_PW" "$TEMPLATE" -c "$sql" >/dev/null 2>&1; then echo "   NOT REFUSED: $what"; fail=1; else echo "   refused: $what"; fi
}
refused "create a table" "CREATE TABLE intruder (id int)"
refused "alter a table" "ALTER TABLE workers ADD COLUMN intruder int"
refused "drop a table" "DROP TABLE workers"
refused "truncate a table" "TRUNCATE workers"
refused "drop the schema" "DROP SCHEMA public CASCADE"
refused "update the audit trail" "UPDATE audit_logs SET actor = 'x'"
refused "delete from the audit trail" "DELETE FROM audit_logs"
refused "truncate the audit trail" "TRUNCATE audit_logs"
refused "create a role" "CREATE ROLE intruder"
echo "== what wpm_app must be able to do"
as "$runtime" "$APP_PW" "$TEMPLATE" -c "SELECT count(*) FROM workers" >/dev/null
echo "   read rows"
[ "$fail" = 0 ] || { echo "FAILED: the runtime role can do more than it should"; exit 1; }

echo "== the request tests, one fresh clone each, as wpm_app"
cd "$SERVICE"
cargo test --test main --no-run -q 2>/dev/null
# The request suites only (WPM-T534): `main` also holds `checks::migration_adoption`, which makes its own database.
TESTS="$(cargo test --test main -- --ignored --list 2>/dev/null | sed -n 's/^\(requests::.*\): test$/\1/p')"
if [ -z "$TESTS" ]; then
  echo "FAILED: no request tests were discovered by cargo test --list" >&2
  exit 1
fi
# These two deliberately tamper with the audit trail through SQL. Run as wpm_app they must be refused by the database.
TAMPER="requests::audit_chain::removing_an_entry_from_the_middle_is_found_and_the_tail_is_not requests::audit_chain::the_audit_trail_cannot_be_changed_and_a_tamper_is_found"
passed=0; refused_ok=0; bad=0
for t in $TESTS; do
  admin -c "CREATE DATABASE $RUN_DB TEMPLATE $TEMPLATE"
  own_clone=1
  runtime_url="postgres://$runtime:$APP_PW@$HOSTPORT/$RUN_DB$QUERY"
  # A few tests install a trigger that refuses audit rows (WPM-D107). That is DDL, which wpm_app must not run, so the test sends it through
  # WORKFORCE_PLANNING_MANAGEMENT_TEST_DDL_URL, the schema owner's connection to this same clone; the service under test still runs as wpm_app. WORKFORCE_PLANNING_MANAGEMENT_TEST_REDIS_URL, if
  # you set it, passes through on its own; it is not set to an empty string here, which the Redis test would take as a (broken) URL.
  out="$(APP_ENV=test DB_CONNECT_TIMEOUT=10000 WORKFORCE_PLANNING_MANAGEMENT_TEST_FRESH_SCHEMA=false WORKFORCE_PLANNING_MANAGEMENT_TEST_TRUNCATE=false \
    WORKFORCE_PLANNING_MANAGEMENT_TEST_DDL_URL="postgres://$migrator:$MIGRATOR_PW@$HOSTPORT/$RUN_DB$QUERY" \
    DB_URL="$runtime_url" DATABASE_URL="$runtime_url" \
    cargo test --test main -q -- --ignored --exact "$t" --test-threads=1 2>&1)" && rc=0 || rc=$?
  drop_clone
  if [[ " $TAMPER " == *" $t "* ]]; then
    if [ "$rc" != 0 ] && grep -qE "must be owner of table audit_logs|permission denied for table audit_logs|append-only" <<<"$out"; then
      refused_ok=$((refused_ok+1)); echo "   refused by the database, as it should be: $t"
    else bad=$((bad+1)); echo "   UNEXPECTED (tamper test): $t"; echo "$out" | tail -5; fi
  elif [ "$rc" = 0 ]; then passed=$((passed+1))
  else bad=$((bad+1)); echo "   FAILED as wpm_app: $t"; echo "$out" | grep -E "panicked|42501|permission denied|must be owner" | head -3; fi
done
echo "== $passed passed, $refused_ok tamper tests refused by the database, $bad unexpected"
[ "$bad" = 0 ] && [ "$passed" -gt 0 ]

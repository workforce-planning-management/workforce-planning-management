#!/bin/sh
# A nextest wrapper (WPM-T646, a prototype): run one test against its own database, cloned from a migrated template, so
# tests can run in parallel. Needs the `postgres` and a migrated `${WPM_TEMPLATE_DB:-wpm_template}` database beside it;
# DATABASE_URL names any database on the server (its path is replaced). The clone is dropped afterwards, pass or fail.
set -u
# A test must never run DDL on the caller's schema owner connection.
unset DB_URL_FILE DATABASE_URL_FILE WORKFORCE_PLANNING_MANAGEMENT_TEST_DDL_URL
server=${DATABASE_URL%%\?*}
base=${server%/*}
query=${DATABASE_URL#"$server"}
template=${WPM_TEMPLATE_DB:-wpm_template}
name="wpm_t_$$_$(date +%s)"
psql "$base/postgres$query" -qAt -v ON_ERROR_STOP=1 -c "CREATE DATABASE \"$name\" TEMPLATE \"$template\"" >/dev/null || exit 1
DB_URL="$base/$name$query" DATABASE_URL="$base/$name$query" \
  WORKFORCE_PLANNING_MANAGEMENT_TEST_FRESH_SCHEMA="${WORKFORCE_PLANNING_MANAGEMENT_TEST_FRESH_SCHEMA:-false}" \
  WORKFORCE_PLANNING_MANAGEMENT_TEST_TRUNCATE="${WORKFORCE_PLANNING_MANAGEMENT_TEST_TRUNCATE:-false}" \
  "$@"
status=$?
psql "$base/postgres$query" -qAt -v ON_ERROR_STOP=1 -c "DROP DATABASE IF EXISTS \"$name\" WITH (FORCE)" >/dev/null || {
  echo "failed to drop test database $name" >&2
  [ "$status" != 0 ] || status=1
}
exit "$status"

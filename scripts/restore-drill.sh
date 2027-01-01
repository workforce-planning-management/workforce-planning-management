#!/usr/bin/env bash
# The restore drill (WPM-R89): prove a backup can be restored, every run.
#
#   ADMIN_DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres \
#   WORKFORCE_PLANNING_MANAGEMENT_BIN=target/debug/workforce-planning-management \
#     scripts/restore-drill.sh
#
# ADMIN_DATABASE_URL names a server where the role may create databases; the
# drill makes three scratch databases there and drops them at the end (or leaves
# them with KEEP=1). WORKFORCE_PLANNING_MANAGEMENT_BIN is the built service binary.
#
# What it does:
#   1. migrate and seed a source database;
#   2. back it up, check that what was written is encrypted, and fingerprint every table at that moment;
#   3. start the service on the source, terminate and ERASE a worker (an erasure
#      made AFTER the backup), and export the erasure ledger as the cron job would;
#   4. check restore.sh refuses a missing ledger and each kind of non-empty target (a table in
#      public or in another schema, a partitioned table, a view, a sequence, a type, a function), cut an archive short
#      so its import fails part way and check nothing is left behind, then restore the backup into
#      that same, empty database WITHOUT the replay (--skip-replay);
#   5. check the restored tables match the fingerprints (row counts and a checksum
#      of every row), that the audit hash chain is intact with the same head hash,
#      that the migrations are all recorded, and that the erased
#      person is back (the problem the replay exists to solve);
#   6. restore the backup again, into a third database that holds only an extension and an
#      empty schema (neither makes a target non-empty), this time as an operator would: with
#      the exported ledger, so that restore.sh ITSELF replays the erasures (WPM-T719); check
#      the person is erased again;
#      The restore runs as wpm_migrator, on a server that has the least-privilege roles (WPM-R123): restore.sh must
#      say that roles.sql is still to be run, and must have nothing to say once it has been (WPM-T800);
#   7. start the real service on that restored and replayed database AS ITS OWN USER, wpm_app, check it answers with
#      the same worker count, treats the erased person as gone and can write; and check that the ledger export refuses to
#      replace a ledger that holds an erasure the database does not (WPM-T800).
# The two roles belong to the whole server. The drill makes them and drops them, and stops when the server has them already,
# because roles.sql would change their passwords.
# It prints how long the restore took, to compare with the recovery time target.
# It is a smoke test of the restored data, NOT the request test suite (that suite
# truncates its database when it boots).
set -euo pipefail

: "${ADMIN_DATABASE_URL:?set ADMIN_DATABASE_URL (a server where databases can be created)}"
: "${WORKFORCE_PLANNING_MANAGEMENT_BIN:?set WORKFORCE_PLANNING_MANAGEMENT_BIN to the built service binary}"
here="$(cd "$(dirname "$0")" && pwd)"
port="${DRILL_PORT:-5199}"
work="$(mktemp -d)"
unset DB_URL_FILE DATABASE_URL_FILE
suffix="$(openssl rand -hex 8)"
src="wpm_drill_src_$suffix"
dst="wpm_drill_dst_$suffix"
rep="wpm_drill_rep_$suffix"

# Swap the database name in a URL: postgres://u:p@h:5432/old?x → …/NEW?x
with_db() { printf '%s' "$ADMIN_DATABASE_URL" | sed -E "s#(://[^/]*)/[^?]*#\\1/$1#"; }
SRC_URL="$(with_db "$src")"
DST_URL="$(with_db "$dst")"
REP_URL="$(with_db "$rep")"
# The same database as another user: postgres://u:p@h/db → postgres://ROLE:PW@h/db
as_role() { printf '%s' "$1" | sed -E "s#://([^@/]*@)?#://$2:$3@#"; }
MIGRATOR_PW="drill_migrator_$suffix"
APP_PW="drill_app_$suffix"
roles_file="$here/../workforce-planning-management-service-with-rust/postgres-roles/roles.sql"
roles_sql() { psql -X "$1" -v ON_ERROR_STOP=1 -v migrator_password="$MIGRATOR_PW" -v runtime_password="$APP_PW" -qAt -f "$roles_file" >/dev/null; }
created_dbs=()
create_db() {
  psql "$ADMIN_DATABASE_URL" -X -v ON_ERROR_STOP=1 -qc "CREATE DATABASE $1"
  created_dbs+=("$1")
}
made_roles=0
pid=""

cleanup() {
  local status=$?
  if [ -n "$pid" ]; then stop_service; fi
  if [ "${KEEP:-0}" != "1" ]; then
    for db in ${created_dbs[@]+"${created_dbs[@]}"}; do
      psql "$ADMIN_DATABASE_URL" -X -qc "DROP DATABASE $db" || status=1
    done
    if [ "$made_roles" = 1 ]; then
      psql "$ADMIN_DATABASE_URL" -X -qc "DROP ROLE wpm_app, wpm_migrator" || status=1
    fi
    rm -rf "$work"
  else
    echo "kept: $src $dst $rep $work" >&2
  fi
  exit "$status"
}
trap cleanup EXIT

step() { printf '\n== %s\n' "$*" >&2; }
fail() { echo "DRILL FAILED: $*" >&2; exit 1; }

# One line per table: its name and an md5 of every row in a stable order.
checksums() {
  local url="$1" t
  for t in $(psql "$url" -Atc "select table_name from information_schema.tables where table_schema='public' and table_type='BASE TABLE' order by 1"); do
    printf '%s|%s\n' "$t" "$(psql "$url" -Atc "select coalesce(md5(string_agg(x::text, '|' order by x::text)), 'empty') from \"$t\" x")"
  done
}

start_service() { # url [auto-migrate, as the profile has it unless "false"]
  if curl -fs "http://localhost:$port/_health/live" >/dev/null 2>&1; then
    fail "another service already answers on port $port"
  fi
  DB_URL="$1" DATABASE_URL="$1" DB_AUTO_MIGRATE="${2:-true}" APP_ENV=demo WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH=0 PORT="$port" \
    WORKFORCE_PLANNING_MANAGEMENT_RATE_LIMIT_PER_MINUTE=0 WORKFORCE_PLANNING_MANAGEMENT_RATE_LIMIT_SENSITIVE_PER_MINUTE=0 \
    "$WORKFORCE_PLANNING_MANAGEMENT_BIN" start > "$work/service.log" 2>&1 &
  pid=$!
  for _ in $(seq 1 60); do
    curl -fs "http://localhost:$port/_health/live" >/dev/null 2>&1 && return 0
    kill -0 "$pid" 2>/dev/null || { cat "$work/service.log" >&2; fail "service exited"; }
    sleep 1
  done
  cat "$work/service.log" >&2; fail "service did not become healthy"
}
stop_service() { kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; pid=""; }
api() { curl -fsS -H 'content-type: application/json' "$@"; }

[ "$(psql "$ADMIN_DATABASE_URL" -Atc "select count(*) from pg_roles where rolname in ('wpm_app', 'wpm_migrator')")" = "0" ] \
  || fail "this server already has the role wpm_app or wpm_migrator, and the drill would change its password; use a scratch server"

step "1. migrate and seed the source database ($src)"
create_db "$src"
export APP_ENV=demo
DB_URL="$SRC_URL" DATABASE_URL="$SRC_URL" "$WORKFORCE_PLANNING_MANAGEMENT_BIN" db migrate >/dev/null
# The seed loads made-up records, so it runs only in development or test (WPM-R240).
APP_ENV=development DB_URL="$SRC_URL" DATABASE_URL="$SRC_URL" "$WORKFORCE_PLANNING_MANAGEMENT_BIN" task seed >/dev/null
src_workers="$(psql "$SRC_URL" -Atc 'select count(*) from workers where deleted_at is null')"
[ "$src_workers" -gt 0 ] || fail "the seed produced no workers"
# The seed writes no audit entries; add a few through the database's own chain trigger, so the
# audit check below has a chain to compare.
psql "$SRC_URL" -qc "insert into audit_logs (entity, entity_pid, action, actor) select 'drill', gen_random_uuid(), 'seeded', 'drill' from generate_series(1, 5)" >/dev/null

step "2. back up, and fingerprint every table at that moment"
# An unencrypted archive of the same moment, to cut short in step 4. It is made first, with no
# key in the environment; backup.sh writes one only when told that plaintext is accepted.
plain="$(DB_URL="$SRC_URL" DATABASE_URL="$SRC_URL" WORKFORCE_PLANNING_MANAGEMENT_BACKUP_ALLOW_PLAINTEXT=1 "$here/backup.sh" "$work/plain")"
# The drill runs the real, encrypted path (WPM-R117) with a key made for the run.
( umask 077; openssl rand -base64 48 > "$work/backup.key" )
export WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE="$work/backup.key"
dump="$(DB_URL="$SRC_URL" DATABASE_URL="$SRC_URL" BACKUP_RETENTION_DAYS=35 "$here/backup.sh" "$work/backups")"
# That the path is encrypted is checked, not assumed (WPM-R117): the archive is not one pg_restore can read without the key,
# and no file the backup left behind is.
[ "$(head -c 8 "$dump")" = "Salted__" ] || fail "the backup made with a key is not encrypted: $dump"
if pg_restore --list "$dump" >/dev/null 2>&1; then fail "pg_restore reads the encrypted backup without the key"; fi
for left in "$work/backups"/* "$work/backups"/.[!.]*; do
  [ -f "$left" ] || continue
  [ "$(head -c 5 "$left")" != "PGDMP" ] || fail "a plaintext archive was left beside the encrypted one: $left"
done
checksums "$SRC_URL" > "$work/before.sums"
# The audit trail's hash chain (WPM-R115): record its head hash now, as an operator would
# keep it elsewhere, and check the restored copy has the same chain.
chain_before="$(DB_URL="$SRC_URL" DATABASE_URL="$SRC_URL" "$WORKFORCE_PLANNING_MANAGEMENT_BIN" task verify_audit_chain 2>/dev/null | tail -1)"
tables="$(wc -l < "$work/before.sums" | tr -d ' ')"
echo "backed up $dump ($tables tables)" >&2

step "3. AFTER the backup: erase a worker, and export the ledger as the cron job would"
start_service "$SRC_URL"
victim="$(api "http://localhost:$port/api/workers?status=active" | python3 -c '
import json,sys
d=json.load(sys.stdin); rows=d if isinstance(d,list) else d.get("items",d.get("data",[]))
print(rows[0]["pid"])')"
for to in offboarding terminated; do
  api -X POST "http://localhost:$port/api/workers/$victim/status" -d "{\"to\":\"$to\"}" >/dev/null
done
api -X POST "http://localhost:$port/api/workers/$victim/erase" >/dev/null
stop_service
DB_URL="$SRC_URL" DATABASE_URL="$SRC_URL" "$here/export-erasure-ledger.sh" "$work/ledger.csv" >/dev/null
grep -q "$victim" "$work/ledger.csv" || fail "the erasure is not in the exported ledger"

step "4. refuse a missing ledger and a non-empty target, roll back a failed import, and retry on the same target ($dst)"
create_db "$dst"
if "$here/restore.sh" "$dump" "$DST_URL" "$work/missing-ledger.csv"; then
  fail "restore accepted a missing erasure ledger"
fi
# The empty-target check (WPM-T719): each of these alone must be refused with exit code 3, named
# in the message, and before anything is decrypted or imported.
refused() { # what-the-message-names  sql-to-make-it  sql-to-remove-it
  local status=0
  psql "$DST_URL" -qc "$2" >/dev/null
  "$here/restore.sh" --skip-replay "$dump" "$DST_URL" > "$work/refused.log" 2>&1 || status=$?
  [ "$status" = "3" ] || { cat "$work/refused.log" >&2; fail "a target with a $1 was not refused with exit code 3 (got $status)"; }
  grep -q "refusing: the target database is not empty.*$1" "$work/refused.log" \
    || { cat "$work/refused.log" >&2; fail "the refusal does not name the $1"; }
  psql "$DST_URL" -qc "$3" >/dev/null
  echo "refused: a target with a $1" >&2
}
refused 'table public.drill_t' 'CREATE TABLE drill_t (id int)' 'DROP TABLE drill_t'
refused 'table drill_other.drill_t' 'CREATE SCHEMA drill_other; CREATE TABLE drill_other.drill_t (id int)' 'DROP TABLE drill_other.drill_t; DROP SCHEMA drill_other'
refused 'table public.drill_p' 'CREATE TABLE drill_p (id int) PARTITION BY RANGE (id)' 'DROP TABLE drill_p'
refused 'view public.drill_v' 'CREATE VIEW drill_v AS SELECT 1 AS one' 'DROP VIEW drill_v'
refused 'sequence public.drill_s' 'CREATE SEQUENCE drill_s' 'DROP SEQUENCE drill_s'
refused 'type public.drill_e' "CREATE TYPE drill_e AS ENUM ('a', 'b')" 'DROP TYPE drill_e'
refused 'function public.drill_f' 'CREATE FUNCTION drill_f() RETURNS int LANGUAGE sql AS $$ SELECT 1 $$' 'DROP FUNCTION drill_f()'
# A failed import: an archive whose listing is whole but whose data is cut short, so pg_restore
# makes the tables, starts loading them and then fails. The one transaction must leave nothing.
size="$(wc -c < "$plain" | tr -d ' ')"
head -c "$(( size - 4096 ))" "$plain" > "$work/cut.dump"
pg_restore --list "$work/cut.dump" > /dev/null || fail "the cut removed the archive's listing; cut less"
if "$here/restore.sh" --skip-replay "$work/cut.dump" "$DST_URL" > "$work/failed-restore.log" 2>&1; then
  fail "restore accepted an archive that was cut short"
fi
grep -q '^pg_restore: error' "$work/failed-restore.log" || { cat "$work/failed-restore.log" >&2; fail "the cut archive was refused before the import started"; }
remaining="$(psql "$DST_URL" -Atc "select count(*) from pg_class c join pg_namespace n on n.oid = c.relnamespace where n.nspname !~ '^pg_' and n.nspname <> 'information_schema'")"
[ "$remaining" = "0" ] || fail "the failed import left $remaining relations in the target"
echo "a failed import left nothing behind: $(grep -m1 '^pg_restore: error' "$work/failed-restore.log")" >&2
t0="$(date +%s)"
"$here/restore.sh" --skip-replay "$dump" "$DST_URL" > "$work/skip-restore.log" 2>&1 || { cat "$work/skip-restore.log" >&2; fail "the restore failed"; }
restore_secs=$(( $(date +%s) - t0 ))
sed 's/^/   /' "$work/skip-restore.log" >&2
grep -q 'erasures were NOT replayed' "$work/skip-restore.log" || fail "--skip-replay did not warn that erasures were not replayed"

step "5. the restored database matches the backup"
checksums "$DST_URL" > "$work/after.sums"
if ! diff -u "$work/before.sums" "$work/after.sums" >&2; then fail "a restored table differs from the backup"; fi
echo "all $tables tables match (row checksums)" >&2
applied_src="$(psql "$SRC_URL" -Atc 'select count(*) from _sqlx_migrations')"
applied_dst="$(psql "$DST_URL" -Atc 'select count(*) from _sqlx_migrations')"
[ "$applied_src" = "$applied_dst" ] || fail "migrations differ: $applied_src vs $applied_dst"
echo "$applied_dst migrations recorded" >&2
chain_after="$(DB_URL="$DST_URL" DATABASE_URL="$DST_URL" "$WORKFORCE_PLANNING_MANAGEMENT_BIN" task verify_audit_chain 2>/dev/null | tail -1)" \
  || fail "the restored audit chain is broken: $chain_after"
[ "$chain_before" = "$chain_after" ] || fail "the audit chain differs after the restore: $chain_before vs $chain_after"
echo "audit chain intact and identical after the restore: $chain_after" >&2
back="$(psql "$DST_URL" -Atc "select count(*) from workers where pid = '$victim' and display_name <> '[erased]'")"
[ "$back" = "1" ] || fail "expected the erased person to be back in the restored copy"
echo "the person erased after the backup is back (as expected before the replay)" >&2

step "6. restore again as an operator would: restore.sh replays the exported ledger itself ($rep)"
create_db "$rep"
# Neither of these makes a target non-empty: what an extension owns, and a schema with nothing in it.
psql "$REP_URL" -qc 'CREATE EXTENSION hstore' -c 'CREATE SCHEMA drill_empty' >/dev/null
# As deployment.md says: the roles first, the restore as the migrator (so it owns the tables), then the roles' grants again.
# Reserve both names atomically. Another drill may have started since preflight.
psql "$ADMIN_DATABASE_URL" -X -v ON_ERROR_STOP=1 -qc "CREATE ROLE wpm_migrator LOGIN; CREATE ROLE wpm_app LOGIN"
made_roles=1
roles_sql "$REP_URL"
REP_MIGRATOR_URL="$(as_role "$REP_URL" wpm_migrator "$MIGRATOR_PW")"
REP_APP_URL="$(as_role "$REP_URL" wpm_app "$APP_PW")"
# APP_ENV is unset for this one so the replay runs as restore.sh runs it by default (production).
# Production refuses to run unnamed (WPM-R277), so without a name nothing may be imported.
status=0
env -u APP_ENV -u WORKFORCE_PLANNING_MANAGEMENT_DEPLOYMENT_ID "$here/restore.sh" "$dump" "$REP_URL" "$work/ledger.csv" > "$work/unnamed-restore.log" 2>&1 || status=$?
[ "$status" = "2" ] || { cat "$work/unnamed-restore.log" >&2; fail "an unnamed production restore was not refused with exit code 2 (got $status)"; }
# WPM-R335. An inherited URL must not redirect the replay to the comparison copy.
env -u APP_ENV DB_URL="$DST_URL" DB_URL_FILE="$work/missing-url" WORKFORCE_PLANNING_MANAGEMENT_DEPLOYMENT_ID=drill "$here/restore.sh" "$dump" "$REP_MIGRATOR_URL" "$work/ledger.csv" > "$work/replay-restore.log" 2>&1 \
  || { cat "$work/replay-restore.log" >&2; fail "the restore with its replay failed"; }
grep -v '^{' "$work/replay-restore.log" | sed 's/^/   /' >&2
grep -q '^erasures replayed$' "$work/replay-restore.log" || fail "restore.sh did not say it replayed the erasures"
gone="$(psql "$REP_URL" -Atc "select count(*) from workers where pid = '$victim' and display_name = '[erased]' and salary_minor is null")"
[ "$gone" = "1" ] || fail "restore.sh's replay did not erase the person again"
[ "$(psql "$DST_URL" -Atc "select count(*) from workers where pid = '$victim' and display_name <> '[erased]'")" = "1" ] \
  || fail "replay changed the comparison database"
echo "erased again, by restore.sh's own replay" >&2
grep -q '^NEXT: run postgres-roles/roles.sql' "$work/replay-restore.log" || fail "restore.sh did not say that the roles are still to be applied"
roles_sql "$REP_URL"
owner="$(psql "$REP_URL" -Atc "select tableowner from pg_tables where schemaname = 'public' and tablename = 'workers'")"
[ "$owner" = "wpm_migrator" ] || fail "the restored tables belong to $owner, so wpm_migrator could not migrate them"

step "7. the real service, as its own user, on the restored and replayed database"
# Production does not migrate at start, and wpm_app could not: so neither does this.
start_service "$REP_APP_URL" false
[ "$(psql "$REP_APP_URL" -Atc "select current_user || ' ' || has_table_privilege('audit_logs', 'UPDATE')")" = "wpm_app false" ] \
  || fail "the service's user can change the audit trail"
posture="$(api "http://localhost:$port/_posture")"
echo "posture: $posture" >&2
code="$(curl -s -o /dev/null -w '%{http_code}' "http://localhost:$port/api/workers/$victim")"
[ "$code" = "404" ] || fail "the erased person should be a 404, got $code"
count="$(api "http://localhost:$port/api/workers" | python3 -c '
import json,sys
d=json.load(sys.stdin); rows=d if isinstance(d,list) else d.get("items",d.get("data",[]))
print(len(rows))')"
[ "$count" -ge 1 ] || fail "the restored service lists no workers"
echo "the service lists $count workers (the source had $src_workers before the erasure)" >&2
kept="$(api "http://localhost:$port/api/workers?status=active" | python3 -c '
import json,sys
d=json.load(sys.stdin); rows=d if isinstance(d,list) else d.get("items",d.get("data",[]))
print(rows[0]["pid"])')"
api -X POST "http://localhost:$port/api/workers/$kept/status" -d '{"to":"offboarding"}' >/dev/null || fail "the service cannot write as wpm_app"
echo "wpm_app reads and writes, and cannot change the audit trail" >&2
stop_service
# The export that runs every few minutes, pointed at a database whose ledger is older than the file: the file must survive.
cp "$work/ledger.csv" "$work/ledger.before"
status=0
DB_URL="$DST_URL" DATABASE_URL="$DST_URL" "$here/export-erasure-ledger.sh" "$work/ledger.csv" > "$work/export.log" 2>&1 || status=$?
[ "$status" = "3" ] || { cat "$work/export.log" >&2; fail "the export replaced a ledger that held more than the database (exit $status)"; }
cmp -s "$work/ledger.csv" "$work/ledger.before" || fail "the refused export changed the ledger"
DB_URL="$REP_URL" DATABASE_URL="$REP_URL" "$here/export-erasure-ledger.sh" "$work/ledger.csv" >/dev/null || fail "the export is still refused after the replay"
echo "the ledger export keeps erasures the database has lost, and goes through after the replay" >&2

printf '\nDRILL PASSED: restore took %s seconds; %s tables, %s migrations, erasure replayed.\n' \
  "$restore_secs" "$tables" "$applied_dst"
printf 'Compare the restore time with the recovery time target in spec/operations/backup-and-restore.md.\n'

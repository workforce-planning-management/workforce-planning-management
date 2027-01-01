#!/usr/bin/env bash
# Restore a backup into an EMPTY database, then replay erasures (WPM-R89).
#
#   WORKFORCE_PLANNING_MANAGEMENT_BIN=/path/to/workforce-planning-management \
#     scripts/restore.sh DUMP TARGET_DATABASE_URL [LEDGER_FILE]
#
# - Refuses a target that is not empty: any table, view, sequence, type or function outside the
#   system schemas, in public or any other schema. What an installed extension owns is not counted,
#   and neither is a schema with nothing in it (exit code 3, and it names what it found).
# - Verifies DUMP.sha256 when it is there.
# - A DUMP ending .enc is an encrypted backup (WPM-R117): set WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE to its key file.
#   The .hmac tag is checked first (a wrong key or a damaged or altered file is named as such),
#   then it is decrypted straight into pg_restore: the plaintext is written to no file.
#   A backup made by the backup.sh of release v0.1.5 or earlier (before 2026-11-30) carries a tag
#   in an older format. This script REFUSES it (exit code 4) and says so: restore it with the
#   restore.sh of that release, as spec/operations/upgrade-and-migration.md describes (WPM-T718).
# - Replays erasures before you start the service. WORKFORCE_PLANNING_MANAGEMENT_BIN is required for that;
#   pass --skip-replay as the first argument to restore without it (the script
#   then says loudly that erased people may have come back). In production (the default here) set
#   WORKFORCE_PLANNING_MANAGEMENT_DEPLOYMENT_ID too: the name of the deployment the backup came from.
# - Where the service connects as its own user (postgres-roles/roles.sql, WPM-R123), a backup holds no grants, so: run roles.sql on the
#   empty database, give this script TARGET_DATABASE_URL as wpm_migrator, which then owns the tables, and run roles.sql again after it.
#   The script ends by saying so when wpm_app exists on the server and cannot use what was restored (WPM-T800).
# - LEDGER_FILE is an export from scripts/export-erasure-ledger.sh; without it
#   only the ledger inside the dump is replayed.
set -euo pipefail

skip=0
if [ "${1:-}" = "--skip-replay" ]; then skip=1; shift; fi
dump="${1:?usage: restore.sh [--skip-replay] DUMP TARGET_DATABASE_URL [LEDGER_FILE]}"
target="${2:?usage: restore.sh [--skip-replay] DUMP TARGET_DATABASE_URL [LEDGER_FILE]}"
ledger="${3:-}"

# WPM-R335. The archive and replay must agree even in a configured service shell.
unset DB_URL_FILE DATABASE_URL_FILE

# Check the replay inputs before importing the archive.
if [ "$skip" != "1" ]; then
  : "${WORKFORCE_PLANNING_MANAGEMENT_BIN:?set WORKFORCE_PLANNING_MANAGEMENT_BIN to the service binary so erasures can be replayed (or pass --skip-replay)}"
  if [ -n "$ledger" ] && { [ ! -f "$ledger" ] || [ ! -r "$ledger" ]; }; then
    echo "refusing: cannot read erasure ledger $ledger" >&2
    exit 2
  fi
  # In production the service refuses to run unnamed (WPM-R277), the replay included: say so before the import.
  if [ "${APP_ENV:-production}" = "production" ] && [ -z "${WORKFORCE_PLANNING_MANAGEMENT_DEPLOYMENT_ID:-}" ]; then
    echo "refusing: set WORKFORCE_PLANNING_MANAGEMENT_DEPLOYMENT_ID to the name of the deployment this backup came from, so erasures can be replayed" >&2
    exit 2
  fi
fi

if [ -f "$dump.sha256" ]; then
  dir="$(dirname "$dump")"
  if command -v sha256sum >/dev/null 2>&1; then
    (cd "$dir" && sha256sum --check "$(basename "$dump").sha256" >&2)
  else
    (cd "$dir" && shasum -a 256 --check "$(basename "$dump").sha256" >&2)
  fi
else
  echo "warning: no $dump.sha256; the dump's integrity is not checked" >&2
fi

# Refuse a non-empty target before decrypting any personal data to disk.
# Empty means no relation, type or routine in any schema but the system ones (WPM-T719). Members of
# an installed extension are left out (the archive brings none, and a platform may install its own),
# as are objects PostgreSQL makes for another object (an identity column's sequence, a range type's
# constructor), which their owner already stands for. A schema with nothing in it is not counted.
found="$(psql -X -At -v ON_ERROR_STOP=1 "$target" <<'SQL'
with ns as (
  select oid, nspname from pg_namespace
  where nspname !~ '^pg_' and nspname <> 'information_schema'
), owned as (
  -- A partitioned table depends internally on its own key columns; that is not ownership.
  select classid, objid from pg_depend
  where deptype = 'e' or (deptype = 'i' and not (refclassid = classid and refobjid = objid))
), objects as (
  select case c.relkind when 'v' then 'view' when 'm' then 'materialized view' when 'S' then 'sequence'
           when 'f' then 'foreign table' else 'table' end as kind, ns.nspname, c.relname as name
  from pg_class c join ns on ns.oid = c.relnamespace
  where c.relkind in ('r', 'p', 'v', 'm', 'S', 'f')
    and not exists (select 1 from owned o where o.classid = 'pg_class'::regclass and o.objid = c.oid)
  union all
  select 'type', ns.nspname, t.typname
  from pg_type t join ns on ns.oid = t.typnamespace
  where (t.typtype in ('e', 'd', 'r')
         or (t.typtype = 'b' and not exists (select 1 from pg_type el where el.typarray = t.oid))
         or (t.typtype = 'c' and exists (select 1 from pg_class c where c.oid = t.typrelid and c.relkind = 'c')))
    and not exists (select 1 from owned o where o.classid = 'pg_type'::regclass and o.objid = t.oid)
  union all
  select case p.prokind when 'p' then 'procedure' when 'a' then 'aggregate' else 'function' end, ns.nspname, p.proname
  from pg_proc p join ns on ns.oid = p.pronamespace
  where not exists (select 1 from owned o where o.classid = 'pg_proc'::regclass and o.objid = p.oid)
)
select format('%s %I.%I', kind, nspname, name) from objects order by 1;
SQL
)"
if [ -n "$found" ]; then
  count="$(printf '%s\n' "$found" | grep -c .)"
  shown="$(printf '%s\n' "$found" | head -n 10 | paste -sd ';' - | sed 's/;/; /g')"
  [ "$count" -gt 10 ] && shown="$shown; and $(( count - 10 )) more"
  echo "refusing: the target database is not empty. It has $count object(s) that no extension owns: $shown. Restore into an empty database" >&2
  exit 3
fi

# An encrypted backup: check the tag first; it is then decrypted into pg_restore, never to a file.
encrypted=0
case "$dump" in
  *.enc)
    : "${WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE:?this backup is encrypted: set WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE to its key file}"
    [ -r "$WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE" ] || { echo "WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE is not a readable file" >&2; exit 2; }
    [ -f "$dump.hmac" ] || { echo "refusing: $dump.hmac is missing, so the file cannot be checked before it is decrypted" >&2; exit 4; }
    tag=0
    python3 - "$WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE" "$dump" "$dump.hmac" <<'PY' || tag=$?
import hashlib, hmac, sys

key_path, enc_path, hmac_path = sys.argv[1], sys.argv[2], sys.argv[3]
with open(key_path, "rb") as kf:
    passphrase = kf.readline().rstrip(b"\r\n")
with open(hmac_path, "r", encoding="utf-8") as hf:
    expected = hf.read().strip()
with open(enc_path, "rb") as ef:
    header = ef.read(16)
    if len(header) < 16 or header[:8] != b"Salted__":
        sys.exit(4)
    salt = header[8:16]
    mac_key = hashlib.pbkdf2_hmac(
        "sha256", b"wpm-backup-mac:" + passphrase, salt, 600_000, dklen=32
    )
    mac = hmac.new(mac_key, header, hashlib.sha256)
    while True:
        chunk = ef.read(65536)
        if not chunk:
            break
        mac.update(chunk)
if hmac.compare_digest(expected, mac.hexdigest()):
    sys.exit(0)
# The tag is not the current one. Work out whether it is the tag backup.sh wrote before 2026-11-30
# (release v0.1.5 and earlier: HMAC-SHA256 of the whole file, keyed by one SHA-256 of the
# passphrase), ONLY to name the cause. The backup is refused either way (WPM-T718).
old_key = hashlib.sha256(b"wpm-backup-mac:" + passphrase).digest()
old = hmac.new(old_key, digestmod=hashlib.sha256)
with open(enc_path, "rb") as ef:
    while True:
        chunk = ef.read(65536)
        if not chunk:
            break
        old.update(chunk)
sys.exit(5 if hmac.compare_digest(expected, old.hexdigest()) else 4)
PY
    if [ "$tag" = "5" ]; then
      echo "refusing: this backup carries the tag format that backup.sh wrote before 2026-11-30 (release v0.1.5 and earlier). The key is the right one and the file matches that older tag, but this script accepts only the current format" >&2
      echo "To restore it, use the restore.sh of the release that made it, with the same arguments:" >&2
      echo "  git show v0.1.5:scripts/restore.sh > restore-v0.1.5.sh && bash restore-v0.1.5.sh …" >&2
      echo "then take a new backup with the current backup.sh. See spec/operations/upgrade-and-migration.md, \"Encrypted backups made before 2026-11-30\"." >&2
      exit 4
    elif [ "$tag" != "0" ]; then
      echo "refusing: the tag does not match. Either this is not the key for this backup, or the file was damaged or altered" >&2
      echo "(A backup made before 2026-11-30, by release v0.1.5 or earlier, has an older tag format that this script also refuses: see spec/operations/upgrade-and-migration.md.)" >&2
      exit 4
    fi
    encrypted=1
    ;;
  *) echo "warning: restoring an unencrypted backup" >&2 ;;
esac

start="$(date +%s)"
restore=(pg_restore --no-owner --no-privileges --single-transaction --dbname "$target")
if [ "$encrypted" = "1" ]; then
  openssl enc -d -aes-256-cbc -pbkdf2 -iter 600000 -pass "file:$WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE" -in "$dump" | "${restore[@]}"
else
  "${restore[@]}" "$dump"
fi
echo "restored in $(( $(date +%s) - start )) seconds" >&2

# The service's own user, when the server has one: it needs its grants, and must not be able to rewrite the audit trail (WPM-T800).
check_roles() {
  local wrong
  wrong="$(psql -X -At -v ON_ERROR_STOP=1 "$target" <<'SQL'
select concat_ws('; ',
  case when exists (select 1 from pg_tables where schemaname = 'public'
                     and not has_table_privilege('wpm_app', format('%I.%I', schemaname, tablename), 'SELECT'))
       then 'wpm_app cannot read every table, so the service will not work' end,
  case when has_table_privilege('wpm_app', 'public.audit_logs', 'UPDATE') or has_table_privilege('wpm_app', 'public.audit_logs', 'DELETE')
       then 'wpm_app may change the audit trail' end)
where exists (select 1 from pg_roles where rolname = 'wpm_app') and to_regclass('public.audit_logs') is not null;
SQL
)" || { echo "warning: could not check the grants of wpm_app" >&2; return 0; }
  if [ -n "$wrong" ]; then
    echo "NEXT: run postgres-roles/roles.sql on this database as an administrator before you start the service: $wrong." >&2
  fi
}

if [ "$skip" = "1" ]; then
  check_roles
  echo "WARNING: erasures were NOT replayed. Anyone erased after this backup is back." >&2
  echo "Run: env -u DB_URL_FILE -u DATABASE_URL_FILE DB_URL=… DATABASE_URL=… \$WORKFORCE_PLANNING_MANAGEMENT_BIN task replay_erasures [file:LEDGER_FILE] before starting the service." >&2
  exit 0
fi
args=()
[ -n "$ledger" ] && args+=("file:$ledger")
# A backup from an older release holds an older schema, which this binary's replay cannot work on (WPM-R89). Say so and stop:
# whether to migrate or to run the release that made the backup (a rollback) is the operator's to decide.
migrations="$(DB_URL="$target" DATABASE_URL="$target" APP_ENV="${APP_ENV:-production}" "$WORKFORCE_PLANNING_MANAGEMENT_BIN" db status)" || {
  status=$?
  echo "Archive restored. Keep the service offline. Its migrations could not be read: correct the error, then run db status, db migrate if any is pending, and task replay_erasures with the original replay arguments." >&2
  exit "$status"
}
pending="$(awk -F '\t' '$2 == "pending"' <<< "$migrations" | grep -c . || true)"
if [ "$pending" != "0" ]; then
  echo "Archive restored, but $pending migration(s) are pending: the backup is from an older release. Erasures were NOT replayed. Keep the service offline." >&2
  echo "To go on with this release: run db migrate, then task replay_erasures with the original replay arguments${ledger:+ (file:$ledger)}, both with DB_URL and DATABASE_URL set to the restored database. To go back to the release that made the backup, restore with its binary." >&2
  check_roles
  exit 5
fi
DB_URL="$target" DATABASE_URL="$target" APP_ENV="${APP_ENV:-production}" \
  "$WORKFORCE_PLANNING_MANAGEMENT_BIN" task replay_erasures ${args[@]+"${args[@]}"} || {
  status=$?
  echo "Archive restored. Keep the service offline. Correct the error and rerun task replay_erasures with the original replay arguments." >&2
  exit "$status"
}
echo "erasures replayed" >&2
check_roles

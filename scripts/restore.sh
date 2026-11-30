#!/usr/bin/env bash
# Restore a backup into an EMPTY database, then replay erasures (WPM-R89).
#
#   WORKFORCE_PLANNING_MANAGEMENT_BIN=/path/to/workforce-planning-management \
#     scripts/restore.sh DUMP TARGET_DATABASE_URL [LEDGER_FILE]
#
# - Refuses a target that already has tables.
# - Verifies DUMP.sha256 when it is there.
# - A DUMP ending .enc is an encrypted backup (WPM-R117): set WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE to its key file.
#   The .hmac tag is checked first (a wrong key or a damaged or altered file is named as such),
#   then it is decrypted into a private temporary directory that is removed on exit.
# - Replays erasures before you start the service. WORKFORCE_PLANNING_MANAGEMENT_BIN is required for that;
#   pass --skip-replay as the first argument to restore without it (the script
#   then says loudly that erased people may have come back).
# - LEDGER_FILE is an export from scripts/export-erasure-ledger.sh; without it
#   only the ledger inside the dump is replayed.
set -euo pipefail

skip=0
if [ "${1:-}" = "--skip-replay" ]; then skip=1; shift; fi
dump="${1:?usage: restore.sh [--skip-replay] DUMP TARGET_DATABASE_URL [LEDGER_FILE]}"
target="${2:?usage: restore.sh [--skip-replay] DUMP TARGET_DATABASE_URL [LEDGER_FILE]}"
ledger="${3:-}"

# Check the replay inputs before importing the archive.
if [ "$skip" != "1" ]; then
  : "${WORKFORCE_PLANNING_MANAGEMENT_BIN:?set WORKFORCE_PLANNING_MANAGEMENT_BIN to the service binary so erasures can be replayed (or pass --skip-replay)}"
  if [ -n "$ledger" ] && { [ ! -f "$ledger" ] || [ ! -r "$ledger" ]; }; then
    echo "refusing: cannot read erasure ledger $ledger" >&2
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
tables="$(psql "$target" -Atc "select count(*) from information_schema.tables where table_schema = 'public'")"
if [ "$tables" != "0" ]; then
  echo "refusing: the target database already has $tables tables; restore into an empty database" >&2
  exit 3
fi

# An encrypted backup: check the tag, then decrypt to a private temporary file.
work=""
cleanup() { if [ -n "$work" ]; then rm -rf "$work"; fi; return 0; }
trap cleanup EXIT
restore_from="$dump"
case "$dump" in
  *.enc)
    : "${WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE:?this backup is encrypted: set WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE to its key file}"
    [ -r "$WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE" ] || { echo "WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE is not a readable file" >&2; exit 2; }
    [ -f "$dump.hmac" ] || { echo "refusing: $dump.hmac is missing, so the file cannot be checked before it is decrypted" >&2; exit 4; }
    if ! python3 - "$WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE" "$dump" "$dump.hmac" <<'PY'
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
if not hmac.compare_digest(expected, mac.hexdigest()):
    sys.exit(4)
PY
    then
      echo "refusing: the tag does not match. Either this is not the key for this backup, or the file was damaged or altered" >&2
      exit 4
    fi
    umask 077
    work="$(mktemp -d)"
    restore_from="$work/restore.dump"
    openssl enc -d -aes-256-cbc -pbkdf2 -iter 600000 -pass "file:$WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE" -in "$dump" -out "$restore_from"
    ;;
  *) echo "warning: restoring an unencrypted backup" >&2 ;;
esac

start="$(date +%s)"
pg_restore --no-owner --no-privileges --single-transaction --dbname "$target" "$restore_from"
echo "restored in $(( $(date +%s) - start )) seconds" >&2

if [ "$skip" = "1" ]; then
  echo "WARNING: erasures were NOT replayed. Anyone erased after this backup is back." >&2
  echo "Run: DATABASE_URL=… \$WORKFORCE_PLANNING_MANAGEMENT_BIN task replay_erasures [file:LEDGER_FILE] before starting the service." >&2
  exit 0
fi
args=()
[ -n "$ledger" ] && args+=("file:$ledger")
DATABASE_URL="$target" APP_ENV="${APP_ENV:-production}" "$WORKFORCE_PLANNING_MANAGEMENT_BIN" task replay_erasures ${args[@]+"${args[@]}"} || {
  status=$?
  echo "Archive restored. Keep the service offline. Correct the error and rerun task replay_erasures with the original replay arguments." >&2
  exit "$status"
}
echo "erasures replayed" >&2

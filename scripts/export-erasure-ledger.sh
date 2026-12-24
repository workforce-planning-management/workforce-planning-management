#!/usr/bin/env bash
# Copy the erasure ledger out of the database (WPM-R89, WPM-D63).
#
#   DATABASE_URL=postgres://… scripts/export-erasure-ledger.sh FILE
#
# The ledger holds only a pid and a time per erasure. A restore brings back the
# ledger as of the backup, so an erasure made after the backup is lost with the
# database unless the ledger is kept elsewhere. Run this every few minutes (cron
# or a timer), write FILE somewhere off the database host, and give it to
# `replay_erasures file:FILE` after a restore. The write is atomic.
#
# It never forgets an erasure: when FILE holds a person that the database's ledger does not, FILE is left as it is and the exit
# code is 3 (WPM-T800). That is the state after a restore and before the replay, when FILE is the only record of those erasures.
# Replay them and the next export goes through. For another deployment, use another FILE.
set -euo pipefail

: "${DATABASE_URL:?set DATABASE_URL}"
file="${1:?usage: export-erasure-ledger.sh FILE}"
umask 077
tmp="$(mktemp "${file}.XXXXXX")"
trap 'rm -f "$tmp"' EXIT
{
  echo "# erasure ledger exported $(date -u +%Y-%m-%dT%H:%M:%SZ): pid,time"
  psql "$DATABASE_URL" -Atc "COPY (
      SELECT worker_pid,
             to_char(erased_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"+00:00\"')
      FROM erasure_ledger ORDER BY erased_at
    ) TO STDOUT WITH (FORMAT csv)"
} > "$tmp"
pids() { sed -e '/^#/d' -e '/^[[:space:]]*$/d' -e 's/[[:space:],].*//' "$1" | tr 'A-F' 'a-f' | sort -u; }
if [ -e "$file" ]; then
  lost="$(comm -23 <(pids "$file") <(pids "$tmp") | wc -l | tr -d ' ')"
  if [ "$lost" -gt 0 ]; then
    echo "refusing: $file holds $lost erasure(s) that this database's ledger does not, so it was not replaced. After a restore, run the replay first: task replay_erasures file:$file" >&2
    exit 3
  fi
fi
mv "$tmp" "$file"
trap - EXIT
echo "$file"

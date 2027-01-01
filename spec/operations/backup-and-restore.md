# Backup and restore (WPM-R89)

> ⚠️ **Demo software.** These are the backup arrangements the repository can prove.
> A deployer sets their own targets, owns the storage, and rehearses the restore.

## The audit chain across a backup (WPM-R115)

Record the audit trail's head hash with each backup (`cargo run -- task verify_audit_chain` prints it) and keep
it with your records, not in the database. After a restore, run the task again: the chain must be intact and
the head must match the one you recorded for that backup. The restore drill does this on every run.

## Targets

| | What the scripts here achieve | What a deployer can reach by adding WAL archiving |
| --- | --- | --- |
| **Recovery point objective (RPO)**: the most data you can lose | **24 hours** with one nightly backup. Run it more often to shorten this; the erasure ledger (below) is exported every few minutes whatever the backup interval. | **15 minutes**, with continuous WAL archiving and point-in-time recovery. Documented below, **not scripted or tested here**. |
| **Recovery time objective (RTO)**: how long until the service is back | **4 hours** target for a database of this size (a seeded demo restores in well under a minute; the target allows for fetching the backup, restoring, replaying, and checking). The drill prints the time the restore step took, so the figure can be compared. | The same, plus the time to replay WAL. |

A target is a statement of intent. The only measured number is what the restore
drill prints each run, and the drill runs on a tiny database. **A deployer must
rehearse with a copy of their own data** and replace these figures with measured
ones.

## What is backed up

The whole PostgreSQL database: every record, the audit log, the erasure ledger and the
migration history. Nothing else holds state: the service keeps no files, and the UI
holds no data. **Secrets are not in the dump** (the token keys, `WORKFORCE_PLANNING_MANAGEMENT_CURSOR_KEY`,
and SMTP credentials are environment): keep them in the deployer's own secret store.

## The scripts

```sh
# One time: a key, kept APART from the backups (a secrets manager, a second person's safe).
( umask 077; openssl rand -base64 48 > backup.key )

# Nightly (cron or a timer). Encrypted as it is written; output off the database host.
WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE=/path/to/backup.key DATABASE_URL=postgres://… scripts/backup.sh /path/to/backups

# Every few minutes: copy the erasure ledger out of the database.
DATABASE_URL=postgres://… scripts/export-erasure-ledger.sh /path/off-host/erasure-ledger.csv

# After a loss: the roles on an EMPTY database, restore as wpm_migrator, replay erasures (restore.sh does), the roles' grants, then start.
psql "$ADMIN_DATABASE_URL" -v migrator_password=… -v runtime_password=… -f postgres-roles/roles.sql    # on new_database
WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE=/path/to/backup.key WORKFORCE_PLANNING_MANAGEMENT_BIN=/path/to/workforce-planning-management \
  scripts/restore.sh /path/to/backups/wpm-…dump.enc postgres://wpm_migrator:…@…/new_database \
  /path/off-host/erasure-ledger.csv
psql "$ADMIN_DATABASE_URL" -v migrator_password=… -v runtime_password=… -f postgres-roles/roles.sql    # again
```

- `backup.sh` and `export-erasure-ledger.sh` choose the database as the service does: `DB_URL`, else `DATABASE_URL`
  (WPM-R335). When both are set and their values differ, the script refuses (exit code 2) and reads neither.
  Instead of either, `DB_URL_FILE` may name a file that holds the address (WPM-T920), read as the service reads it: it is
  refused (exit code 2) beside `DB_URL` or `DATABASE_URL`, and when the file cannot be read or holds nothing.
- `backup.sh`: **encrypted by default** (WPM-R117). It refuses to run without `WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE` unless
  `WORKFORCE_PLANNING_MANAGEMENT_BACKUP_ALLOW_PLAINTEXT=1` accepts an unencrypted backup (and then warns). The dump is piped straight into
  AES-256-CBC with a PBKDF2 key from the key file's first line (at least 32 characters), so **the plaintext
  never touches the disk**. Beside the `.dump.enc` it writes a `.sha256` and a `.hmac` (HMAC-SHA256 over the
  ciphertext, with a separate key derived from the same passphrase). A backup without its key is unreadable, and
  a key kept beside its backups protects nothing; losing the key loses the backup. The cipher is the `openssl`
  in your path, chosen because every host has it and the dump is large; it is not authenticated encryption, which
  is why the tag is checked first. Use your platform's encrypted storage or a key management service as well.
- Also: custom-format `pg_dump` (no owners or grants, so it restores under any
  role), owner-only permissions, a `.sha256` file, and **backups older than
  `BACKUP_RETENTION_DAYS` (default 35 calendar days) are deleted**, so that a person's
  erased data does not live on in old backups indefinitely.
- `restore.sh` checks the checksum when supplied. For an encrypted archive it also checks the `.hmac` tag
  with `WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE` before decrypting straight into `pg_restore`: the plaintext
  is written to no file, as `backup.sh` writes none. A tag mismatch reports a wrong key or a damaged or altered file and exits with code 4.
  **A backup made before 2026-11-30** (by the `backup.sh` of release v0.1.5 or earlier) has a tag in an older
  format. `restore.sh` refuses it with code 4 and, when the key is the right one, says that this is the cause;
  restore it with that release's `restore.sh` and take a new backup, as the
  [upgrade guide](upgrade-and-migration.md#encrypted-backups-made-before-2026-11-30-wpm-t718) describes (WPM-T718).
- `restore.sh` refuses a target that is not empty, with exit code 3, before it decrypts anything, and names
  what it found (the first ten). Not empty means any table, view, materialized view, sequence, foreign table,
  type, function, procedure or aggregate outside the system schemas, in `public` or in any other schema
  (WPM-T719). Not counted: what an installed extension owns (a platform may install its own), and a schema with
  nothing in it. The archive import runs in one database transaction. If it fails, correct the cause and retry
  on the same target.
- With `APP_ENV` unset or `production`, `restore.sh` refuses with exit code 2, before the import, when the replay is to run and
  `WORKFORCE_PLANNING_MANAGEMENT_DEPLOYMENT_ID` is not set: the replay starts the service, which does not start unnamed in
  production (WPM-R277). Set it to the name the deployment already has.
- **A backup from an older release is not replayed into.** After the import, `restore.sh` asks the binary for its migrations
  (`db status`). If any is pending it says so, replays nothing and exits with code 5: run `db migrate` and then
  `task replay_erasures` as below, or, to go back to the release that made the backup, restore with that release's binary.
  It never migrates by itself.
- Erasure replay follows a successful import and requires `WORKFORCE_PLANNING_MANAGEMENT_BIN`. A supplied ledger
  must be a readable file before the import starts. The replay uses the import target even if the shell already
  sets a database address or points to a file containing one (WPM-R335). An explicit `--skip-replay` prints a warning.
  If replay fails after import, keep the service offline, correct the error, and rerun the replay on the restored
  database. Use the same ledger file, or omit the file argument if replaying only the database ledger:

  ```sh
  restored=postgres://…/new_database
  env -u DB_URL_FILE -u DATABASE_URL_FILE DB_URL="$restored" DATABASE_URL="$restored" \
    "$WORKFORCE_PLANNING_MANAGEMENT_BIN" task replay_erasures file:/path/off-host/erasure-ledger.csv
  ```
- **The database's roles** (WPM-R123, WPM-T800). A backup holds no owners and no grants, so where the service connects as its own user
  the restore needs `postgres-roles/roles.sql` twice: before it, so that `wpm_migrator` may create the tables and own them (a later
  migration needs that), and after it, because what is restored gives `wpm_app` more than it may have on the audit trail. When the
  server has the role `wpm_app` and it cannot read a table, or can change the audit trail, `restore.sh` ends with `NEXT: run
  postgres-roles/roles.sql …` and the reason. Without the roles, give `restore.sh` the one user you have and skip both runs.
- `export-erasure-ledger.sh` **refuses to forget an erasure** (exit code 3, WPM-T800): when the file holds a person that the database's
  ledger does not, the file is left as it is. That is the state between a restore and its replay, when the file is the only record.
  Alert on that exit code; after the replay the next export goes through.
- `restore-drill.sh`: the whole loop on scratch databases; see below.

## Why erasures need replaying (WPM-D63)

A person erased on Tuesday must not reappear because the service was restored from
Monday's backup. The ledger records the pid and time of each erasure and is part of the
database, so a restore brings back the ledger *as of the backup*, which lacks Tuesday.
So:

1. `export-erasure-ledger.sh` copies the ledger to a file **outside** the database every
   few minutes (it holds only a pid and a time per erasure; the pid no longer identifies
   anyone).
2. After a restore, `task replay_erasures file:LEDGER.csv` adds those entries and erases
   each person again, using the same statements as the live erasure. It is idempotent and
   must run **before the service accepts traffic**.
3. With WAL archiving and point-in-time recovery to the moment of failure, the restored
   ledger is already complete and the file is a second check.

Backups are deleted after 35 calendar days by default; keep the exported ledger for at
least as long as the longest-kept backup.

## Idempotency replay cleanup after downtime or restore (WPM-R132, WPM-T669)

Idempotency replay copies (`idempotency_keys`) can hold response bodies containing personal data and have a
keep period of **1 calendar day**. An hourly scheduled `idempotency_purge` task deletes expired rows when
nobody is calling, and `GET /metrics.prom` exposes `idempotency_cleanup_lag_seconds` (seconds the oldest
expired row has waited past its deadline, carrying no caller, key or response data).

- **Downtime and restore deadline:** after a database restore or an outage longer than **1 calendar day**,
  run `cargo run -- task idempotency_purge` after `task replay_erasures` and **before reopening traffic**,
  so stale replay copies restored from the backup are removed immediately rather than waiting for the next
  hourly tick.
- **Monitoring target:** alert if `idempotency_cleanup_lag_seconds` exceeds **7,200 seconds (2 hours)** on a
  running deployment (two missed hourly purges).

## The restore drill

`scripts/restore-drill.sh` and the `restore-drill` CI job (every push). It:

1. migrates and seeds a scratch database;
2. backs it up and records a row checksum for **every table**;
3. starts the service, then terminates and **erases a worker after the backup**, and
   exports the ledger as the cron job would;
4. checks `restore.sh` refuses a missing ledger and refuses each kind of non-empty target by name (a table in
   `public`, a table in another schema, a partitioned table, a view, a sequence, a type, a function); cuts an
   unencrypted archive short so that its import fails part way, and checks the failed import left nothing in
   the target; then restores the backup into that same database with `--skip-replay`, and checks the warning;
5. checks every restored table's checksum equals the backup's, that all migrations are
   recorded, and that the erased person is back (the problem being solved);
6. checks a production restore with no deployment name is refused, then restores the backup again as an operator would, with
   the name, the exported ledger and `APP_ENV` unset, so that
   **`restore.sh` itself replays the erasures** (WPM-T719), into a database that already holds an extension
   and an empty schema (neither makes a target non-empty), and checks the person is erased again. This restore runs as `wpm_migrator`
   between two runs of `roles.sql`, and `restore.sh` must say that the second is still to come (WPM-T800);
7. starts the real service on that restored and replayed database **as `wpm_app`**, and checks that it answers, with the
   erased person a `404`, that it can write, and that it cannot change the audit trail; then checks that the ledger export refuses to
   replace the ledger from a database that has lost an erasure, and goes through on the replayed one.

It makes the two roles and drops them, and stops when the server already has them, since `roles.sql` sets their passwords: use a scratch
server.

**What it does not prove**: that a backup in the older tag format is refused (run by hand on 2026-12-10, see the
[upgrade guide](upgrade-and-migration.md#encrypted-backups-made-before-2026-11-30-wpm-t718)); what `restore.sh`
says when the replay itself fails; that the *full* request test suite passes on restored data
(that suite truncates its database when it boots, so it cannot run against a restore);
that a deployer's own backup storage, encryption and access controls work; WAL archiving
or point-in-time recovery; or restore time at the deployer's data size.

## WAL archiving (optional; not scripted here)

For an RPO under the nightly dump, enable continuous archiving on the database
(`archive_mode = on`, an `archive_command` to off-host storage, regular base backups) and
restore to a point in time with `recovery_target_time`. Test that restore before relying
on it; this repository does not.

## After a restore

1. Replay erasures (above), before traffic, and run `roles.sql` again when `restore.sh` says so.
2. Verify the audit hash chain (`workforce-planning-management task verify_audit_chain`) and confirm its head hash matches the head hash recorded for the backup (WPM-R115).
3. Check `GET /_posture` says `auth_enforced: true` in production.
4. Check `GET /_health/ready`, then a read of a known record.
5. Run the scheduled tasks' next cycle (`snapshot_headcount` cannot be backfilled: a
   missed day is a gap in the headcount history, which the forecast reports as
   `insufficient_history` rather than guessing).
6. Record the incident and the time taken in the runbook's log.

Scripts before 2026-12-24 (release v0.2.4 and earlier) say nothing about the roles, and their ledger export replaces the file whatever it
holds: with those, copy the ledger aside and stop its scheduled export before a restore.

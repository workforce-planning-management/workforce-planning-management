# Upgrade and rollback runbook (WPM-R90, WPM-T521)

## The invariant property

**Every upgrade step either leaves a clean rollback with no data migration, or is explicitly marked below as a data-changing migration whose rollback is a full restore from the pre-upgrade backup.**

- **Migrations only go forward (WPM-D193).** `db down`, `db reset` and `db truncate` are refused in production (WPM-R237). Any step past `db migrate` must be treated as a point of no return unless backed by a verified pre-upgrade backup and an off-host erasure ledger.
- **Production never migrates on start** (`auto_migrate: false`). Migration is an explicit operator command (`db migrate`) with no request statement or lock timeout (`DB_STATEMENT_TIMEOUT_MS`, `DB_LOCK_TIMEOUT_MS` apply only to the HTTP server).
- **Every release is pinned and verified offline** before it touches a production host: release tag, OCI manifest digest, Ed25519 signature, CycloneDX 1.5 SBOM, and SLSA v1.0 provenance (`scripts/container-verify.sh`, WPM-R333).

## Steps, in order of least costly failure

Run these in order. Stop immediately if any step fails: earlier steps touch nothing and cost nothing to abort.

### 1. Verify the release and inspect breaking changes (zero impact)

1. Read the release notes and `CHANGELOG.md` for **BREAKING** entries and new rows in [Migrations that change data](#migrations-that-change-data). Examples from past releases: sign-in enforcement on by default; `/metrics.prom` requiring a bearer token; `TRUSTED_PROXIES` replacing `WORKFORCE_PLANNING_MANAGEMENT_TRUST_FORWARDED` (WPM-R239); health probes at `/_health/live`, `/_health/ready`, `/_health/startup`; cursor pagination refusing `?offset=` with `422`; and `WORKFORCE_PLANNING_MANAGEMENT_PUBLIC_URL` required when `APP_ENV=production` (WPM-R299).
2. Verify the release bundle offline before loading the image (WPM-R333):

   ```sh
   scripts/container-verify.sh \
     --bundle ./release-bundle \
     --arch amd64 \
     --allowed-signers deploy/signing/allowed_signers \
     --signer-identity release@workforce-planning-management.example \
     --load
   ```

3. Validate the new binary's production configuration **before** touching the database or opening a port:

   ```sh
   APP_ENV=production "$NEW_WPM_BIN" check
   ```

### 2. Record the audit head, export the erasure ledger, and back up (read-only)

1. Record the current audit-chain head hash off-host (WPM-R115):

   ```sh
   "$OLD_WPM_BIN" task verify_audit_chain
   ```

2. Export the erasure ledger off-host so any recent erasure survives a rollback restore (WPM-D63):

   ```sh
   DB_URL="$MIGRATOR_DB_URL" DATABASE_URL="$MIGRATOR_DB_URL" scripts/export-erasure-ledger.sh /path/off-host/erasure-ledger.csv
   ```

3. Take an encrypted backup and verify its checksum and HMAC tag (WPM-R117). If crossing release v0.1.6, read [encrypted backups made before 2026-11-30](#encrypted-backups-made-before-2026-11-30-wpm-t718) first:

   ```sh
   WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE=/path/to/backup.key \
     DB_URL="$MIGRATOR_DB_URL" DATABASE_URL="$MIGRATOR_DB_URL" \
     scripts/backup.sh /path/to/backups
   ```

### 3. Drain traffic and apply forward migrations (point of no return)

1. Drain HTTP traffic (allow `SHUTDOWN_DRAIN_SECONDS` + `SHUTDOWN_TIMEOUT_SECONDS`) and pause scheduled tasks if the release includes a table-locking migration (see [Migrations that change data](#migrations-that-change-data)).
2. Apply migrations as `wpm_migrator`, then re-apply least-privilege grants (`postgres-roles/roles.sql`, WPM-R123) so `wpm_app` has permissions on any newly created tables:

   ```sh
   DB_URL="$MIGRATOR_DB_URL" "$NEW_WPM_BIN" db migrate
   psql "$ADMIN_DATABASE_URL" -v migrator_password="$MIGRATOR_PW" -v runtime_password="$RUNTIME_PW" \
     -f postgres-roles/roles.sql
   ```

### 4. Start the new version and run immediate probes

1. Start the new service instances (and UI image if upgraded together) with `wpm_app`.
2. Verify health, security posture, and audit-chain integrity before returning full traffic:

   ```sh
   curl -fsS "https://$HOST/_health/ready"
   curl -fsS "https://$HOST/_posture"          # confirm auth_enforced: true
   "$NEW_WPM_BIN" task verify_audit_chain      # intact chain; head >= pre-upgrade head
   ```

3. Inspect startup logs for unexpected `WARN` lines (sign-in off, missing key source, deprecated variable names, `TRUST_FORWARDED` leftover, or invalid statutory overrides).

## Roll back rather than debug forward

When an upgrade misbehaves in production, **roll back first and diagnose on a copy later**. Do not apply ad-hoc SQL patches to a live database during an incident.

| Where failure occurred | Action |
| --- | --- |
| **Before step 3 (`db migrate`)** | Stop immediately. The database and running version were never changed. |
| **After `db migrate`, before user writes** | Stop the new instances, restore the step-2 backup into an **empty** database, replay erasures, purge expired idempotency copies, re-apply `roles.sql`, and start the previous pinned version. |
| **After user writes have occurred** | Take the service out of rotation first. Inspect `GET /api/audits/recent` to quantify what was written since cutover; if the business approves discarding post-cutover writes, restore the step-2 backup below; otherwise hold traffic offline and prepare a tested forward fix. |

### Rollback restore commands (WPM-R89, WPM-D63, WPM-T669)

```sh
# 1. Prepare roles on a fresh, empty database
psql "$ADMIN_DATABASE_URL" -v migrator_password="$MIGRATOR_PW" -v runtime_password="$RUNTIME_PW" \
  -f postgres-roles/roles.sql

# 2. Verify checksum/HMAC, decrypt, restore, and replay erasures from the off-host ledger
APP_ENV=production \
  WORKFORCE_PLANNING_MANAGEMENT_DEPLOYMENT_ID="$DEPLOYMENT_ID" \
  WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE=/path/to/backup.key \
  WORKFORCE_PLANNING_MANAGEMENT_BIN="$OLD_WPM_BIN" \
  scripts/restore.sh \
    /path/to/backups/wpm-PRE-UPGRADE.dump.enc \
    "$NEW_EMPTY_MIGRATOR_DB_URL" \
    /path/off-host/erasure-ledger.csv

# 3. Re-apply least-privilege grants, verify audit head, and clear stale idempotency replay rows
psql "$ADMIN_DATABASE_URL" -v migrator_password="$MIGRATOR_PW" -v runtime_password="$RUNTIME_PW" \
  -f postgres-roles/roles.sql
DB_URL="$NEW_EMPTY_MIGRATOR_DB_URL" "$OLD_WPM_BIN" task verify_audit_chain
DB_URL="$NEW_EMPTY_MIGRATOR_DB_URL" "$OLD_WPM_BIN" task idempotency_purge

# 4. Point the previous pinned version at the restored database and reopen traffic
```

A backup made before 2026-11-30 (release v0.1.5 or earlier) requires that release's `restore.sh`; see [below](#encrypted-backups-made-before-2026-11-30-wpm-t718).

## Before you call it done

- [ ] `GET /_health/ready` returns `200` on every instance.
- [ ] `GET /_posture` reports `auth_enforced: true` and the expected deployment id.
- [ ] `task verify_audit_chain` exits `0` with an intact chain.
- [ ] Startup logs contain no unexpected `WARN` or `ERROR` lines.
- [ ] `GET /metrics.prom` serves all live gauges and `idempotency_cleanup_lag_seconds` stays below `7200` (2 hours).
- [ ] One authenticated read and one audited write succeed end to end.
- [ ] At least one full scheduled-task cycle completes cleanly (`scheduled_job_last_success_timestamp_seconds` advances).
- [ ] The previous pinned container image, the pre-upgrade encrypted backup, and the exported erasure ledger are retained until the new version has run stably through that cycle.

## Encrypted backups made before 2026-11-30 (WPM-T718)

On 2026-11-30 (first released in v0.1.6) `backup.sh` changed how it makes the `.hmac`
tag of an encrypted backup: the tag's key is now derived from the passphrase with
PBKDF2 and the archive's own salt, where release v0.1.5 and earlier used one SHA-256 of
the passphrase. `restore.sh` checks the current tag only and has **no fallback** to the
older one. That is on purpose: the tag is the integrity check, and it is not weakened to
take older files.

**What is affected.** Every `.dump.enc` written by the `backup.sh` of release v0.1.5 or
earlier. An unencrypted `.dump` has no tag and is not affected.

**What you see.** The current `restore.sh` stops with exit code 4 before it decrypts
anything, and the target database is left as it was. With the right key file it says:

```text
refusing: this backup carries the tag format that backup.sh wrote before 2026-11-30 (release v0.1.5 and earlier). The key is the right one and the file matches that older tag, but this script accepts only the current format
To restore it, use the restore.sh of the release that made it, with the same arguments:
  git show v0.1.5:scripts/restore.sh > restore-v0.1.5.sh && bash restore-v0.1.5.sh …
then take a new backup with the current backup.sh. See spec/operations/upgrade-and-migration.md, "Encrypted backups made before 2026-11-30".
```

With the wrong key, or when the file was damaged or altered, it cannot tell an older
backup from any other and says `refusing: the tag does not match. …`, with a line that
points here. (Until 2026-12-10 that general message was the only one, whatever the cause.)

**What an operator does.**

1. **Take a new backup with the current `backup.sh` as soon as the new scripts are in
   place.** That backup is the one the current `restore.sh` restores. This is the remedy;
   the rest is for a restore from an older file.
2. Keep the older backups until they age out (`BACKUP_RETENTION_DAYS`, 35 calendar days
   by default), and note beside them that they need the older script.
3. To restore an older backup, use the `restore.sh` of the release that made it. It
   checks the older tag with the same key file before it decrypts, so the file is still
   checked:

   ```sh
   git show v0.1.5:scripts/restore.sh > restore-v0.1.5.sh
   APP_ENV=production WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE=/path/to/backup.key \
     WORKFORCE_PLANNING_MANAGEMENT_BIN=/path/to/workforce-planning-management \
     bash restore-v0.1.5.sh /path/to/backups/wpm-…dump.enc postgres://…/new_database \
     /path/off-host/erasure-ledger.csv
   ```

   Set `APP_ENV=production` yourself: that release's script ran the erasure replay as
   `demo` when `APP_ENV` was unset. It also looks only for tables in `public` when it
   checks that the target is empty, so check the target yourself. Then take a new backup
   of the restored database with the current `backup.sh`.
4. **Do not make a new `.hmac` for an older file by hand** to get it past the current
   script. A tag written without checking the older one says nothing about the file.

**What was run (2026-12-10, PostgreSQL 19.0, OpenSSL 4.1.1).** A backup made by the
v0.1.5 `backup.sh` was refused by the current `restore.sh` with exit code 4 and the
target left empty; the v0.1.5 `restore.sh` restored the same file, and replayed an
exported ledger with the current binary. **Not tried:** a backup whose schema is older
than the binary that replays the erasures. The dump holds the schema as it was, so use
the binary of the release that made the backup, or pass `--skip-replay`, run `db
migrate`, and replay before the service starts.

## Migrations that change data

| Migration | What it does | Back out |
| --- | --- | --- |
| `…_000050_generic_pay_scale_id` | Moves stored pay-scale ids to `national-2026-27` | Restore |
| `…_000051_erasure_ledger` | Adds the erasure ledger | Drop the table (nothing depends on it before replay) |
| `20261228000156_reminder_uniqueness` | Locks notifications while marking historical repeats and indexing rota turns and policy versions. Pause the scheduler and allow for the table lock. All messages and read states survive. | Restore |
| `20261229000157_webhook_outcomes_and_replay` | Rewrites every `failed` row of `webhook_deliveries` to `given_up` (10 attempts or more) or `rejected`, and fills the new `scim_pushes.status` (`delivered` when pushed without an error, else `pending`). Adds `replay_id`. Re-run `roles.sql`. | Restore |
| `20261229000158_requisition_status_history` | Creates append-only `requisition_status_moves` and backfills one baseline row per existing requisition with `start_known = FALSE`. Re-run `roles.sql`. | Restore |
| `20261229000159_temporary_covers` | Creates post-level `position_temporary_covers` table. Additive; re-run `roles.sql`. | Restore |
| `20261229000160_concern_routes` | Creates `concern_routes` and `concern_route_quarterly_counts` tables. Additive; re-run `roles.sql`. | Restore |
| `20261230000161_pool_actuals` | Creates aggregate `pool_actuals` table (no person column). Additive; re-run `roles.sql`. | Restore |
| `20261230000162_service_floors_and_delivery` | Creates `service_floors`, `service_delivery` and `service_reservations` (no person column). Additive; re-run `roles.sql`. | Restore |
| `20261230000163_internal_first_decisions` | Creates `internal_first_decisions` (no worker column). Additive; re-run `roles.sql`. | Restore |
| `20261230000164_scenario_versions` | Creates `plan_versions` (no person column). Additive; re-run `roles.sql`. | Restore |
| `20261230000165_budget_envelopes` | Creates `budget_envelopes` (no person column). Additive; re-run `roles.sql`. | Restore |
| `20261231000166_published_plan_versions_unchanged` | A trigger refuses any change to a published scenario version. No data is rewritten; versions published before it keep their figures. | Restore |
| `20261231000167_slack_threshold` | Adds the organization's slack threshold to `capacity_settings` and records it on each internal-first decision; an older decision has none. Additive. | Restore |
| `20261231000168_scim_failed_hash` | Adds `scim_pushes.failed_hash`. A row refused before the upgrade has none and is tried once more. Additive. | Restore |
| `20261231000169_erasure_links` | **Changes data:** links earlier messages and applicant records to the person they name; removes the messages that cannot be linked and those of people already erased, and takes a name out of some handover messages. | Restore |
| `20261231000170_child_lookup_indexes` | Indexes shift assignments, review goals and feedback by their parent, and the deleted rows of `service_delivery` and `service_floors`. No data changes; writes to those five tables wait while each index builds. | Drop the indexes |

New data-changing migrations add a row here in the change that introduces them.

**Migrations to sqlx (WPM-D193).** Nothing to do by hand: the first `db migrate` (or start, outside
production) records existing migrations as applied and runs only the newer ones.
It refuses a history with a gap or a name it does not know, naming it; migrate with the release that wrote that history first. `db down` is refused from this release on: the migrations have no down steps, so roll back by
restoring the backup taken before the upgrade.

## Compatibility

The API is versioned by header (`Accepts-version`), never by URL (`/api/v1` is not used; WPM-D98); an unsupported version is a `406`.
Environment variables are renamed with a compatibility layer (`HCM_` to `WPM_` on 2026-07-23, then `WPM_` to `WORKFORCE_PLANNING_MANAGEMENT_` on 2026-11-20, WPM-R278); a
deprecated name still works but logs. Check the changelog before relying on either.

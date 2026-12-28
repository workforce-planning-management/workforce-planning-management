# Upgrade and migration guide (WPM-R90)

## Principles

- **Migrations only go forward.** `down` exists for the early ones but is not a rollback
  plan; some migrations rewrite data (for example `m20261009_000050_generic_pay_scale_id`
  moves stored ids and its `down` does nothing). **The way back is a restore.** `db down`,
  `db reset` and `db truncate` are refused in production (WPM-R237).
- **Back up first, every time.** Run `scripts/backup.sh`, check it, then migrate.
- **Production does not migrate on start** (`auto_migrate: false`). Migrating is a step
  you take on purpose. A migration may take as long as it needs: neither `db migrate` nor a start that migrates (the demo, development)
  holds it to the limits on a request's statements (`DB_STATEMENT_TIMEOUT_MS`, `DB_LOCK_TIMEOUT_MS`).
- Pin the version you deploy: a release tag and the verified OCI manifest digest
  from `scripts/container-release.sh` / `.github/workflows/release.yml`, checked
  offline with `scripts/container-verify.sh` before deploying (WPM-R333).

## Steps

1. Read the release notes and `CHANGELOG.md` for **BREAKING** entries. For example, in
   the 2026-10 changes: sign-in enforcement became **on by default**; `/metrics.prom`
   now needs a token; `GET /api/retention` returns `horizons` per record kind in place of
   `horizon_days`; the pay scale id became `national-2026-27`. In the 2026-11 changes:
   **behind a proxy, `TRUSTED_PROXIES` must be set before you upgrade**, or every caller
   shares the proxy's rate-limit bucket, and `WORKFORCE_PLANNING_MANAGEMENT_TRUST_FORWARDED`
   does nothing now (remove it, WPM-R239); health probes moved to `/_health/live`,
   `/_health/ready`, and `/_health/startup` (`axa` 0.11); list pagination uses signed
   cursors (`?offset=` is refused with `422`); and the UI requires
   `WORKFORCE_PLANNING_MANAGEMENT_PUBLIC_URL` when `APP_ENV=production` (WPM-R299).
2. Take and verify a backup: `scripts/backup.sh` (the `.sha256` file is checked on
   restore). Start the next restore drill on a copy if you can. When the upgrade crosses
   release v0.1.6, read [encrypted backups made before
   2026-11-30](#encrypted-backups-made-before-2026-11-30-wpm-t718) first: the new
   `restore.sh` refuses a backup the old `backup.sh` made.
3. Stop traffic (or put the proxy in maintenance) if the release says migrations lock
   tables. None of the migrations so far take long on a database of this size, but test
   yours.
4. Deploy the new binary or image **without** starting traffic, then run
   `workforce-planning-management db migrate` as `wpm_migrator`. When running with
   least-privilege roles (`postgres-roles/roles.sql`, WPM-R123), **re-run `roles.sql`
   after migrations** so `wpm_app` receives grants on any newly added tables (see
   [deployment.md](deployment.md)).
5. Start it. Check `GET /_health/ready`, `GET /_posture` (`auth_enforced: true`), and a read.
6. Watch the logs for `WARN` lines: the service warns when sign-in is off, when it is
   on with no key source, and when `WORKFORCE_PLANNING_MANAGEMENT_TRUST_FORWARDED` is still set.
7. Keep the previous image and the backup until the new version has run a full
   scheduled-task cycle.

## Rolling back

There is no automatic rollback. If the new version is bad **before** it has written data
you need: stop it, restore the backup into an empty database with `scripts/restore.sh`
(replaying erasures; a backup the old version made before 2026-11-30 needs that version's
script, [below](#encrypted-backups-made-before-2026-11-30-wpm-t718)), and start the old version. If it has been running a while, work out
what would be lost (the audit log shows what changed) before restoring.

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

New data-changing migrations add a row here in the change that introduces them.

**Migrations to sqlx (WPM-D193).** Nothing to do by hand: the first `db migrate` (or start, outside
production) records existing migrations as applied and runs only the newer ones.
It refuses a history with a gap or a name it does not know, naming it; migrate with the release that wrote that history first. `db down` is refused from this release on: the migrations have no down steps, so roll back by
restoring the backup taken before the upgrade.

## Compatibility

The API is versioned by header (`Accepts-version`), never by URL (`/api/v1` is not used; WPM-D98); an unsupported version is a `406`.
Environment variables are renamed with a compatibility layer (`HCM_` to `WPM_` on 2026-07-23, then `WPM_` to `WORKFORCE_PLANNING_MANAGEMENT_` on 2026-11-20, WPM-R278); a
deprecated name still works but logs. Check the changelog before relying on either.

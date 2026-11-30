# Upgrade and migration guide (WPM-R90)

## Principles

- **Migrations only go forward.** `down` exists for the early ones but is not a rollback
  plan; some migrations rewrite data (for example `m20261009_000050_generic_pay_scale_id`
  moves stored ids and its `down` does nothing). **The way back is a restore.** `db down`,
  `db reset` and `db truncate` are refused in production (WPM-R237).
- **Back up first, every time.** Run `scripts/backup.sh`, check it, then migrate.
- **Production does not migrate on start** (`auto_migrate: false`). Migrating is a step
  you take on purpose.
- Pin the version you deploy: a release tag and the image or commit it was built from
  (`.github/workflows/release.yml`).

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
   restore). Start the next restore drill on a copy if you can.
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
(replaying erasures), and start the old version. If it has been running a while, work out
what would be lost (the audit log shows what changed) before restoring.

## Migrations that change data

| Migration | What it does | Back out |
| --- | --- | --- |
| `…_000050_generic_pay_scale_id` | Moves stored pay-scale ids to `national-2026-27` | Restore |
| `…_000051_erasure_ledger` | Adds the erasure ledger | Drop the table (nothing depends on it before replay) |

New data-changing migrations add a row here in the change that introduces them.

**Migrations to sqlx (WPM-D193).** Nothing to do by hand: the first `db migrate` (or start, outside
production) records existing migrations as applied and runs only the newer ones.
It refuses a history with a gap or a name it does not know, naming it; migrate with the release that wrote that history first. `db down` is refused from this release on: the migrations have no down steps, so roll back by
restoring the backup taken before the upgrade.

## Compatibility

The API is versioned by header (`Accepts-version`), never by URL (`/api/v1` is not used; WPM-D98); an unsupported version is a `406`.
Environment variables are renamed with a compatibility layer (`HCM_` to `WPM_` on 2026-07-23, then `WPM_` to `WORKFORCE_PLANNING_MANAGEMENT_` on 2026-11-20, WPM-R278); a
deprecated name still works but logs. Check the changelog before relying on either.

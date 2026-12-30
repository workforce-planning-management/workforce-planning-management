# Runbook (WPM-R90)

First actions for the things that go wrong. Write down what you did and when; a deployer
adds contacts and escalation paths for their own organization.

> This is demo software. A real deployment needs its own on-call arrangements, severity
> definitions and notification duties (including to a regulator, where one applies).

## The service will not start

| Message | Meaning | Action |
| --- | --- | --- |
| `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH is off in the production environment…` | Someone set it to `0` | Remove the override. Production does not run with sign-in off |
| `no token key source is configured in the production environment…` | No keys | Set `WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS_URL`/`WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS` or `WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_JWKS_URL` |
| `environment variable `WORKFORCE_PLANNING_MANAGEMENT_CORS_ORIGIN` not found` | CORS allow-list not set | Set it to the UI's origin |
| Database connection errors | Wrong `DATABASE_URL`, or the database is down | Check the database first; the service does not start without it |

## Everyone gets `401`

Sign-in is on by default and a request without a valid token is refused, including for a
person who was working an hour ago. Check, in order: the key source is reachable (the key
set is fetched at boot and refreshed every hour; a failed refresh keeps the old keys);
the clock on the service and on the identity provider agree (tokens have an expiry); the
issuer and audience settings equal the token's `iss` and `aud`; and if the provider rotated
signing keys, the service performs a bounded on-demand refetch on an unknown `kid`
(controlled by `WORKFORCE_PLANNING_MANAGEMENT_KEY_REFETCH_COOLDOWN_SECS`, default 60 seconds;
WPM-R300), so check logs for key-fetch errors before restarting as a fallback.

## Some callers get `429`

The rate limiter named them by address. Behind a proxy that is not in `TRUSTED_PROXIES`,
all callers share the proxy's one bucket: list the proxy by the address the service sees
it connect from, and check with `check` that the list was read. A `WARN` line at boot
naming `WORKFORCE_PLANNING_MANAGEMENT_TRUST_FORWARDED` means that variable is left over from before WPM-D187: it
does nothing, so remove it and set the list. A burst of `429` on erase, sweep or import
routes is the stricter class working as designed.

## `GET /_posture` says `auth_enforced: false` in production

That must never happen (production refuses to start that way), so first suspect that you
are not looking at production. If you are: take the service out of rotation, find who
changed the configuration, treat any access since as a possible incident.

## The database is full or slow

Connections: `DB_MAX_CONNECTIONS` against the server's limit. Size: the audit log and the
headcount snapshots only grow; the sweep removes soft-deleted rows past their horizon, not
the audit. Do not delete from the database by hand.

## Restoring and upgrading

- **Restoring:** follow [backup-and-restore.md](backup-and-restore.md): empty database, checksum, restore,
  **replay erasures before traffic**, purge expired idempotency copies, re-apply `roles.sql`, check, then start. Tell the people who use it the data
  is as of the backup time.
- **Upgrading and rolling back:** follow [upgrade-and-migration.md](upgrade-and-migration.md) (WPM-T521) in order of least costly failure; roll back via restore rather than debugging forward in production.

## A suspected breach

1. Contain: take the service out of rotation; revoke the tokens' signing keys or disable
   the affected accounts at the identity provider.
2. Preserve: keep the logs and the audit log (`GET /api/audits/recent`), run `verify_audit_chain` and compare its
   head hash with the last one you recorded (a broken chain, or a head that has moved backwards, is itself a
   finding); take a backup of
   the database as it is, before changing anything.
3. Assess: what could the attacker read? The sensitivity map is in
   [auth.md](../auth.md); the reads of the highest tiers are audited. Run the read-only
   breach-scoping SQL queries in [processor-inputs.md](../governance/processor-inputs.md) §3.3
   against a preserved copy (or read-only role) to answer:
   - *Whose records did an actor read between two timestamps?*
   - *Who read a specific person's record, plus any unnamed list reads in the same window?*
   - *Which exports (`subject_access_exported`, `separation_exported`, `pay_gap_report_exported`,
     `information_pack_disclosed`) left the system during the window?*
   Remember that `audit_logs` holds no IP address or session id (WPM-D218); correlate with
   your reverse-proxy logs by timestamp and request id where needed.
4. Notify: the deployer's data protection officer decides duties and deadlines (in the UK
   a personal data breach that risks people's rights is reportable to the regulator within
   72 hours of becoming aware). **This repository cannot make that decision.**
5. Fix, then restore from a backup taken **before** the compromise if the data cannot be
   trusted, replaying erasures.

## A person asks for their data, or to be erased

- **Access**: `GET /api/workers/{pid}/subject-access` (HR). It names what it excludes.
- **Erasure**: `POST /api/workers/{pid}/erase`, refused while employment is open (the
  employment is the lawful basis). It anonymises; payroll rows stay under statutory
  retention. Remember the upstream identity services hold their own copies.
- Both are audited. An erasure is also written to the ledger, so a restore does not undo it.

## Log

Keep a dated log of incidents, restores and the time each took, and update the recovery
time figure in [backup-and-restore.md](backup-and-restore.md) with the measured one.

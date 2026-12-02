# Bounded waits, an approved release, and a public repository with no private identifiers (proposed 2026-12-02)

> **Status: proposed, not built.** Requirements **WPM-R307–R309**, decisions **WPM-D246–D248** and tasks **WPM-T686–T690**
> ([tasks.md](tasks.md)). They come from the commits of 2026-11-30 to 2026-12-02 in DHCW's `roadmaps` repository, assessed in
> [lessons/20261129/index.md](lessons/20261129/index.md) (the 2026-12-02 addendum, which says what was read and what was not).
> Each is still the owner's to confirm. Nothing here changes how WPM behaves today.

## Requirements

### WPM-R307 — Every wait on the database has a deadline

A statement, a lock, a connection from the pool and a dropped network path each end after a stated time. A request whose wait ends
answers `503` with the code `service.unavailable` (retryable), logged by code and name only, never `500` and never a hang. A
background task, an import and a migration keep the network deadlines and are not capped by the statement and lock limits, since they
are meant to run long. The readiness probe keeps its own bound. The limits are settings with stated defaults, not constants in
handlers.

*Acceptance:* with a lock held by another connection, a write that needs it answers `503` within the lock limit; a query that runs past
the statement limit answers `503`; a task and an import are not cut off by those two; the pool-wait case answers `503`; the log line
names the code and the wait, not the statement or its values. The defaults are the owner's to set (DHCW chose 10 s for a statement,
5 s for a lock and 10 s for a dropped path).

### WPM-R308 — A release is a human decision that a pushed tag does not prove

This repository is public, and agent sessions here can push to `main` and push a tag. So neither a tag nor a push proves a person chose to
release. The release job waits on a protected environment with a required reviewer who is not an agent session; the image is deployed by
its digest and never rebuilt; and the deployment guide says how to verify its signature and build provenance before taking it.

*Acceptance:* the release job names the environment; a tag with no approval publishes nothing; the guide gives the verification command
that the workflow already runs; who may approve, and how that account is kept from agent sessions, is written down by the owner.

### WPM-R309 — A public repository holds no private identifier of a real deployment

Documents, commit messages and pull requests carry placeholders for a real deployment's project and account identifiers, service
addresses, organisation and billing identifiers, personal email addresses and secret-looking values. A script finds them, and CI runs
it, so the rule does not rest on a reviewer's eye.

*Acceptance:* `scripts/check-private-identifiers.py` fails on a synthetic file holding each class and passes on the repository as it
stands (with a short, reasoned allowlist); CI runs it.

## Design decisions

### WPM-D246 — Deadlines are session defaults set when a connection opens, and expiry is a 503

The limits are set on each connection as it opens, so every query inherits them, and the error mapping sends an expired wait to `503`.
**Rejected:** a timeout layer around each handler, because dropping the request's future does not cancel the statement the database is
running; one global limit for all work, which would cut off the retention sweep and the imports.

### WPM-D247 — Approval sits in the platform's environment, not in the push

A required reviewer on a protected environment is a control the pushing identity cannot satisfy for itself. **Rejected:** a branch
ruleset alone, since the sessions that work here hold a bypass; a second maintainer's review of the tag, which cannot be enforced on a
tag.

### WPM-D248 — A scan, with classes named and an allowlist that gives a reason

The scan looks for classes (long numeric identifiers, organisation and billing paths, `run.app` hosts, secret prefixes, email addresses
that are not `noreply`) and each allowlist entry says why it is safe. **Rejected:** review by eye, which is what failed to be a control
elsewhere in this repository's own audits.

## Tasks

WPM-T686–T690 are in [tasks.md](tasks.md).

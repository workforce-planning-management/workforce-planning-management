# Local-first CI/CD (WPM, proposed 2026-11-04)

> **Status: smoke-first local runner and pre-push gate built (WPM-T763, 2026-12-18); attestation, commit status posting, parallel database suites, and hosted workflow narrowing remain proposed.** Every decision below is the owner's (WPM-D171). The owner's reason: GitHub-hosted CI is unreliable and costs money, so do more of it locally.

## Advice, in one paragraph

Make **the local machine the place CI runs first and the place its result is recorded**, and make every hosted runner a second opinion rather than the gate. Do that in this order, because each step pays for itself before the next: (1) one entry point for every check, called by both the developer and the workflow, so "it passed locally" and "it passed in CI" mean the same commands; (2) a pre-push gate that runs the fast stages and an on-demand `all` that runs the rest, in Linux containers where the service needs PostgreSQL, Redis or Keycloak; (3) a signed record of what passed for which commit, posted as a commit status to the hosts that accept one, so branch protection can require it without a hosted runner; (4) narrow the hosted workflow to a weekly clean-room run, tags and manual dispatch. Only after those, and only if one laptop proves a bottleneck, add a self-managed runner (GitLab's is the cheapest fit) or a small always-on Linux machine. **Do not make `act` or a Forgejo runner the plan.**

## Where WPM stands

- **What runs today.** `.github/workflows/ci.yml` (534 lines and 15 jobs when this was written; 830 lines and 20 jobs counted on 2026-12-11, the five since being coverage, the PL/pgSQL check, mutants, the load smoke and the demo smoke): docs, links, days, licences and status scripts; gitleaks over the whole history; zizmor; fmt, clippy and unit tests for the service and the matcher; an MSRV check on Rust 1.97; the PostgreSQL 19 and Redis database suites (about twenty test binaries, each run with `--test-threads=1` because the sign-in and rate-limit flags are read once per process); an Entra-compatible OIDC suite; the backup, restore and erasure drill; the Keycloak suite; the least-privilege database roles; `cargo deny`; the UI (check, unit, build, lint, Playwright); the Pages site; and the OWASP ZAP baseline. A separate `release.yml`.
- **No single entry point.** The steps are written inline in the workflow, so a developer reproduces a job by reading YAML. The `scripts/*.py` checks (links, days, licences, status, llms, pinned actions) are already runnable locally and are what this session runs before every push.
- **Remotes.** `origin` fetches from GitHub and pushes to three: Codefloe, GitHub and GitLab (Codefloe replaced Codeberg, WPM-T816). The same commit already reaches a host that offers a free self-managed runner (GitLab) and one that offers Crow CI and Forgejo Actions within a monthly quota (Codefloe).
- **Measured on this machine (2026-11-04).** 16 cores, 128 GB, Apple silicon, with `docker`, `colima`, `podman`, `dagger` and `just` installed. The whole database suite (216 tests in `--test mod`, now `--test main`) took about 150 seconds serially; clippy over all targets takes 1 to 5 minutes warm.

## Options assessed

| Option | Cost | Fit for WPM | Verdict |
|---|---|---|---|
| **One entry point** (`scripts/ci-check.sh <stage>`, or `just`) that the workflow also calls | Free; a few days | Already proven in CRM (GitHub and Woodpecker call the same commands). The other projects inline their steps | **Adopt first.** Everything below depends on it |
| **Pre-push gate** (a fast stage set) plus `all` on demand | Free | The fast stages are fmt, clippy, lib tests and the doc scripts; minutes on 16 cores | **Adopt** |
| **Local attestation**: a git note or signed file of commit, tree hash, stages, durations, tool versions, host; and a **commit status** posted to the host | Free; needs a token per host | Lets branch protection require "local CI passed" on GitHub, GitLab and Forgejo without a hosted runner. Trust is one maintainer's machine | **Adopt**, with the limits under "Risks" |
| **Parallel database suites**: one throwaway database per test binary, binaries run concurrently | Free | The database binaries run serially today. On 16 cores the 20-odd binaries could overlap, for a several-fold speed-up | **Adopt**, after the entry point |
| **Linux containers locally** (colima or docker, digests pinned as in the workflow) | Free | Already installed. Apple silicon runs `arm64`; CI is `amd64`, so run the few parity-sensitive jobs with `--platform linux/amd64` | **Adopt** |
| **Nightly and weekly jobs by `launchd`** (chaos, mutants, `cargo deny` advisories, gitleaks over history, ZAP) | Free | These are the jobs that cost the most hosted minutes and need no push | **Adopt** |
| **GitLab Runner on this machine** (shell executor) for the GitLab mirror | Free | Registers to GitLab.com; no hosted minutes. Runs only while this machine is on and logged in | **Optional** second opinion |
| **Crow CI on Codefloe** | Free within quotas (2,500 minutes a month; up to 4 CPU and 7 GB for a job), "as is", no service level | No separate sign-up; a different pipeline syntax (CRM carries a `.woodpecker.yml`; not checked whether it runs there) | **Optional**; do not depend on it |
| **Dagger** | Free engine | Installed. One pipeline in code for both worlds, a shared cache. Reports of per-step overhead on a Rust workspace | **Pilot** on one project, measured against plain cargo; do not migrate blind |
| **`act`** (run the GitHub workflow locally) | Free | Needs Docker, images lack GitHub's tooling, service containers and API-calling actions are the weak points, and it would run the workflow YAML rather than the shared entry point | **Do not rely on it**; keep it only for debugging a workflow edit |
| **Forgejo Actions runner** | Free | Codefloe offers Forgejo Actions and accepts your own runner; not compatible with GitHub Actions; a macOS runner is built from source | **Skip** for now: the last two still hold |
| **GitHub self-hosted runner** | A per-minute platform charge was announced, then reported postponed | Policy has already moved once; building the plan on it repeats the unreliability the owner is trying to leave | **Do not depend on it** |
| **A small always-on Linux machine** running a runner | A few euros a month | Removes the laptop as a single point of failure and gives a native `amd64` clean room | **Decide later**, on evidence from the first weeks |

## The design: local-first, hosted-as-audit

1. **One entry point per project**, with the stages of the current jobs as names. The workflow's steps become `run: scripts/ci-check.sh <stage>`; the service containers stay in the workflow and in the local helper that starts them. A new check is added once.
2. **Two local gates.** `pre-push` runs the fast stages (format, lint, unit, the doc and link scripts). `all` runs every stage, starts PostgreSQL 19, Redis and Keycloak in containers, and writes the attestation.
3. **The attestation** (`refs/notes/ci`, plus a `local-ci` commit status) names the commit, the tree hash, each stage with its exit code and duration, the toolchain and image digests, and the host. It is written only when every stage passed on a clean tree. A dirty tree is never attested.
4. **Hosted CI narrows** to `workflow_dispatch`, tags, and a weekly schedule. The weekly run is the clean room: a fresh clone building with the documented commands on `amd64`, which a laptop cannot be.
5. **Release stays reproducible.** Build the Linux binaries on the host with the musl target the specs already describe, build and sign the images, and keep the hosted release workflow as the manual fallback.
6. **Speed comes from the machine we have.** A shared `CARGO_TARGET_DIR`, `sccache` or equivalent, `cargo nextest` where it helps, and the database binaries in parallel. Measure first (WPM-T436); do not guess.

### Implemented local smoke-first runner and pre-push gate (WPM-T763, 2026-12-18)

- **Change classifier (`scripts/ci-changes.sh`)**: classifies changed paths into CI flags (`rust`, `service`, `ui`, `site`, `swift`, `kotlin`), local projects (`--local-projects`: `matcher service ui site swift kotlin docs`), and script/hook doc-test needs (`--needs-script-docs`). `scripts/test-ci-changes.sh` pins the mapping and scans cross-project file reads so shared spec/domain/UI/site inputs stay routed to every reader.
- **Local gate runner (`scripts/ci-local.sh`, `make smoke`, `make test-changed`)**: runs `--smoke` (cheap-first, fail-fast by default; `--keep-going` overrides), `--changed [base]` (dirty working tree, else `HEAD~1..HEAD`, else `<base>..HEAD` plus working tree; defaults to `--smoke`), `--fast` (adds `--all-targets` clippy, `cargo test --locked`, Criterion `--bench` compile checks, `cargo doc`, UI `pnpm run build`, site unit tests and a fresh build chained to the sitemap check, and `test-ci-*`), and `--list`, with `WPM_CI_ONLY`, `WPM_CI_KEEP_CACHE`, `WPM_CI_ALLOW_SKIP`, and `WPM_SMOKE_SCRIPT_TESTS`. Strips `kache/shims` from `PATH` and unsets `RUSTC_WRAPPER`, `CARGO_BUILD_RUSTC_WRAPPER`, `CC_KNOWN_WRAPPER_CUSTOM`, and `*kache*` compiler vars without setting `CC`. Integration binaries, PostgreSQL/Redis/Keycloak/Entra suites, MSRV, mutants, coverage, Playwright, load-smoke, and ZAP stay in CI.
- **Site checks (WPM-T854)**: the sitemap comparison runs only after a successful build in the same gate. Tests
  that render the whole site have a 30-second limit and reuse the expected search documents within the test file.
  The packed search index is generated independently.
- **Deduplicated pre-push hook (`.githooks/pre-push`, `scripts/install-hooks.sh`)**: `sh scripts/install-hooks.sh` points `core.hooksPath` at `.githooks` (covering both `.githooks/pre-commit` and `.githooks/pre-push`). `pre-push` classifies pushed commits and runs `scripts/ci-local.sh --smoke` (`WPM_PRE_PUSH_MODE=smoke|fast|off`), caching a SHA-256 fingerprint of mode, script-test flag, `HEAD`, `git status --porcelain`, and `git diff HEAD` in `target/ci-local/pre-push.stamp` so pushing to all mirrored `pushurl` remotes checks the commit once and only runs missing deltas for older mirrors. Tested with `scripts/test-ci-local.sh`.

## Risks

| Risk | What follows | Mitigation |
|---|---|---|
| One machine is a single point of failure, and a sleeping laptop runs nothing | Nightly jobs miss; a push waits | `launchd` with wake, a status page of the last attestation, and the optional always-on machine |
| macOS is not Linux (case, paths, libc, locale, `arm64`) | A pass here, a failure there | Run the service and database stages in Linux containers; the weekly hosted clean room catches the rest |
| An attestation is only as honest as its host | A self-signed "passed" proves little to a second maintainer | State it plainly; sign with a key held off the repository; require the hosted weekly run for any release |
| Secrets on the developer machine | A leaked token posts false statuses | A token that can only post commit statuses; never reuse the push key |
| Two systems drift | Local green, hosted red | Both call the same entry point; a test fails the build if a workflow step is not a call to it |
| Hosted terms change again | A plan built on a free tier breaks | Nothing in this plan needs a hosted service to be free |

## What to measure first

Before any change beyond the entry point, time every job's commands on this machine, cold and warm, and compare with the hosted runs' durations from the workflow history. The decision to add a runner or a machine rests on those numbers and on how often a hosted run was down or queued (WPM-T436).

## Sources

Read on 2026-11-04 (Codefloe on 2026-12-23). These are search results and vendor pages, not trials: the claims about `act`, Dagger's cache overhead and Codefloe's current terms are **not verified by running them** here, and the last four rows of the options table say what to test first.

- GitHub's pricing announcement: [Update to GitHub Actions pricing](https://github.blog/changelog/2025-12-16-coming-soon-simpler-pricing-and-a-better-experience-for-github-actions/) (a platform charge on self-hosted runners from 1 March 2026) and [GitHub's own summary](https://resources.github.com/actions/2026-pricing-changes-for-github-actions/). A secondary report says the self-hosted charge was postponed: [feedbagel](https://feedbagel.com/post/github-postpones-price-increase-for-self-hosted-runners-in-github-actions). **Re-check GitHub's billing page before relying on either.**
- `act`: [a usage guide listing its limits](https://tessl.io/registry/pantheon-ai/github-actions-toolkit/1.0.1/files/validator/references/act_usage.md) (needs Docker, not fully compatible, secrets supplied by hand, actions that call GitHub's API can fail, default images lack tools GitHub's runners have).
- Forgejo Actions: [differences from GitHub Actions](https://forgejo.org/docs/next/user/actions/github-actions/) (familiar, not compatible; a smaller default image; some `github` context keys and the `permissions` key are ignored) and [a macOS runner built from source](https://angu-software.codeberg.page/devops/2026/03/01/forging-a-mac-os-compatible-forgejo-actions-runner.html).
- Codefloe: [CI](https://docs.codefloe.com/cicd/) (Crow CI and Forgejo Actions; your own runners are accepted), [quotas](https://codefloe.com/pricing), and [where the data is](https://codefloe.com/codefloe/legal/src/branch/main/PrivacyPolicy.md) (repositories in Germany, backups in the Netherlands; the operator, devXY GmbH, is Swiss).
- GitLab: [Install GitLab Runner on macOS](https://docs.gitlab.com/runner/install/osx/) (a self-managed runner registers to GitLab.com; the shell executor is the macOS recommendation; the service runs while a user is logged in).
- Dagger: [the engine](https://dagger.io/dagger-engine) (the same pipeline code locally and in CI; a shared layer cache).
- Woodpecker: [local execution](https://woodpecker-ci.org/docs/usage/local-execution) (`woodpecker-cli exec`; pick the Docker backend explicitly; secrets by flag).

## WPM-D171 — Run CI locally first (proposed 2026-11-04, built in part)

The local runner and pre-push hook are in place (WPM-T763). Recording an attestation and a commit status,
and narrowing hosted CI to a weekly clean room, tags, and manual dispatch remain proposals. The owner
has yet to decide whether a second maintainer will accept a local attestation for merges and whether
to add an always-on machine.

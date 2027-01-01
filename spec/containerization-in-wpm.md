# Containerization with Podman in WPM

> **Demo software, not yet ready for production use.** Synthetic data only.
> This file says how Workforce Planning Management (WPM) applies the general
> guidance in [containerization-with-podman](containerization-with-podman/index.md).
> The dependency inventory is
> [container-supply-chain-inventory.md](governance/container-supply-chain-inventory.md).

## Requirements

### WPM-R330 — Independent container supply chain and dependency inventory

- All container builds, tests, scans, archives, and executions **shall** use
  rootless Podman, `Containerfile` (no `Dockerfile`), and Open Container
  Initiative (OCI) images. Buildah is used where scripted filesystem control is
  needed (`deploy/base/`).
- Every external image reference across build stages, runtime stages, compose
  files, CI service containers, testcontainers, scripts, and the replaceable
  registry **shall** be fully qualified and pinned by SHA-256 index digest
  (`@sha256:...`), with the human-readable version alongside.
- Build, scan, SBOM, provenance, signing, verification, publish, and
  independence commands live in the repository (`scripts/container-*.sh`,
  `scripts/scan-image.sh`, `scripts/test-container-independence.sh`) so any CI
  provider or developer host can run them without Docker or Google accounts,
  software, registries, or hosted services.
- Contributors **shall** be able to build and test without registry credentials;
  publishing is restricted to authorized maintainers or release jobs.
- [container-supply-chain-inventory.md](governance/container-supply-chain-inventory.md)
  inventories every container image, tool download, package mirror,
  vulnerability database, signing mechanism, CI helper, registry, and identity
  provider, flagging any upstream dependency that still lives on `docker.io` or
  a hosted CI helper together with a workable independent alternative.
- **Acceptance:** `scripts/check-container-policy.py` passes (zero `Dockerfile`s,
  zero Google container/signing dependencies, zero `docker` CLI calls, every
  external image qualified, digest-pinned, and inventoried).

### WPM-R331 — Smallest practical runtimes and shared minimal base recipe

- **API image (`workforce-planning-management-service-with-rust/Containerfile`):**
  compiles `workforce-planning-management` as a fully static Linux MUSL
  executable (`x86_64-unknown-linux-musl` or `aarch64-unknown-linux-musl`) with
  `cargo-auditable` dependency metadata (`.dep-v0`) and `tikv-jemallocator`
  (WPM-D258, with `JEMALLOC_SYS_WITH_LG_PAGE=16` on `aarch64` so one binary runs
  on 4 KiB, 16 KiB, and 64 KiB ARM64 kernels). The build stage verifies actual
  linkage with `readelf` (no `INTERP`, no `NEEDED`, `.dep-v0` present). The
  runtime stage starts **`FROM scratch`** with only:
  - `/etc/ssl/certs/ca-certificates.crt` (TLS roots);
  - `/usr/share/zoneinfo` (IANA time-zone data, WPM-R315);
  - minimal `/etc/passwd` and `/etc/group` (`wpm`, UID/GID `10001:10001`);
  - `/app/workforce-planning-management` (mode `0555`) and `/app/config`;
  - `/app/os-data-packages.tsv` (recording exact `ca-certificates` and `tzdata`
    versions for SBOMs);
  no compiler, package manager, shell, or debugging tool, and executable-form
  `ENTRYPOINT ["/app/workforce-planning-management"]`.
- **UI image (`workforce-planning-management-ui-with-svelte/Containerfile`):**
  uses separate build, production-dependencies, and runtime stages. The runtime
  image runs `apt-get upgrade` on security updates, removes `npm`, `npx`,
  `corepack`, and `yarn`, carries only the Node 26 runtime, its shared
  libraries, CA certificates, time-zone data, `package.json`, locked production
  `node_modules`, and `build/`, sets explicit numeric `USER 10001:10001`, and
  uses executable-form `ENTRYPOINT ["node", "build"]`.
- **Shared minimal base recipe (`deploy/base/`):** version-controlled Debian
  `mmdebstrap` + `buildah` recipe (`build-debian-base.sh`, `packages.txt`,
  `test-debian-base.sh`, `Containerfile.rust-builder`,
  `Containerfile.node-runtime`) built from GPG-verified
  `https://deb.debian.org/debian` and
  `https://security.debian.org/debian-security`, with recorded package versions,
  tests, and rebuild instructions. Security-update ownership is assigned to the
  maintainer ([MAINTAINERS.md](../MAINTAINERS.md)).
- **Supporting images:** demo mail (`deploy/stalwart/Containerfile`) pulls from
  first-party `ghcr.io/stalwartlabs/stalwart` and `ghcr.io/stalwartlabs/cli`
  by digest with an explicit numeric `USER`. The PL/pgSQL check image
  (`workforce-planning-management-service-with-rust/postgres-check/Containerfile`)
  is named `Containerfile` and runs as explicit non-root `USER 999:999`.
- **Acceptance:** `scripts/container-build.sh all` builds every image with
  rootless Podman and confirms linkage, OCI labels, and numeric non-root `USER`.

### WPM-R332 — Privilege limits and secret mounts

- Every runtime container image runs as a non-root user with an explicit numeric
  `UID:GID` (separate from rootless Podman on the host).
- Compose stacks (`compose.yaml`, `compose.test.yaml`, `deploy/zot/compose.yaml`)
  and smoke runs start with `read_only: true`, `cap_drop: [ALL]`,
  `no-new-privileges`, explicit `tmpfs` only for required scratch paths,
  volumes only for durable data, explicit `cpus`, `mem_limit`, and `pids_limit`,
  no `privileged: true`, and no host engine socket mounts. Any extra permission
  needed by a third-party container is minimized, documented inline, and
  tested.
- Local development and demo ports bind to `127.0.0.1` only. `compose.yaml`
  separates database and cache onto an `internal: true` `backend` network.
- Secrets stay out of build contexts, image layers, build arguments, and logs.
  Alongside `axa`'s `DB_URL_FILE` (WPM-T490), the service supports `<SETTING>_FILE`
  secret mounts for `REDIS_URL_FILE`,
  `WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS_FILE`,
  `WORKFORCE_PLANNING_MANAGEMENT_CURSOR_KEY_FILE`,
  `WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_KEY_FILE`,
  `WORKFORCE_PLANNING_MANAGEMENT_SCIM_TOKEN_FILE`, and
  `WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_<NAME>_FILE`. Setting both the
  direct variable and its `_FILE` counterpart, or pointing `_FILE` at a missing,
  unreadable, or empty file, fails closed at start-up.
- **Acceptance:** unit tests in `src/compat.rs` cover direct, `_FILE`, legacy
  fallback, conflict, unreadable, empty, and webhook secret mounts;
  `scripts/check-container-policy.py` verifies compose hardening; and
  `scripts/container-smoke.sh` runs the API in `APP_ENV=production` with
  read-only secret mounts under `/run/secrets/`.

### WPM-R333 — Verification, vulnerability gate, SBOM, provenance, independent signing, and replaceable registry

- **Runtime verification:** `scripts/container-smoke.sh` tests the final API and
  UI images under the hardened runtime restrictions, checking startup,
  `/_health/live`, `/_health/ready`, `/_posture`, production fail-closed
  refusals, secret mounts, DNS on the container network, CA certificates, IANA
  time-zone handling inside `FROM scratch`, persistent database storage across a
  restart, UI-to-API saves (`scripts/demo-smoke.py`), and graceful `SIGTERM`
  shutdown: every container ends with status 0 (a `stop` that had to kill it
  fails). A production refusal counts only when it gives its own reason; the
  keyless API check runs with everything else in order.
- **Scanning and coverage gate:** `scripts/scan-image.sh` exports OCI archives
  and scans OS packages and application dependencies (including `cargo-auditable`
  crates embedded in the static API binary) with digest-pinned Trivy and
  `--list-all-pkgs`, enriched with the CISA Known Exploited Vulnerabilities
  (KEV) catalog. `scripts/evaluate-image-scan.py` verifies non-zero package
  coverage (`rust-binary` on the API image; `os-pkgs` and `node-pkg` on the UI
  image) before accepting zero findings, blocks builds and releases on any
  fixable `HIGH` or `CRITICAL` finding or any KEV entry, prints remaining
  unfixed `HIGH` and `CRITICAL` findings for review, and accepts exceptions in
  `deploy/scan-exceptions.json` only when each records `id`, `package`, `image`,
  `reason`, `owner`, `mitigation`, and an unexpired ISO `expires_on` date no
  more than 100 calendar days ahead, for a named image. A KEV catalog that
  cannot be downloaded, is missing or is empty stops the gate; only an explicit
  offline scan goes on, says `kev not checked`, and no release is made from it.
- **SBOM, provenance, independent signing, and offline verification:**
  `scripts/container-release.sh` produces portable `.oci.tar` archives,
  CycloneDX 1.5 SBOMs, and SLSA v1.0 / in-toto Statement v1 provenance for both
  API and UI images, then signs the release manifest, provenance, and image
  digests with an independently controlled Ed25519 key via OpenSSH
  (`ssh-keygen -Y sign`, namespace `wpm-container-release`).
  The UI's bill of materials lists every package in the image's own
  `node_modules`, not only the direct dependencies. A release refuses a
  checkout with uncommitted changes (`--allow-dirty` marks the revision
  `-dirty`) and an image whose version or revision label is not the one being
  signed; verification checks the labels again, from the archive.
  Both bills of materials must include versioned system packages (WPM-T725).
  Stop before writing a release manifest if either inventory is missing,
  empty, or malformed, or the API inventory lacks `ca-certificates` or `tzdata`.
  `scripts/container-verify.sh` checks every signature against a separately
  trusted `allowed_signers` file, verifies every OCI archive blob SHA-256 and
  manifest digest, checks OCI version and revision labels, and verifies SBOM and
  provenance subjects completely offline before loading or deploying.
- **Replaceable registry and archive retention:**
  `scripts/container-publish.sh` publishes verified images to any OCI registry
  named by `WORKFORCE_PLANNING_MANAGEMENT_CONTAINER_REGISTRY`. It copies the signed archives themselves with
  `skopeo`, keeping their digests, pushes by revision first and adds the version tags last, and refuses to move a
  version tag that serves other images; the release workflow refuses a tag that already has a release (WPM-D311). A self-hosted
  `zot` registry configuration lives in `deploy/zot/`. Portable `.oci.tar`
  archives and verification bundles are attached to each release.
- **Automated digest updates and recurring rescans:** `.github/dependabot.yml`
  watches every `Containerfile` (`package-ecosystem: "docker"`, 7-calendar-day
  cooldown) and `deploy/zot` (`docker-compose`); `scripts/check-image-digests.py`
  queries upstream OCI registries directly for digest proposals; and
  `.github/workflows/weekly.yml` rescans released API and UI images every week
  and runs the digest report.

### WPM-R334 — Independence testing

- `scripts/test-container-independence.sh` automates the four checks from
  [containerization-with-podman](containerization-with-podman/index.md):
  1. policy check (zero Docker/Google dependencies) and clean rootless Podman
     build;
  2. cached rebuild with `--network=none` where supported by the build host;
  3. air-gapped transfer of `.oci.tar` archives and verification material to an
     isolated directory, removal of local tags, offline signature/digest/SBOM/
     provenance verification against a separately trusted public key (including
     tamper-rejection self-tests), `podman load` without pulling from a
     registry, and execution of `scripts/container-smoke.sh`; and
  4. a structured report recording what passed, what was skipped (and why), and
     any remaining upstream provider dependencies.

## Decisions

- **WPM-D278 — Static MUSL `FROM scratch` API image plus `mmdebstrap` shared base recipe.**
  The API compiles statically with `musl`, `rustls` (`aws-lc-rs`, WPM-D251),
  `tikv-jemallocator` (WPM-D258), and `cargo-auditable`, so the runtime image
  needs no OS userland, shell, or package manager. The Node 26 UI image keeps
  its minimal Debian runtime without package managers. `deploy/base/` provides
  an auditable `mmdebstrap` + `buildah` Debian base recipe so builders and
  dynamic runtimes can be reconstructed from GPG-verified Debian packages without
  Docker Hub. *Rejected:* keeping `debian:stable-slim` for the API runtime
  (larger attack surface and OS packages the static binary does not use);
  dropping `tzdata` or `ca-certificates` (breaks WPM-R315 time-zone entries and
  outbound TLS).
- **WPM-D279 — Fail-closed `<SETTING>_FILE` secret mounts.**
  Every secret setting accepts a mounted file path under `<SETTING>_FILE` with
  trailing CR/LF trimmed. Supplying both the direct env var and `_FILE`, or an
  unreadable/empty file, stops start-up rather than guessing precedence or
  running with an empty secret. *Rejected:* silently preferring one over the
  other (masks misconfiguration); adding a separate secret-manager SDK (adds
  provider lock-in).
- **WPM-D280 — Independent Ed25519 signing (`ssh-keygen -Y`), portable OCI archives, and replaceable `zot` registry.**
  This replaces keyless `cosign` (Sigstore Fulcio/Rekor) and GitHub-bound
  `gh attestation verify` in `.github/workflows/release.yml` so release
  verification works offline against an independently controlled public key and
  never depends on Google, Sigstore, or GitHub services. `deploy/zot/` provides
  a vendor-neutral self-hosted OCI registry option; `ghcr.io` remains an
  optional hosted mirror selectable through
  `WORKFORCE_PLANNING_MANAGEMENT_CONTAINER_REGISTRY`. *Rejected:* keeping
  keyless Sigstore as the sole signature mechanism (requires hosted OIDC,
  Fulcio, and Rekor infrastructure).
  For system packages (WPM-T725), read the API archive's package list and
  the UI image's `dpkg-query` output. Check both sources before merging them
  into the respective bills of materials. A count of all components can
  include application dependencies even when every system package is missing.
- **WPM-D281 — Block fixable `HIGH` and `CRITICAL` findings and CISA KEV, with scanner coverage checks.**
  Raising the gate from fixable `CRITICAL` only (WPM-T580) to fixable `HIGH` or
  `CRITICAL` plus KEV (all severities), asserting `cargo-auditable` crate
  coverage in the API binary and OS/Node package coverage in the UI image, and
  requiring owner/reason/mitigation/expiry on every exception ensures a zero
  result cannot mask missing visibility. *Rejected:* accepting unverified zero
  counts or indefinite exceptions.

- **WPM-D311 — What is published is what was signed, and a released version is never moved.**
  Loading an archive into an engine and pushing it again may compress a layer differently, which publishes an image the
  signature does not name; so the archive is copied with `skopeo copy --preserve-digests` and the digest written is
  compared with the signed manifest's. A version tag that already serves other images stops the publication; one that
  serves the signed images is an interrupted run being finished. A correction is a new version. The owner may change this.

## Tasks

`WPM-T834` (plus completing `WPM-T833` and the release half of `WPM-T715`) is
tracked in [tasks.md](tasks.md).

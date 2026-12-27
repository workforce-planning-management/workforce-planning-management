# Container supply-chain inventory (WPM-R330)

> **Demo software, not yet ready for production use.** Synthetic data only.
> Maintained alongside
> [containerization-in-wpm.md](../containerization-in-wpm.md) and checked by
> `scripts/check-container-policy.py`. Verified digests fetched on 2026-12-26.

Every external container image, build tool, package mirror, vulnerability
database, signing mechanism, CI helper, registry, and identity provider used to
build, test, scan, sign, or run WPM containers is listed here. Upstream
dependencies that still live on `docker.io` or a hosted CI helper are flagged
with a workable independent alternative.

## 1. Container images

| Image reference | Version | Role | Uses `docker.io`? | Independent alternative |
| --- | --- | --- | --- | --- |
| `docker.io/library/rust:1.100.1-slim-bookworm@sha256:47145dcd375f5f2a29b245a79009b5a341c6001cf42e9bff5f5e5ab9f4abf16a` | 1.100.1-slim-bookworm | API build stage (static MUSL + `cargo-auditable`; runtime is `FROM scratch`) | Yes (build only) | `deploy/base/build-debian-base.sh` + `deploy/base/Containerfile.rust-builder` (`localhost/wpm-rust-builder:local`, pass `--build-arg BUILD_IMAGE=...`) |
| `docker.io/library/node:26-slim@sha256:a74d637856659a6f5bb7e8e815a0c9c0be1901711ae0d0279c1e8a53e8d0c27e` | 26-slim | UI build, deps, and runtime stages (package managers stripped in runtime) | Yes | `deploy/base/build-debian-base.sh` + `deploy/base/Containerfile.node-runtime` (`localhost/wpm-node-runtime:local`, pass `--build-arg NODE_IMAGE=...`) |
| `docker.io/library/postgres:19-alpine@sha256:6b82e2d3451fb17269ec8993e3aaad8e02f8d729c8c207a0a3cb83a3e938b6b8` | 19-alpine | Demo & test PostgreSQL (`compose.yaml`, `compose.test.yaml`, smoke tests) | Yes | Debian `postgresql-19` package from `apt.postgresql.org` installed on `localhost/wpm-debian-base:stable` |
| `docker.io/library/postgres:19@sha256:a3b48114862b375a73475637947e96ac529f8833eb805f85e9b3c7257e5f03e8` | 19 | CI service containers, `scripts/load-test.sh`, `postgres-check/Containerfile` | Yes | Debian `postgresql-19` package from `apt.postgresql.org` installed on `localhost/wpm-debian-base:stable` |
| `docker.io/library/redis:8-alpine@sha256:7c001f908c1ff6b7cb87fabf75dce17abea4de0f4a4a1e26d94a43a7c2a4ddb2` | 8-alpine | Demo, test, and CI Redis cache service | Yes | Debian `valkey-server` / `redis-server` package installed on `localhost/wpm-debian-base:stable` (Redis-wire-compatible) |
| `ghcr.io/stalwartlabs/stalwart:v1.3.2@sha256:387e8b7a1ff8b51356c67b7f9df2e4832d6f9015ed17237324a5d0207619028a` | v1.3.2 | Demo mail sink server (`deploy/stalwart/Containerfile`) | No (first-party GHCR) | Build from source at `https://github.com/stalwartlabs/mail-server` or mirror in self-hosted `zot` |
| `ghcr.io/stalwartlabs/cli:2.0.2@sha256:93ff3e9728aceea26862931ff073457a2252594633ae7a57d5583baab20e2a98` | 2.0.2 | Demo mail sink setup CLI (`deploy/stalwart/Containerfile`) | No (first-party GHCR) | Build from source at `https://github.com/stalwartlabs/cli` or mirror in self-hosted `zot` |
| `ghcr.io/aquasecurity/trivy:0.77.0@sha256:6c905f47039ccead7e05e9c452b9a880e02d5a410d7eb6b70fa71fd9f7f54a36` | 0.77.0 | Vulnerability scanner (`scripts/scan-image.sh`) | No (first-party GHCR) | Local Trivy binary (`TRIVY_BIN`) or Grype / OSV-Scanner; mirror image in self-hosted `zot` |
| `ghcr.io/project-zot/zot:v2.1.24@sha256:d8e106547699efc16c0267d7ff29efd7b17d93ecfc8c3b4d76437c2a690d9030` | v2.1.24 | Self-hosted replaceable OCI registry (`deploy/zot/compose.yaml`) | No (first-party GHCR) | Build zot from source (`https://github.com/project-zot/zot`) or use OCI archives directly without a registry |
| `quay.io/keycloak/keycloak:26.8.4@sha256:d6fa62cdbf02f731d58ecc23d26dc90d3696a7bd839d6452189ad19b454bb165` | 26.8.4 | Integration test IdP (`tests/keycloak.rs`) | No (Quay) | Mirror in self-hosted `zot`, or run `tests/oidc_entra.rs` (in-process OIDC provider) |

*Note on `scratch`:* The API runtime image uses `FROM scratch`, which is an empty
filesystem built into OCI builders and requires no external registry.

## 2. Tool downloads

| Tool | Source | Where used | Alternative |
| --- | --- | --- | --- |
| `cargo-auditable` 0.7.8 | `crates.io` | API `Containerfile` build stage (embeds `.dep-v0` crate metadata) | Vendor or mirror crates via Cargo `[source]` replacement |
| `cargo-cyclonedx` 0.5.10 | `crates.io` | `scripts/container-release.sh` (CycloneDX 1.5 SBOM) | `syft` or vendored Cargo source mirror |
| `sqlx-cli` 0.9.0 | `crates.io` | CI `api-db` job (`cargo sqlx prepare --check`) | Pre-installed binary or vendored Cargo mirror |
| `pnpm` 12.31.0 | `registry.npmjs.org` | UI `Containerfile` build stage, CI | Corepack-free local tarball or npm mirror (e.g. Verdaccio) |
| `rumdl` v0.3.0 | GitHub Releases (SHA-256 checked) | CI `docs` job | `cargo install rumdl` from `crates.io` |
| `gitleaks` 8.30.1 | GitHub Releases (SHA-256 checked) | CI `secrets` job | Build from source or host package |
| `zizmor` 1.33.1, `cargo-nextest` 0.9.154, `cargo-llvm-cov`, `cargo-mutants` 27.1.0, `oha` 1.17.0, `cargo-deny` 0.22.3 | GitHub Releases via `taiki-e/install-action` | CI jobs | Install from `crates.io` or host package manager |
| `podman`, `buildah`, `mmdebstrap`, `ssh-keygen` | Host OS distribution packages | Build, scan, sign, verify, smoke | Open-source distro packages; no Docker or Google software |

## 3. Package mirrors

| Mirror | Used for | Verification | Alternative |
| --- | --- | --- | --- |
| `https://deb.debian.org/debian` & `https://security.debian.org/debian-security` | `deploy/base/build-debian-base.sh` (`mmdebstrap`), container build stages | GPG-verified via `/usr/share/keyrings/debian-archive-keyring.gpg` | Any Debian mirror or local `apt-cacher-ng` / snapshot mirror |
| `https://apt.postgresql.org/pub/repos/apt` | `postgresql-19-plpgsql-check` in `postgres-check/Containerfile`, `postgresql-client-19` in CI `restore-drill` | GPG-verified PGDG archive key + exact version pin | Local apt mirror or Debian testing/backports archive |
| `https://crates.io` | Rust dependencies (`Cargo.lock`) | SHA-256 checksums in `Cargo.lock` + `cargo deny` | Vendored `cargo vendor` directory or private sparse registry |
| `https://registry.npmjs.org` | UI npm dependencies (`pnpm-lock.yaml`) | SHA-512 integrity hashes in `pnpm-lock.yaml` | Local pnpm store offline mirror or self-hosted npm registry |

## 4. Vulnerability databases

| Database | Source | Where used | Alternative / offline mode |
| --- | --- | --- | --- |
| Trivy vulnerability DB | `ghcr.io/aquasecurity/trivy-db` (downloaded by `scripts/scan-image.sh`, not pinned by date) | `scripts/scan-image.sh`, CI, weekly rescan | Pre-populate `SCAN_WORK_DIR/cache` and pass `--offline` / `SCAN_SKIP_DB_UPDATE=1` |
| CISA Known Exploited Vulnerabilities (KEV) | `https://www.cisa.gov/sites/default/files/feeds/known_exploited_vulnerabilities.json` | `scripts/scan-image.sh` + `scripts/evaluate-image-scan.py` | Supply cached copy via `SCAN_KEV_FILE=/path/to/kev.json` |
| RustSec advisory DB | `https://github.com/rustsec/advisory-db` | `cargo deny check` (CI `deny`, weekly) | Pre-clone locally and pass `--offline` to `cargo deny` |
| npm advisory DB | `registry.npmjs.org` | CI `ui` job (`pnpm audit`, advisory) | OSV / Trivy offline DB |

## 5. Signing, CI helpers, registries, and identity providers

| Category | Current component | Independent status and replacement |
| --- | --- | --- |
| Signing & verification | Local OpenSSH Ed25519 (`ssh-keygen -Y sign` / `verify`, namespace `wpm-container-release`), trust anchor `deploy/signing/allowed_signers` | **Independent.** No Google, Sigstore (Fulcio/Rekor), or GitHub OIDC required. Keys are held outside the repository by maintainers or release automation; verification runs offline. |
| Provenance & SBOM | `scripts/container-release.sh` (CycloneDX 1.5 SBOM + SLSA v1.0 / in-toto Statement v1 JSON signed with the release key) | **Independent.** Replaces GitHub-bound `actions/attest-build-provenance` and `gh attestation verify`. |
| OCI registry | Self-hosted `zot` (`deploy/zot/compose.yaml`, `WORKFORCE_PLANNING_MANAGEMENT_CONTAINER_REGISTRY`) with optional `ghcr.io` mirror and portable `.oci.tar` release archives | **Replaceable.** Any OCI Distribution v1.1 registry works via `scripts/container-publish.sh`; deployments can load verified `.oci.tar` archives directly without any registry. |
| CI platform | `.github/workflows/*.yml` calling repository scripts (`scripts/ci-local.sh`, `scripts/container-*.sh`) | **Replaceable.** Every check runs locally or on GitLab CI, Crow CI, Buildbot, or Woodpecker by invoking the same scripts. |
| CI helper (`zap` job) | `zaproxy/action-baseline` (SHA-pinned GitHub Action wrapping ZAP) | **Hosted wrapper flagged.** Replace on another CI provider with direct `podman run --rm ghcr.io/zaproxy/zaproxy:<ver>@sha256:<digest> zap-baseline.py -t ...`. |
| Digest update automation | `.github/dependabot.yml` (`docker`, `docker-compose`, `cargo`, `npm`, `github-actions`) | **Hosted helper flagged.** Replace on another host with `python3 scripts/check-image-digests.py --report` on a cron/timer. |
| Identity providers | Default: sibling PASETO key endpoint (`WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS_URL` or `_FILE`). Alternate: OIDC (`keycloak` feature with `quay.io/keycloak/keycloak`, or Entra ID) | **Deployer-chosen.** No Google account or Google identity service is required; offline static PASETO key sets work in air-gapped deployments. |

## 6. How to replace each external service

| External service | Replacement |
| --- | --- |
| Docker Hub (`docker.io`) | Run `deploy/base/build-debian-base.sh`, build `Containerfile.rust-builder` and `Containerfile.node-runtime`, and pass `--build-arg BUILD_IMAGE=...` / `--build-arg NODE_IMAGE=...` to `scripts/container-build.sh`. Install `postgresql-19` and `valkey-server` from signed Debian/PGDG packages for database and cache. |
| GitHub Container Registry (`ghcr.io`) | Start `deploy/zot/compose.yaml`, set `WORKFORCE_PLANNING_MANAGEMENT_CONTAINER_REGISTRY=127.0.0.1:5000/wpm`, and run `scripts/container-publish.sh`. Or transfer and verify `.oci.tar` bundles directly with `scripts/container-verify.sh --load`. |
| GitHub Actions | Run `sh scripts/ci-local.sh --smoke` / `--fast`, `scripts/container-build.sh`, `scripts/scan-image.sh`, `scripts/container-release.sh`, `scripts/container-verify.sh`, and `scripts/test-container-independence.sh` on any Linux host or CI runner with Podman. |
| Sigstore / Cosign keyless signing | Already replaced by OpenSSH Ed25519 (`ssh-keygen -Y`) in `scripts/container-release.sh` and `scripts/container-verify.sh`. |
| Google Cloud Run / Artifact Registry / accounts | Not used anywhere in WPM. `scripts/check-container-policy.py` fails if a Google container or signing dependency is introduced. |

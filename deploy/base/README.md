# Shared minimal Debian base recipe (`deploy/base/`)

Version-controlled recipe for reconstructing minimal Debian base, Rust builder,
and Node.js runtime OCI images from GPG-verified Debian packages (`mmdebstrap`
and `buildah`) without Docker Hub or Google services
([WPM-R331](../../spec/containerization-in-wpm.md),
[container-supply-chain-inventory.md](../../spec/governance/container-supply-chain-inventory.md)).

## Security-update ownership

Owned by the repository maintainer ([MAINTAINERS.md](../../MAINTAINERS.md)).
Rebuild on Debian security advisories, record updated package versions from
`/etc/wpm-base-packages.tsv`, and verify with `test-debian-base.sh` and
`scripts/scan-image.sh`.

## Rebuild (on Linux with `mmdebstrap`, `debian-archive-keyring`, `buildah`, and rootless `podman`)

```sh
bash deploy/base/build-debian-base.sh localhost/wpm-debian-base:stable
bash deploy/base/test-debian-base.sh localhost/wpm-debian-base:stable
```

To build the Docker-Hub-free Rust builder or Node runtime on top of it, fetch
and pin the SHA-256 checksums for the target release from
`static.rust-lang.org` or `nodejs.org/dist/<version>/SHASUMS256.txt`, then run:

```sh
podman build --format oci -f deploy/base/Containerfile.rust-builder \
  --build-arg RUSTUP_SHA256_X86_64=... \
  --build-arg RUSTUP_SHA256_AARCH64=... \
  -t localhost/wpm-rust-builder:local deploy/base

podman build --format oci -f deploy/base/Containerfile.node-runtime \
  --build-arg NODE_SHA256_X64=... \
  --build-arg NODE_SHA256_ARM64=... \
  -t localhost/wpm-node-runtime:local deploy/base
```

Then build WPM images without Docker Hub:

```sh
bash scripts/container-build.sh api --build-arg BUILD_IMAGE=localhost/wpm-rust-builder:local
bash scripts/container-build.sh ui  --build-arg NODE_IMAGE=localhost/wpm-node-runtime:local
```

## Contents

- `packages.txt` — explicit Debian package list (`ca-certificates`, `tzdata`).
- `build-debian-base.sh` — rootless `mmdebstrap --mode=unshare` + `buildah` builder.
- `test-debian-base.sh` — non-root, read-only, cap-dropped smoke check.
- `Containerfile.rust-builder` — pinned Rust toolchain installer.
- `Containerfile.node-runtime` — pinned Node.js runtime installer.

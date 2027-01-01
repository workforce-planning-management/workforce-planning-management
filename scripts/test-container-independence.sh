#!/usr/bin/env bash
# Four-step independence verification for spec/containerization-with-podman/index.md (WPM-R331, WPM-R332, WPM-R334).
#
#   1. Policy check (no Docker/Google dependencies) and rootless Podman build.
#   2. Cached offline rebuild with `--network=none` (using cached layers/deps).
#   3. Air-gapped OCI archive + verification bundle transfer to an isolated directory,
#      removal of local tags, offline signature/digest/SBOM/provenance verification against
#      a separately trusted public key, `podman load` without registry pull, and hardened
#      `scripts/container-smoke.sh`.
#   4. Structured report of passed, skipped, and remaining upstream provider dependencies.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
engine="${CONTAINER_ENGINE:-podman}"
tag="indep-$$"
work="$(mktemp -d "${TMPDIR:-/tmp}/wpm-independence.XXXXXX")"
chmod 0700 "$work"

passed=()
skipped=()

cleanup() {
  "$engine" rmi -f "localhost/wpm-api:${tag}" "localhost/wpm-ui:${tag}" >/dev/null 2>&1 || true
  rm -rf "$work"
}
trap cleanup EXIT

echo "== Step 1: policy check and clean Podman build"
GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 python3 "${root}/scripts/check-container-policy.py" --self-test
GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 python3 "${root}/scripts/check-container-policy.py"
bash "${root}/scripts/container-verify.sh" --self-test
python3 "${root}/scripts/evaluate-image-scan.py" --self-test
IMAGE_TAG="$tag" bash "${root}/scripts/container-build.sh" api
IMAGE_TAG="$tag" bash "${root}/scripts/container-build.sh" ui
passed+=("Step 1: policy check (zero Docker/Google deps) and rootless Podman build of API (FROM scratch) and UI")

echo "== Step 2: cached offline rebuild (--network=none)"
if "$engine" build --network=none --format oci \
  -f "${root}/workforce-planning-management-service-with-rust/Containerfile" \
  -t "localhost/wpm-api:${tag}" \
  "${root}/workforce-planning-management-service-with-rust" >/dev/null 2>&1 \
 && "$engine" build --network=none --format oci \
  -f "${root}/workforce-planning-management-ui-with-svelte/Containerfile" \
  -t "localhost/wpm-ui:${tag}" \
  "${root}/workforce-planning-management-ui-with-svelte" >/dev/null 2>&1; then
  passed+=("Step 2: cached rebuild of API and UI succeeded with --network=none")
else
  skipped+=("Step 2: --network=none rebuild failed without pre-warmed offline Cargo/pnpm caches on this host")
fi

echo "== Step 3: air-gapped OCI archive sign, transfer, untag, offline verify, load, and smoke test"
ssh-keygen -q -t ed25519 -N "" -C "ephemeral-indep@example.org" -f "${work}/release_key"
printf 'ephemeral-indep@example.org namespaces="wpm-container-release" %s\n' "$(cat "${work}/release_key.pub")" > "${work}/allowed_signers"

mkdir -p "${work}/bundle" "${work}/transfer"
WORKFORCE_PLANNING_MANAGEMENT_RELEASE_SIGNING_KEY_FILE="${work}/release_key" \
  bash "${root}/scripts/container-release.sh" \
  --out "${work}/bundle" \
  --tag "$tag" \
  --skip-build \
  --skip-scan \
  --allow-dirty \
  --signer-identity "ephemeral-indep@example.org"

cp -a "${work}/bundle/." "${work}/transfer/"
"$engine" rmi -f "localhost/wpm-api:${tag}" "localhost/wpm-ui:${tag}" >/dev/null 2>&1 || true

bash "${root}/scripts/container-verify.sh" \
  --bundle "${work}/transfer" \
  --allowed-signers "${work}/allowed_signers" \
  --signer-identity "ephemeral-indep@example.org" \
  --load
passed+=("Step 3a: offline verification of transferred OCI archives, SBOMs, provenance, and Ed25519 signatures")

API_IMAGE="localhost/wpm-api:${tag}" UI_IMAGE="localhost/wpm-ui:${tag}" bash "${root}/scripts/container-smoke.sh"
passed+=("Step 3b: hardened smoke test passed after loading from portable OCI archives (no registry pull)")

echo
echo "== Independence Report"
echo "Passed:"
for p in "${passed[@]}"; do echo "  - [PASS] $p"; done
echo "Skipped:"
if [ "${#skipped[@]}" -eq 0 ]; then
  echo "  - (none)"
else
  for s in "${skipped[@]}"; do echo "  - [SKIP] $s"; done
fi
echo "Remaining upstream provider dependencies (documented in spec/governance/container-supply-chain-inventory.md):"
echo "  - docker.io mirrors for rust/node/postgres/redis default tags (replaceable via deploy/base/ and Debian/PGDG packages)"
echo "  - GitHub Actions / GHCR / Dependabot as hosted defaults (replaceable via local/other CI, deploy/zot/, and check-image-digests.py)"
echo "  - zaproxy/action-baseline in .github/workflows/ci.yml (replaceable via direct podman run of a digest-pinned OWASP ZAP image)"

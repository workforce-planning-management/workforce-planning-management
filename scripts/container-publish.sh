#!/usr/bin/env bash
# Verify and publish signed WPM container release bundles to any replaceable OCI registry
# (e.g., self-hosted zot from deploy/zot/, or GHCR) (WPM-R333, WPM-D280).
#
# Usage:
#   WORKFORCE_PLANNING_MANAGEMENT_CONTAINER_REGISTRY=127.0.0.1:5000/wpm \
#     scripts/container-publish.sh --bundle ./release-bundle \
#     --allowed-signers deploy/signing/allowed_signers \
#     --signer-identity release@workforce-planning-management.example
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
engine="${CONTAINER_ENGINE:-podman}"
registry="${WORKFORCE_PLANNING_MANAGEMENT_CONTAINER_REGISTRY:-}"
bundle=""
allowed_signers="${root}/deploy/signing/allowed_signers"
signer_identity="${WORKFORCE_PLANNING_MANAGEMENT_RELEASE_SIGNER_IDENTITY:-release@workforce-planning-management.example}"

while [ $# -gt 0 ]; do
  case "$1" in
    --bundle) bundle="$2"; shift 2 ;;
    --allowed-signers) allowed_signers="$2"; shift 2 ;;
    --signer-identity) signer_identity="$2"; shift 2 ;;
    --registry) registry="$2"; shift 2 ;;
    *) echo "unknown option: $1" >&2; exit 64 ;;
  esac
done

[ -n "$registry" ] || { echo "set WORKFORCE_PLANNING_MANAGEMENT_CONTAINER_REGISTRY or --registry" >&2; exit 2; }
[ -n "$bundle" ] && [ -d "$bundle" ] || { echo "missing --bundle DIR" >&2; exit 2; }

bash "${root}/scripts/container-verify.sh" \
  --bundle "$bundle" \
  --allowed-signers "$allowed_signers" \
  --signer-identity "$signer_identity" \
  --load

version="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["version"])' "${bundle}/release-manifest.json")"
revision="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["revision"])' "${bundle}/release-manifest.json")"
tls_args=()
case "${registry}" in
  127.0.0.1:*|localhost:*) tls_args=(--tls-verify=false) ;;
esac

source_tag="${IMAGE_TAG:-local}"
for key in wpm-api wpm-ui; do
  expected_digest="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["images"][sys.argv[2]]["manifest_digest"])' "${bundle}/release-manifest.json" "$key")"
  dest="${registry%/}/${key}"
  "$engine" tag "localhost/${key}:${source_tag}" "${dest}:v${version}"
  "$engine" tag "localhost/${key}:${source_tag}" "${dest}:${revision}"
  digfile="$(mktemp)"
  "$engine" push "${tls_args[@]+"${tls_args[@]}"}" --digestfile "$digfile" "${dest}:v${version}"
  pushed="$(cat "$digfile")"
  rm -f "$digfile"
  "$engine" push "${tls_args[@]+"${tls_args[@]}"}" "${dest}:${revision}"
  echo "ok: pushed ${dest}:v${version} (${pushed}; signed manifest ${expected_digest})"
done

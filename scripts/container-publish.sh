#!/usr/bin/env bash
# Verify and publish signed WPM container release bundles to any replaceable OCI registry
# (e.g., self-hosted zot from deploy/zot/, or GHCR) (WPM-R333, WPM-D280).
#
# Usage:
#   WORKFORCE_PLANNING_MANAGEMENT_CONTAINER_REGISTRY=127.0.0.1:5000/wpm \
#     scripts/container-publish.sh --bundle ./release-bundle \
#     --allowed-signers deploy/signing/allowed_signers \
#     --signer-identity release@workforce-planning-management.example
#
# With `--arch amd64 --arch arm64` the bundle holds both architectures (WPM-R336): each image is pushed as
# `vX.Y.Z-<arch>`, and then `vX.Y.Z` and the revision serve both. Both architectures are verified before the
# first push.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
engine="${CONTAINER_ENGINE:-podman}"
registry="${WORKFORCE_PLANNING_MANAGEMENT_CONTAINER_REGISTRY:-}"
bundle=""
allowed_signers="${root}/deploy/signing/allowed_signers"
signer_identity="${WORKFORCE_PLANNING_MANAGEMENT_RELEASE_SIGNER_IDENTITY:-release@workforce-planning-management.example}"
arches=()

while [ $# -gt 0 ]; do
  case "$1" in
    --bundle) bundle="$2"; shift 2 ;;
    --allowed-signers) allowed_signers="$2"; shift 2 ;;
    --signer-identity) signer_identity="$2"; shift 2 ;;
    --registry) registry="$2"; shift 2 ;;
    --arch) arches+=("$2"); shift 2 ;;
    *) echo "unknown option: $1" >&2; exit 64 ;;
  esac
done

[ -n "$registry" ] || { echo "set WORKFORCE_PLANNING_MANAGEMENT_CONTAINER_REGISTRY or --registry" >&2; exit 2; }
[ -n "$bundle" ] && [ -d "$bundle" ] || { echo "missing --bundle DIR" >&2; exit 2; }

tls_args=()
case "${registry}" in
  127.0.0.1:*|localhost:*) tls_args=(--tls-verify=false) ;;
esac
source_tag="${IMAGE_TAG:-local}"

# No `--arch` is one unnamed architecture: the files and tags a single local build makes.
[ "${#arches[@]}" -gt 0 ] || arches=("")
if [ "${arches[0]}" != "" ] && [ "$(printf '%s\n' "${arches[@]}" | sort | tr '\n' ' ')" != "amd64 arm64 " ]; then
  echo "a multi-architecture release is published whole: give --arch amd64 and --arch arm64" >&2
  exit 64
fi

# Verify every architecture before anything is pushed.
for arch in "${arches[@]}"; do
  bash "${root}/scripts/container-verify.sh" \
    --bundle "$bundle" \
    --allowed-signers "$allowed_signers" \
    --signer-identity "$signer_identity" \
    ${arch:+--arch "$arch"}
done

first_manifest="${bundle}/release-manifest${arches[0]:+-${arches[0]}}.json"
version="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["version"])' "$first_manifest")"
revision="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["revision"])' "$first_manifest")"

for arch in "${arches[@]}"; do
  suffix="${arch:+-${arch}}"
  manifest="${bundle}/release-manifest${suffix}.json"
  got="$(python3 -c 'import json,sys; m=json.load(open(sys.argv[1])); print(m["version"], m["revision"])' "$manifest")"
  [ "$got" = "$version $revision" ] || { echo "${manifest} is for ${got}, not ${version} ${revision}" >&2; exit 1; }
done

push_ref() {
  local ref="$1" digfile
  digfile="$(mktemp)"
  "$engine" push "${tls_args[@]+"${tls_args[@]}"}" --digestfile "$digfile" "$ref"
  pushed="$(cat "$digfile")"
  rm -f "$digfile"
}

for arch in "${arches[@]}"; do
  suffix="${arch:+-${arch}}"
  manifest="${bundle}/release-manifest${suffix}.json"
  bash "${root}/scripts/container-verify.sh" \
    --bundle "$bundle" \
    --allowed-signers "$allowed_signers" \
    --signer-identity "$signer_identity" \
    ${arch:+--arch "$arch"} \
    --load >/dev/null
  for key in wpm-api wpm-ui; do
    expected_digest="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["images"][sys.argv[2]]["manifest_digest"])' "$manifest" "$key")"
    dest="${registry%/}/${key}"
    # Loading takes the local name, so tag and push before the next architecture is loaded.
    "$engine" tag "localhost/${key}:${source_tag}" "${dest}:v${version}${suffix}"
    push_ref "${dest}:v${version}${suffix}"
    echo "ok: pushed ${dest}:v${version}${suffix} (${pushed}; signed manifest ${expected_digest})"
    if [ -z "$arch" ]; then
      "$engine" tag "localhost/${key}:${source_tag}" "${dest}:${revision}"
      push_ref "${dest}:${revision}"
    fi
  done
done

[ -n "${arches[0]}" ] || exit 0

# One tag, and the revision, that serve both.
for key in wpm-api wpm-ui; do
  dest="${registry%/}/${key}"
  list="localhost/wpm-release-list-${key}:${version}"
  "$engine" manifest rm "$list" >/dev/null 2>&1 || true
  "$engine" manifest create "$list" >/dev/null
  for arch in "${arches[@]}"; do
    "$engine" manifest add "${tls_args[@]+"${tls_args[@]}"}" "$list" "docker://${dest}:v${version}-${arch}" >/dev/null
  done
  found="$("$engine" manifest inspect "$list" | python3 -c 'import json,sys; print(" ".join(sorted(m["platform"]["architecture"] for m in json.load(sys.stdin)["manifests"])))')"
  [ "$found" = "amd64 arm64" ] || { echo "${dest}: the joined image holds '${found}', not amd64 and arm64" >&2; exit 1; }
  for tag in "v${version}" "$revision"; do
    "$engine" manifest push --all "${tls_args[@]+"${tls_args[@]}"}" "$list" "docker://${dest}:${tag}"
    echo "ok: ${dest}:${tag} serves linux/amd64 and linux/arm64"
  done
  "$engine" manifest rm "$list" >/dev/null
done

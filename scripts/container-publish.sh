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
# `<revision>-<arch>`, the revision then serves both, and only after that are `vX.Y.Z-<arch>` and `vX.Y.Z` added. Both
# architectures are verified before the first push, and a version tag that already serves other images stops it.
# Needs skopeo, which copies the signed archives without changing their digests (WPM-D311).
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

# The archive is copied as it was signed: `skopeo copy --preserve-digests` either keeps the manifest digest or fails, where
# loading and pushing again may recompress a layer and publish an image the signature does not name (WPM-D311).
skopeo="${SKOPEO:-skopeo}"
command -v "$skopeo" >/dev/null 2>&1 || { echo "skopeo is required to publish the signed archives unchanged" >&2; exit 2; }

# A registry on this machine speaks plain HTTP; any other is reached over TLS.
tls=()
tls_from=()
tls_to=()
case "${registry}" in
  127.0.0.1:*|localhost:*)
    tls=(--tls-verify=false)
    tls_from=(--src-tls-verify=false)
    tls_to=(--dest-tls-verify=false) ;;
esac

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

work="$(mktemp -d "${TMPDIR:-/tmp}/wpm-publish.XXXXXX")"
trap 'rm -rf "$work"' EXIT

signed_digest() { # image, architecture
  python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["images"][sys.argv[2]]["manifest_digest"])' \
    "${bundle}/release-manifest${2:+-$2}.json" "$1"
}

# The image digests a tag serves, sorted: those a list holds, or the one image's own.
served() { # file holding the raw manifest
  python3 -c 'import hashlib,json,sys
raw = open(sys.argv[1], "rb").read()
held = json.loads(raw).get("manifests")
print(" ".join(sorted(m["digest"] for m in held) if held else ["sha256:" + hashlib.sha256(raw).hexdigest()]))' "$1"
}

signed() { # image
  for arch in "${arches[@]}"; do signed_digest "$1" "$arch"; done | sort | tr '\n' ' ' | sed 's/ $//'
}

# A released version is never moved (WPM-R333): a version tag that serves anything else than the signed images stops the
# publication. One that already serves them is a run being finished. It is looked for before the first push, and again,
# strictly, before the first version tag: a registry may not answer for a repository that nothing has been pushed to yet.
refuse_a_moved_version() { # "strict" when an unreadable answer must stop the publication
  local key dest
  for key in wpm-api wpm-ui; do
    dest="${registry%/}/${key}"
    if "$skopeo" inspect --raw ${tls[@]+"${tls[@]}"} "docker://${dest}:v${version}" >"$work/found" 2>"$work/err"; then
      [ "$(served "$work/found")" = "$(signed "$key")" ] || {
        echo "refusing: ${dest}:v${version} already exists and serves other images; release a new version" >&2
        exit 1
      }
    elif [ "$1" = "strict" ] && ! grep -Eqi 'manifest unknown|name unknown|not found' "$work/err"; then
      cat "$work/err" >&2
      echo "refusing: cannot tell whether ${dest}:v${version} already exists" >&2
      exit 1
    fi
  done
}
refuse_a_moved_version lenient

copy() { # source, destination
  "$skopeo" copy --preserve-digests ${tls_from[@]+"${tls_from[@]}"} ${tls_to[@]+"${tls_to[@]}"} "$1" "$2"
}

# A list of both architectures' images, pushed under one tag, and read back.
push_list() { # image, tag
  local dest="${registry%/}/$1" list="localhost/wpm-release-list-$1:${version}"
  "$engine" manifest rm "$list" >/dev/null 2>&1 || true
  "$engine" manifest create "$list" >/dev/null
  for arch in "${arches[@]}"; do
    "$engine" manifest add ${tls[@]+"${tls[@]}"} "$list" "docker://${dest}:${revision}-${arch}" >/dev/null
  done
  "$engine" manifest push --all ${tls[@]+"${tls[@]}"} "$list" "docker://${dest}:$2"
  "$engine" manifest rm "$list" >/dev/null
  "$skopeo" inspect --raw ${tls[@]+"${tls[@]}"} "docker://${dest}:$2" >"$work/found"
  [ "$(served "$work/found")" = "$(signed "$1")" ] || { echo "${dest}:$2 does not serve the signed images" >&2; exit 1; }
  echo "ok: ${dest}:$2 serves linux/amd64 and linux/arm64"
}

# By revision first, each digest checked against the signed manifest; the version tag is added only after all of them.
for arch in "${arches[@]}"; do
  suffix="${arch:+-${arch}}"
  for key in wpm-api wpm-ui; do
    ref="${registry%/}/${key}:${revision}${suffix}"
    "$skopeo" copy --preserve-digests --digestfile "$work/digest" ${tls_to[@]+"${tls_to[@]}"} \
      "oci-archive:${bundle}/${key}${suffix}.oci.tar" "docker://${ref}"
    expected="$(signed_digest "$key" "$arch")"
    [ "$(cat "$work/digest")" = "$expected" ] || {
      echo "${ref} was pushed as $(cat "$work/digest"), not the signed ${expected}" >&2
      exit 1
    }
    echo "ok: pushed ${ref} (${expected})"
  done
done
if [ -n "${arches[0]}" ]; then
  for key in wpm-api wpm-ui; do push_list "$key" "$revision"; done
fi

refuse_a_moved_version strict
for key in wpm-api wpm-ui; do
  dest="${registry%/}/${key}"
  if [ -z "${arches[0]}" ]; then
    copy "docker://${dest}:${revision}" "docker://${dest}:v${version}"
    echo "ok: ${dest}:v${version}"
    continue
  fi
  for arch in "${arches[@]}"; do
    copy "docker://${dest}:${revision}-${arch}" "docker://${dest}:v${version}-${arch}"
  done
  push_list "$key" "v${version}"
done

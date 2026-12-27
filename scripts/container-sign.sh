#!/usr/bin/env bash
# Sign a release bundle made by `scripts/container-release.sh` with an independently controlled Ed25519 key
# (`ssh-keygen -Y sign`, namespace `wpm-container-release`) (WPM-R333, WPM-R336, WPM-D280).
#
# Usage:
#   WORKFORCE_PLANNING_MANAGEMENT_RELEASE_SIGNING_KEY_FILE=/path/to/ed25519 \
#     scripts/container-sign.sh --bundle DIR [--arch amd64|arm64]
set -euo pipefail

bundle=""
arch=""
while [ $# -gt 0 ]; do
  case "$1" in
    --bundle) bundle="$2"; shift 2 ;;
    --arch) arch="$2"; shift 2 ;;
    *) echo "unknown option: $1" >&2; exit 64 ;;
  esac
done
suffix="${arch:+-${arch}}"

[ -n "$bundle" ] && [ -d "$bundle" ] || { echo "missing --bundle DIR" >&2; exit 2; }
key_file="${WORKFORCE_PLANNING_MANAGEMENT_RELEASE_SIGNING_KEY_FILE:-}"
[ -n "$key_file" ] && [ -f "$key_file" ] || {
  echo "set WORKFORCE_PLANNING_MANAGEMENT_RELEASE_SIGNING_KEY_FILE to an Ed25519 private key file" >&2
  exit 2
}

echo "== signing manifest and provenance with OpenSSH Ed25519"
for name in "release-manifest${suffix}.json" "wpm-api${suffix}.provenance.intoto.json" \
  "wpm-ui${suffix}.provenance.intoto.json"; do
  rm -f "${bundle}/${name}.sig"
  ssh-keygen -Y sign -f "$key_file" -n wpm-container-release "${bundle}/${name}"
done

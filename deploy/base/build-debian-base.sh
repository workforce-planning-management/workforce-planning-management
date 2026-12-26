#!/usr/bin/env bash
# Build a minimal Debian base OCI image from GPG-verified Debian packages using
# mmdebstrap and Buildah — without Docker Hub or Google services (WPM-R331).
#
# Usage:
#   bash deploy/base/build-debian-base.sh [tag]
#
# Environment:
#   DEBIAN_SUITE    default: bookworm
#   DEBIAN_MIRROR   default: https://deb.debian.org/debian
#   SECURITY_MIRROR default: https://security.debian.org/debian-security
#   DEBIAN_KEYRING  default: /usr/share/keyrings/debian-archive-keyring.gpg
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
image_tag="${1:-localhost/wpm-debian-base:stable}"
suite="${DEBIAN_SUITE:-bookworm}"
mirror="${DEBIAN_MIRROR:-https://deb.debian.org/debian}"
security_mirror="${SECURITY_MIRROR:-https://security.debian.org/debian-security}"
keyring="${DEBIAN_KEYRING:-/usr/share/keyrings/debian-archive-keyring.gpg}"
packages_file="${script_dir}/packages.txt"

command -v mmdebstrap >/dev/null 2>&1 || { echo "mmdebstrap is required (install mmdebstrap and debian-archive-keyring on Linux)" >&2; exit 2; }
command -v buildah >/dev/null 2>&1 || { echo "buildah is required" >&2; exit 2; }
[ -f "$keyring" ] || { echo "Debian archive keyring not found at $keyring" >&2; exit 2; }

include="$(grep -vE '^\s*(#|$)' "$packages_file" | paste -sd, -)"
work="$(mktemp -d "${TMPDIR:-/tmp}/wpm-debian-base.XXXXXX")"
container=""
cleanup() {
  if [ -n "$container" ]; then
    buildah rm "$container" >/dev/null 2>&1 || true
  fi
  rm -rf "$work"
}
trap cleanup EXIT

cat >"${work}/sources.list" <<EOF
deb [signed-by=${keyring}] ${mirror} ${suite} main
deb [signed-by=${keyring}] ${security_mirror} ${suite}-security main
deb [signed-by=${keyring}] ${mirror} ${suite}-updates main
EOF

echo "== mmdebstrap ${suite} (${include})"
mmdebstrap \
  --variant=minbase \
  --mode=unshare \
  --include="${include}" \
  --aptopt="Dir::Etc::Trusted=\"${keyring}\"" \
  --aptopt="Acquire::Check-Valid-Until=true" \
  "${suite}" \
  "${work}/rootfs.tar" \
  "${work}/sources.list"

echo "== assembling OCI image ${image_tag} with buildah"
container="$(buildah from scratch)"
buildah add "$container" "${work}/rootfs.tar" /
buildah run "$container" -- sh -eu -c '
  dpkg-query -W -f="${Package}\t${Version}\n" | sort > /etc/wpm-base-packages.tsv
  groupadd --system --gid 10001 wpm 2>/dev/null || printf "wpm:x:10001:\n" >> /etc/group
  useradd --system --uid 10001 --gid 10001 --home-dir /app --no-create-home --shell /usr/sbin/nologin wpm 2>/dev/null \
    || printf "wpm:x:10001:10001:wpm:/app:/sbin/nologin\n" >> /etc/passwd
  rm -rf /var/lib/apt/lists/* /var/cache/apt/archives/* /tmp/*
'
buildah config \
  --label org.opencontainers.image.title="wpm-debian-base" \
  --label "org.opencontainers.image.description=Minimal Debian ${suite} base built with mmdebstrap and buildah" \
  --label org.opencontainers.image.licenses="MIT OR Apache-2.0" \
  --user 10001:10001 \
  "$container"
buildah commit --format oci "$container" "$image_tag"
echo "built ${image_tag}"

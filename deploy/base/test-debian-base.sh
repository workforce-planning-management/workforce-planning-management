#!/usr/bin/env bash
# Smoke test for the shared minimal Debian base image built by build-debian-base.sh.
set -euo pipefail

image="${1:-localhost/wpm-debian-base:stable}"
engine="${CONTAINER_ENGINE:-podman}"

echo "== verifying ${image}"
"$engine" run --rm --read-only --cap-drop ALL --security-opt no-new-privileges \
  --user 10001:10001 --pids-limit 64 --memory 128m \
  "$image" /bin/sh -eu -c '
    test "$(id -u)" = "10001"
    test "$(id -g)" = "10001"
    test -s /etc/ssl/certs/ca-certificates.crt
    test -d /usr/share/zoneinfo/Asia
    test -s /etc/wpm-base-packages.tsv
  '
echo "ok: ${image} passed non-root read-only smoke test"

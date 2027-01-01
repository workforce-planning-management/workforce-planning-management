#!/usr/bin/env bash
# Build WPM OCI container images with rootless Podman (WPM-R330, WPM-R331).
#
#   scripts/container-build.sh [api|ui|stalwart|postgres-check|all] [--build-arg KEY=VAL ...]
#
# Environment:
#   CONTAINER_ENGINE  default: podman
#   IMAGE_TAG         default: local
#   VERSION           default: crate version from service Cargo.toml
#   REVISION          default: git rev-parse HEAD (or "unknown"), with "-dirty" when the checkout has uncommitted changes
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
engine="${CONTAINER_ENGINE:-podman}"
tag="${IMAGE_TAG:-local}"
target="${1:-all}"
shift || true

extra_args=("$@")
version="${VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' "${root}/workforce-planning-management-service-with-rust/Cargo.toml" | head -n 1)}"
revision="${REVISION:-}"
if [ -z "$revision" ]; then
  revision="$(git -C "$root" rev-parse HEAD 2>/dev/null || echo unknown)"
  [ -z "$(git -C "$root" status --porcelain 2>/dev/null)" ] || revision="${revision}-dirty"
fi

verify_image() {
  local image="$1"
  local expected_user="$2"
  local actual_user actual_ver actual_rev
  actual_user="$("$engine" inspect "$image" --format '{{ .Config.User }}')"
  if [ "$actual_user" != "$expected_user" ]; then
    echo "ERROR: ${image} Config.User is '${actual_user}', expected '${expected_user}'" >&2
    exit 1
  fi
  actual_ver="$("$engine" inspect "$image" --format '{{ index .Config.Labels "org.opencontainers.image.version" }}')"
  actual_rev="$("$engine" inspect "$image" --format '{{ index .Config.Labels "org.opencontainers.image.revision" }}')"
  if [ "$actual_ver" != "$version" ] || [ "$actual_rev" != "$revision" ]; then
    echo "ERROR: ${image} is labelled version=${actual_ver} revision=${actual_rev}, not ${version} ${revision}" >&2
    exit 1
  fi
  echo "ok: built ${image} (user=${actual_user}, version=${actual_ver}, revision=${actual_rev})"
}

build_api() {
  "$engine" build --format oci \
    -f "${root}/workforce-planning-management-service-with-rust/Containerfile" \
    --build-arg "VERSION=${version}" \
    --build-arg "REVISION=${revision}" \
    "${extra_args[@]+"${extra_args[@]}"}" \
    -t "localhost/wpm-api:${tag}" \
    "${root}/workforce-planning-management-service-with-rust"
  verify_image "localhost/wpm-api:${tag}" "10001:10001"
}

build_ui() {
  "$engine" build --format oci \
    -f "${root}/workforce-planning-management-ui-with-svelte/Containerfile" \
    --build-arg "VERSION=${version}" \
    --build-arg "REVISION=${revision}" \
    "${extra_args[@]+"${extra_args[@]}"}" \
    -t "localhost/wpm-ui:${tag}" \
    "${root}/workforce-planning-management-ui-with-svelte"
  verify_image "localhost/wpm-ui:${tag}" "10001:10001"
}

build_stalwart() {
  "$engine" build --format oci \
    -f "${root}/deploy/stalwart/Containerfile" \
    "${extra_args[@]+"${extra_args[@]}"}" \
    -t "localhost/wpm-stalwart:${tag}" \
    "${root}/deploy/stalwart"
  echo "ok: built localhost/wpm-stalwart:${tag}"
}

build_pg_check() {
  "$engine" build --format oci \
    -f "${root}/workforce-planning-management-service-with-rust/postgres-check/Containerfile" \
    "${extra_args[@]+"${extra_args[@]}"}" \
    -t "localhost/wpm-postgres-check:${tag}" \
    "${root}/workforce-planning-management-service-with-rust/postgres-check"
  echo "ok: built localhost/wpm-postgres-check:${tag}"
}

case "$target" in
  api) build_api ;;
  ui) build_ui ;;
  stalwart) build_stalwart ;;
  postgres-check) build_pg_check ;;
  all)
    build_api
    build_ui
    build_stalwart
    build_pg_check
    ;;
  *)
    echo "usage: $0 [api|ui|stalwart|postgres-check|all] [--build-arg KEY=VAL ...]" >&2
    exit 64
    ;;
esac

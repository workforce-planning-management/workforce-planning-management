#!/usr/bin/env bash
# Scan container images built here for known vulnerabilities (WPM-T580, WPM-R333, WPM-D281).
#
#   scripts/scan-image.sh localhost/wpm-api:local localhost/wpm-ui:local
#
# For each image, in Podman's local storage:
#   1. Exports an OCI archive (`podman save --format oci-archive`).
#   2. Scans OS packages, Node packages, and `cargo-auditable` crates embedded in the static
#      API binary using digest-pinned Trivy with `--list-all-pkgs`.
#   3. Evaluates the report via `scripts/evaluate-image-scan.py` (verifying non-zero package
#      coverage, blocking any fixable HIGH or CRITICAL finding or CISA KEV entry not covered by
#      a valid non-expired exception in `deploy/scan-exceptions.json`, and listing remaining
#      unfixed HIGH/CRITICAL findings for review).
#
# Settings:
#   SCAN_DETAIL=0           print summary lines only, not the Trivy table
#   SCAN_COUNTS_FILE        append one summary line per image to this file
#   SCAN_WORK_DIR           work directory for OCI archives, reports, and DB cache
#   SCAN_SKIP_DB_UPDATE=1   reuse cached vulnerability DB without network access
#   SCAN_KEV_FILE           path to cached CISA KEV JSON (avoids downloading it)
#   SCAN_OFFLINE=1          skip both DB download and CISA KEV download; without SCAN_KEV_FILE the summary says
#                           `kev not checked`, and no release is made from it. Otherwise a failed KEV download stops the scan.
#   CONTAINER_ENGINE        default: podman
#   EXCEPTIONS_FILE         default: deploy/scan-exceptions.json
set -euo pipefail

TRIVY_VERSION=0.77.0 # keep the same as the tag in TRIVY_IMAGE
TRIVY_IMAGE="ghcr.io/aquasecurity/trivy:0.77.0@sha256:6c905f47039ccead7e05e9c452b9a880e02d5a410d7eb6b70fa71fd9f7f54a36"
KEV_URL="https://www.cisa.gov/sites/default/files/feeds/known_exploited_vulnerabilities.json"

root="$(cd "$(dirname "$0")/.." && pwd)"
engine="${CONTAINER_ENGINE:-podman}"
exceptions="${EXCEPTIONS_FILE:-${root}/deploy/scan-exceptions.json}"
offline="${SCAN_OFFLINE:-0}"
skip_db="${SCAN_SKIP_DB_UPDATE:-$offline}"

[ "$#" -ge 1 ] || { echo "usage: $0 <image> [<image> ...]" >&2; exit 2; }

work="${SCAN_WORK_DIR:-$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/scan-image.XXXXXX")}"
mkdir -p "$work/cache"

trivy() {
  "$engine" run --rm --security-opt label=disable -v "$work:/work" "$TRIVY_IMAGE" --cache-dir /work/cache "$@"
}

if [ "$skip_db" != "1" ]; then
  echo "== Trivy ${TRIVY_VERSION}: downloading the current vulnerability database (not pinned)"
  trivy image --download-db-only --quiet
else
  echo "== Trivy ${TRIVY_VERSION}: offline mode (reusing cached vulnerability database)"
fi
database="$(trivy version --format json | python3 -c 'import json,sys; d=json.load(sys.stdin); print((d.get("VulnerabilityDB") or {}).get("UpdatedAt","unknown")[:10])')"

kev_args=()
if [ -n "${SCAN_KEV_FILE:-}" ]; then
  kev_args=(--kev "$SCAN_KEV_FILE")
elif [ "$offline" = "1" ]; then
  kev_args=(--kev-not-checked)
else
  kev_file="$work/cisa-kev.json"
  if ! curl -fsSL --max-time 30 --retry 3 --retry-all-errors -o "$kev_file" "$KEV_URL"; then
    echo "could not download the CISA KEV list, so the gate cannot be applied (SCAN_OFFLINE=1 scans without it)" >&2
    exit 1
  fi
  kev_args=(--kev "$kev_file")
fi

failed=0
number=0
for image in "$@"; do
  number=$((number + 1))
  archive="image-${number}.oci.tar"
  oci_dir="image-${number}.oci"
  report="report-${number}.json"
  echo
  echo "== $image"
  rm -rf "$work/$archive" "$work/$oci_dir"
  "$engine" save --format oci-archive --output "$work/$archive" "$image"
  mkdir -p "$work/$oci_dir"
  tar -xf "$work/$archive" -C "$work/$oci_dir"

  trivy image --input "/work/$oci_dir" --scanners vuln --skip-db-update --list-all-pkgs --quiet \
    --exit-code 0 --format json --output "/work/$report"

  if [ "${SCAN_DETAIL:-1}" != "0" ]; then
    trivy image --input "/work/$oci_dir" --scanners vuln --skip-db-update --quiet \
      --severity HIGH,CRITICAL --exit-code 0 --format table || true
  fi

  set +e
  eval_out="$(python3 "${root}/scripts/evaluate-image-scan.py" \
    --report "$work/$report" \
    --image "$image" \
    --exceptions "$exceptions" \
    "${kev_args[@]}" 2>&1)"
  eval_rc=$?
  set -e

  echo "$eval_out"
  summary_line="$(printf '%s\n' "$eval_out" | head -n 1)"
  line="Image scan of \`$image\` (Trivy ${TRIVY_VERSION}, vulnerability database of ${database}): ${summary_line}"
  [ -z "${GITHUB_STEP_SUMMARY:-}" ] || echo "- $line" >> "$GITHUB_STEP_SUMMARY"
  [ -z "${SCAN_COUNTS_FILE:-}" ] || echo "$line" >> "$SCAN_COUNTS_FILE"

  if [ "$eval_rc" -ne 0 ]; then
    echo "gate: FAILED for $image" >&2
    failed=1
  else
    echo "gate: PASSED for $image"
  fi
  rm -rf "$work/$archive" "$work/$oci_dir"
done

exit "$failed"

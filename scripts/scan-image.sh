#!/usr/bin/env bash
# Scan container images built here for known vulnerabilities (WPM-T580).
#
#   scripts/scan-image.sh localhost/wpm-api:ci localhost/wpm-ui:ci
#
# For each image, in Podman's local storage:
#   1. every HIGH and CRITICAL finding is listed, fixed or not, and counted. This never fails the run;
#   2. a CRITICAL finding that has a fix available fails the run (exit 1), after every image has been scanned.
#
# The scanner is Trivy, run as a container pinned by digest like every other image here
# (scripts/check-actions-pinned.py reads this file). To move it: look up the new tag's index digest, change
# TRIVY_IMAGE, and run this script on both images. Dependabot does not read this file.
#
# What is not pinned: the vulnerability database. Trivy downloads the current one each time this runs, so the same
# image can pass today and fail tomorrow. That is the point of the scan, and it means a red run may have nothing to
# do with the change being tested.
#
# What it covers: the operating-system packages in the image, and the Node packages in the interface image. The
# service binary is not built with cargo-auditable, so Trivy cannot see the crates inside it; cargo deny reads
# Cargo.lock for those (the deny job in ci.yml).
#
# Settings:
#   SCAN_DETAIL=0        print the counts only, not the table of findings
#   SCAN_COUNTS_FILE     also append one line of counts for each image to this file (the release notes use it)
#   SCAN_WORK_DIR        where the image archives and the database go (default: a new directory under RUNNER_TEMP or TMPDIR)
#   CONTAINER_ENGINE     default podman
set -euo pipefail

TRIVY_VERSION=0.77.0 # keep the same as the tag in TRIVY_IMAGE
TRIVY_IMAGE="ghcr.io/aquasecurity/trivy:0.77.0@sha256:6c905f47039ccead7e05e9c452b9a880e02d5a410d7eb6b70fa71fd9f7f54a36"

engine="${CONTAINER_ENGINE:-podman}"
[ "$#" -ge 1 ] || { echo "usage: $0 <image> [<image> ...]" >&2; exit 2; }

work="${SCAN_WORK_DIR:-$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/scan-image.XXXXXX")}"
mkdir -p "$work/cache"

trivy() {
  "$engine" run --rm --security-opt label=disable -v "$work:/work" "$TRIVY_IMAGE" --cache-dir /work/cache "$@"
}

echo "== Trivy ${TRIVY_VERSION}: downloading the current vulnerability database (not pinned)"
trivy image --download-db-only --quiet
trivy version
database=$(trivy version --format json | python3 -c 'import json,sys; print(json.load(sys.stdin)["VulnerabilityDB"]["UpdatedAt"][:10])')

failed=0
number=0
for image in "$@"; do
  number=$((number + 1))
  archive="image-${number}.tar"
  report="report-${number}.json"
  echo
  echo "== $image"
  rm -f "$work/$archive"
  "$engine" save --output "$work/$archive" "$image"

  # 1. The record: every HIGH and CRITICAL finding, fixed or not. Never fails.
  trivy image --input "/work/$archive" --scanners vuln --skip-db-update --quiet \
    --severity HIGH,CRITICAL --exit-code 0 --format json --output "/work/$report"
  counts=$(python3 - "$work/$report" <<'PY'
import json, sys

found = {"CRITICAL": [0, 0], "HIGH": [0, 0]}
for result in json.load(open(sys.argv[1])).get("Results") or []:
    for finding in result.get("Vulnerabilities") or []:
        tally = found.get(finding.get("Severity"))
        if tally is not None:
            tally[0] += 1
            tally[1] += finding.get("Status") == "fixed"
print(
    f"critical {found['CRITICAL'][0]} ({found['CRITICAL'][1]} with a fix available), "
    f"high {found['HIGH'][0]} ({found['HIGH'][1]} with a fix available)"
)
PY
  )
  line="Image scan of \`$image\` (Trivy ${TRIVY_VERSION}, vulnerability database of ${database}): ${counts}."
  echo "$line"
  [ -z "${GITHUB_STEP_SUMMARY:-}" ] || echo "- $line" >> "$GITHUB_STEP_SUMMARY"
  [ -z "${SCAN_COUNTS_FILE:-}" ] || echo "$line" >> "$SCAN_COUNTS_FILE"
  if [ "${SCAN_DETAIL:-1}" != 0 ]; then
    trivy image --input "/work/$archive" --scanners vuln --skip-db-update --quiet \
      --severity HIGH,CRITICAL --exit-code 0 --format table
  fi

  # 2. The gate: a CRITICAL finding with a fix available.
  if trivy image --input "/work/$archive" --scanners vuln --skip-db-update --quiet \
    --severity CRITICAL --ignore-unfixed --exit-code 1 --format table; then
    echo "gate: no critical finding with a fix available in $image"
  else
    echo "gate: FAILED, $image has a critical finding with a fix available (or the scan itself failed)" >&2
    failed=1
  fi
  rm -f "$work/$archive"
done

exit "$failed"

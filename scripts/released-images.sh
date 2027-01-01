#!/usr/bin/env bash
# Name every image a release published, from its asset names on stdin, so the weekly scan can require each of them
# (WPM-R333). Releases that attach `wpm-api*.oci.tar` published `<registry>/wpm-api` and `wpm-ui`; earlier ones
# published the API alone, as `<registry>-api`. Every image is tagged with the release's own tag, `v` included.
#
#   gh release view TAG --json assets --jq '.assets[].name' | scripts/released-images.sh TAG REGISTRY
set -euo pipefail

tag="${1:?usage: released-images.sh TAG REGISTRY}"
base="${2:?usage: released-images.sh TAG REGISTRY}"
assets="$(cat)"

has() { grep -Eq "^$1(-[a-z0-9]+)?\.oci\.tar\$" <<< "$assets"; }

if has wpm-api; then
  echo "${base}/wpm-api:${tag}"
else
  echo "${base}-api:${tag}"
fi
if has wpm-ui; then
  echo "${base}/wpm-ui:${tag}"
fi

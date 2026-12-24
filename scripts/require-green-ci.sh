#!/usr/bin/env bash
# Exit 0 only when the CI workflow has succeeded on COMMIT (WPM-T799). `release.yml` runs it before anything is built, so a tag on a
# commit whose CI failed, was cancelled, is still running or never ran publishes nothing.
#
#   GH_TOKEN=… scripts/require-green-ci.sh COMMIT       COMMIT is the full 40-character SHA
#
# Needs `gh` and the right to read the repository's workflow runs. When CI is still running, wait for it and re-run the job.
set -euo pipefail

commit=${1:-}
[[ "$commit" =~ ^[0-9a-f]{40}$ ]] || { echo "usage: $0 COMMIT (the full SHA)"; exit 64; }
repo=${GITHUB_REPOSITORY:-$(gh repo view --json nameWithOwner --jq .nameWithOwner)}

# A run on a pull request tests a merge that is not this commit, so only a run on `main` or one started by hand counts.
runs=$(gh run list --repo "$repo" --workflow ci.yml --commit "$commit" --limit 50 \
  --json conclusion,event,status,url \
  --jq '.[] | select(.event == "push" or .event == "workflow_dispatch") | [.status, .conclusion, .url] | @tsv')
if [ -z "$runs" ]; then
  echo "refusing: CI never ran on $commit"
  exit 1
fi
echo "$runs"
if grep -q "^completed"$'\t'"success"$'\t' <<<"$runs"; then
  echo "CI succeeded on $commit"
  exit 0
fi
echo "refusing: no CI run succeeded on $commit. Wait for the run or start one again, then re-run this job."
exit 1

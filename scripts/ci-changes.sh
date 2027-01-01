#!/bin/sh
# Which CI jobs or local projects a set of changed files needs. Reads paths, one per line, on stdin.
#
# Default (no flag): prints GitHub Actions outputs:
#   rust=true|false     matcher, API unit/check tests, MSRV, cargo deny, coverage
#   service=true|false  API Postgres/Redis/OIDC/Keycloak/load/container jobs
#   ui=true|false       clinician UI, Playwright, UI container image
#   site=true|false     GitHub Pages documentation site
#   swift=true|false    iOS app
#   kotlin=true|false   Android app
#
# With --local-projects: prints space-separated local ci-local.sh project names (`matcher service ui site swift kotlin docs`)
# for the changed files, deferring cross-project census checks (e.g. UI -> Rust censuses) to CI / --fast.
# With --needs-script-docs: prints `true` or `false` (whether script/hook harness tests should run in --smoke).
#
# An unknown path sets everything, so a new kind of file runs everything until it is listed here.
# `scripts/test-ci-changes.sh` scans tests and site sync scripts for external file reads and fails if one would miss its
# project.
set -eu

mode="ci"
case "${1:-}" in
  "") ;;
  --local-projects) mode="local" ;;
  --needs-script-docs) mode="script-docs" ;;
  *)
    echo "usage: sh scripts/ci-changes.sh [--local-projects | --needs-script-docs]" >&2
    exit 64
    ;;
esac

rust=false
service=false
ui=false
site=false
swift=false
kotlin=false

l_matcher=false
l_service=false
l_ui=false
l_site=false
l_swift=false
l_kotlin=false
l_docs=false
l_script_docs=false

while IFS= read -r path; do
  [ -n "$path" ] || continue
  case "$path" in
    # Per-project changelogs and pure doc/lint scripts: docs checks only.
    workforce-planning-management-*/CHANGELOG.md | workforce-planning-management.github.io/CHANGELOG.md)
      l_docs=true ;;
    .rumdl.toml | scripts/trace.py | scripts/test-trace.py | scripts/status.py | scripts/llms.py | scripts/check-links.py | scripts/check-days.py | \
    scripts/check-licenses.py | scripts/check-actions-pinned.py | scripts/check-job-timeouts.py | \
    scripts/check-private-identifiers.py | scripts/check-container-policy.py | scripts/check-image-digests.py | \
    scripts/evaluate-image-scan.py | scripts/lint-markdown.sh)
      l_docs=true
      l_script_docs=true ;;
    scripts/container-*.sh | scripts/scan-image.sh | scripts/test-container-independence.sh | deploy/*)
      rust=true
      service=true
      ui=true
      l_docs=true
      l_script_docs=true ;;
    # Local CI & hook scripts: test scripts + docs locally, all jobs in CI.
    scripts/ci-changes.sh | scripts/ci-local.sh | scripts/test-ci-changes.sh | scripts/test-ci-local.sh | \
    scripts/install-hooks.sh | .githooks/*)
      rust=true
      service=true
      ui=true
      site=true
      swift=true
      kotlin=true
      l_docs=true
      l_script_docs=true ;;
    scripts/check-checked-arithmetic.py)
      rust=true
      service=true
      l_service=true
      l_docs=true
      l_script_docs=true ;;
    scripts/load-test.sh)
      rust=true
      service=true
      l_service=true
      l_docs=true
      l_script_docs=true ;;
    # Toolchain pin covers both Rust crates locally and all Rust jobs in CI.
    rust-toolchain.toml)
      rust=true
      service=true
      l_matcher=true
      l_service=true ;;
    # Spec files read by service tests AND synced by the site.
    spec/worldwide.md)
      rust=true
      site=true
      l_service=true
      l_site=true
      l_docs=true ;;
    spec/index.md)
      site=true
      l_site=true
      l_docs=true ;;
    # Spec files read by service tests (non-ignored checks & unit tests, or include_str!).
    spec/operations/deployment.md | spec/governance/personal-data-inventory.md | spec/governance/cryptography-inventory.md | \
    spec/equality-impact/register.md | spec/governance/processor-inputs.md | spec/rust-tracing-stack.md)
      rust=true
      l_service=true
      l_docs=true ;;
    # Read by tests/event_outbox.rs (#[ignore] DB binary).
    spec/integrations.md)
      rust=true
      service=true
      l_service=true
      l_docs=true ;;
    # Documents synced by workforce-planning-management.github.io/scripts/sync-content.mjs.
    index.md | README.md | INSTALL.md | docs/tutorials/* | docs/compare/* | docs/faq/*)
      site=true
      l_site=true
      l_docs=true ;;
    # Privacy notices are read by both UI (tests/unit/privacy-notice.test.ts) and the site.
    locales/*/privacy/*)
      ui=true
      site=true
      l_ui=true
      l_site=true
      l_docs=true ;;
    locales/*)
      site=true
      l_site=true
      l_docs=true ;;
    # Matcher lockfile is also read by service's cryptography_inventory check.
    workforce-planning-management-matcher-with-rust/Cargo.lock)
      rust=true
      l_matcher=true
      l_service=true ;;
    workforce-planning-management-matcher-with-rust/*.md | workforce-planning-management-matcher-with-rust/*/*.md)
      rust=true
      l_matcher=true
      l_docs=true ;;
    workforce-planning-management-matcher-with-rust/*)
      rust=true
      l_matcher=true ;;
    # Domain source files read by UI unit tests (money.test.ts, ergonomics.test.ts, countries.test.ts, untranslated.test.ts).
    workforce-planning-management-service-with-rust/crates/workforce-planning-management-domain/src/*)
      rust=true
      service=true
      ui=true
      l_service=true
      l_ui=true ;;
    # The messages the service and both apps share (WPM-D275), read by a UI unit test too.
    workforce-planning-management-service-with-rust/tests/contracts/mobile/*.json)
      rust=true
      service=true
      ui=true
      swift=true
      kotlin=true
      l_service=true
      l_ui=true
      l_swift=true
      l_kotlin=true ;;
    workforce-planning-management-service-with-rust/*.md | workforce-planning-management-service-with-rust/*/*.md)
      rust=true
      service=true
      l_service=true
      l_docs=true ;;
    workforce-planning-management-service-with-rust/*)
      rust=true
      service=true
      l_service=true ;;
    # UI files read by service checks (cryptography_inventory, no_union_membership, openapi::the_ui_copy_is_current).
    workforce-planning-management-ui-with-svelte/pnpm-lock.yaml | \
    workforce-planning-management-ui-with-svelte/content/locales/en-001/ui.json | \
    workforce-planning-management-ui-with-svelte/src/lib/api/openapi.json)
      ui=true
      rust=true
      l_ui=true ;;
    # no_union_membership.rs scans UI source/locales/tests in CI (`rust=true`); locally run `ui` and defer Rust censuses to CI.
    workforce-planning-management-ui-with-svelte/*.md | workforce-planning-management-ui-with-svelte/*/*.md)
      ui=true
      l_ui=true
      l_docs=true ;;
    workforce-planning-management-ui-with-svelte/*)
      ui=true
      rust=true
      l_ui=true ;;
    workforce-planning-management.github.io/*.md | workforce-planning-management.github.io/*/*.md)
      site=true
      l_site=true
      l_docs=true ;;
    workforce-planning-management.github.io/*)
      site=true
      l_site=true ;;
    workforce-planning-management-mobile-app-with-swift/*.md | workforce-planning-management-mobile-app-with-swift/*/*.md)
      swift=true
      l_swift=true
      l_docs=true ;;
    workforce-planning-management-mobile-app-with-swift/*)
      swift=true
      l_swift=true ;;
    workforce-planning-management-mobile-app-with-kotlin/*.md | workforce-planning-management-mobile-app-with-kotlin/*/*.md)
      kotlin=true
      l_kotlin=true
      l_docs=true ;;
    workforce-planning-management-mobile-app-with-kotlin/*)
      kotlin=true
      l_kotlin=true ;;
    # Documents and root metadata checked by docs gates only.
    *.md | spec/* | AGENTS/* | docs/* | skills/* | LICENSES/* | llms.txt | llms.json | CITATION.cff | CODEOWNERS)
      l_docs=true ;;
    *)
      rust=true
      service=true
      ui=true
      site=true
      swift=true
      kotlin=true
      l_matcher=true
      l_service=true
      l_ui=true
      l_site=true
      l_swift=true
      l_kotlin=true
      l_docs=true
      l_script_docs=true ;;
  esac
done

case "$mode" in
  ci)
    echo "rust=$rust"
    echo "service=$service"
    echo "ui=$ui"
    echo "site=$site"
    echo "swift=$swift"
    echo "kotlin=$kotlin"
    ;;
  local)
    out=""
    [ "$l_matcher" = true ] && out="$out matcher"
    [ "$l_service" = true ] && out="$out service"
    [ "$l_ui" = true ] && out="$out ui"
    [ "$l_site" = true ] && out="$out site"
    [ "$l_swift" = true ] && out="$out swift"
    [ "$l_kotlin" = true ] && out="$out kotlin"
    [ "$l_docs" = true ] && out="$out docs"
    printf '%s\n' "${out# }"
    ;;
  script-docs)
    echo "$l_script_docs"
    ;;
esac

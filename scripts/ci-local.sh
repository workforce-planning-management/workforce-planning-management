#!/bin/sh
# One command for the local gates. See spec/local-ci-cd.md and spec/testing.md.
#
#   sh scripts/ci-local.sh --smoke           cheap-first local smoke checks; defers integration/DB/browser/containers to CI
#   sh scripts/ci-local.sh --changed [base]  classify changed files via scripts/ci-changes.sh --local-projects (defaults to --smoke)
#   sh scripts/ci-local.sh --fast            fmt, clippy (--all-targets), rustdoc, bench compile, UI/site checks/builds, doc checks
#   sh scripts/ci-local.sh --list            the gates, without running them (combinable with --smoke, --fast, --changed)
#
# Prints a table of gate, result and seconds, and keeps each gate's output in target/ci-local/<gate>.log.
# By default, --smoke stops on the first failing gate (--keep-going overrides), while --fast runs every gate even
# after a failure (--fail-fast overrides). Exit status: 0 all passed, 1 a gate failed, 2 a gate could not run.
# A gate that cannot run says SKIP and why, and fails unless WPM_CI_ALLOW_SKIP=1.
#
# Strips kache/shims from PATH and unsets RUSTC_WRAPPER / CARGO_BUILD_RUSTC_WRAPPER / CC_KNOWN_WRAPPER_CUSTOM / *kache*
# compiler vars without setting CC=/usr/bin/cc. Set WPM_CI_KEEP_CACHE=1 to keep it.
#
# WPM_CI_ONLY="matcher service ui site swift kotlin docs" (space-separated) runs only those projects' gates.
set -u

unset $(git rev-parse --local-env-vars) 2>/dev/null || true

root="$(cd "$(dirname "$0")/.." && pwd)"
matcher="$root/workforce-planning-management-matcher-with-rust"
service="$root/workforce-planning-management-service-with-rust"
ui="$root/workforce-planning-management-ui-with-svelte"
site="$root/workforce-planning-management.github.io"
swift="$root/workforce-planning-management-mobile-app-with-swift"
kotlin="$root/workforce-planning-management-mobile-app-with-kotlin"
logs="$root/target/ci-local"

usage() {
  echo "usage: sh scripts/ci-local.sh [--smoke | --fast] [--changed [base]] [--list] [--fail-fast | --keep-going]" >&2
  exit 64
}

mode=""
list_only=no
changed=no
changed_base=""
fail_fast=""

while [ $# -gt 0 ]; do
  case "$1" in
    --smoke | --fast)
      [ -z "$mode" ] || usage
      mode="$1"
      ;;
    --list)
      list_only=yes
      ;;
    --changed)
      changed=yes
      if [ $# -ge 2 ]; then
        case "$2" in
          -*) ;;
          *) shift; changed_base="$1" ;;
        esac
      fi
      ;;
    --fail-fast)
      fail_fast=yes
      ;;
    --keep-going)
      fail_fast=no
      ;;
    *)
      usage
      ;;
  esac
  shift
done

if [ -z "$mode" ]; then
  if [ "$changed" = yes ]; then
    mode="--smoke"
  elif [ "$list_only" = yes ]; then
    mode="--fast"
  else
    usage
  fi
fi

if [ -z "$fail_fast" ]; then
  if [ "$mode" = "--smoke" ]; then
    fail_fast=yes
  else
    fail_fast=no
  fi
fi

if [ "${WPM_CI_KEEP_CACHE:-}" != "1" ]; then
  PATH="$(printf '%s' "$PATH" | tr ':' '\n' | grep -v 'kache/shims' | paste -sd: -)"
  export PATH
  unset RUSTC_WRAPPER CARGO_BUILD_RUSTC_WRAPPER CC_KNOWN_WRAPPER_CUSTOM
  case "${CC:-}" in *kache*) unset CC ;; esac
  case "${CXX:-}" in *kache*) unset CXX ;; esac
  case "${HOST_CC:-}" in *kache*) unset HOST_CC ;; esac
  case "${HOST_CXX:-}" in *kache*) unset HOST_CXX ;; esac
fi

only="${WPM_CI_ONLY:-}"
script_docs=false
if [ "${WPM_SMOKE_SCRIPT_TESTS:-}" = "1" ]; then
  script_docs=true
fi
site_direct=true

collect_worktree_changes() {
  {
    git -c core.quotePath=false -C "$root" diff --name-only HEAD 2>/dev/null || true
    git -c core.quotePath=false -C "$root" diff --cached --name-only 2>/dev/null || true
    git -c core.quotePath=false -C "$root" ls-files --others --exclude-standard 2>/dev/null || true
  } | awk 'NF && !seen[$0]++'
}

if [ "$changed" = yes ]; then
  changed_files=""
  changed_scope=""
  if [ -n "$changed_base" ]; then
    resolved_base="$changed_base"
    if [ "$changed_base" = "upstream" ]; then
      resolved_base="$(git -C "$root" rev-parse --verify '@{upstream}' 2>/dev/null || git -C "$root" merge-base HEAD origin/main 2>/dev/null || true)"
      [ -n "$resolved_base" ] || {
        echo "ci-local: --changed upstream: no @{upstream} or origin/main merge-base found" >&2
        exit 64
      }
      changed_scope="upstream..HEAD + working tree"
    else
      git -C "$root" cat-file -e "$resolved_base^{commit}" 2>/dev/null || {
        echo "ci-local: --changed: unknown base revision '$changed_base'" >&2
        exit 64
      }
      changed_scope="$changed_base..HEAD + working tree"
    fi
    changed_files="$({
      git -c core.quotePath=false -C "$root" diff --name-only "$resolved_base" HEAD 2>/dev/null || true
      collect_worktree_changes
    } | awk 'NF && !seen[$0]++')"
  else
    wt="$(collect_worktree_changes)"
    if [ -n "$wt" ]; then
      changed_files="$wt"
      changed_scope="working tree"
    elif git -C "$root" rev-parse --verify HEAD~1 >/dev/null 2>&1; then
      changed_files="$(git -c core.quotePath=false -C "$root" diff --name-only HEAD~1 HEAD | awk 'NF && !seen[$0]++')"
      changed_scope="HEAD~1..HEAD"
    else
      [ "$list_only" = yes ] || echo "ci-local: no parent commit (HEAD~1) and working tree is clean; nothing to run." >&2
      exit 0
    fi
  fi

  if [ -z "$changed_files" ]; then
    [ "$list_only" = yes ] || echo "ci-local: no changed files ($changed_scope); nothing to run locally." >&2
    exit 0
  fi

  if [ -z "$only" ]; then
    only="$(printf '%s\n' "$changed_files" | sh "$root/scripts/ci-changes.sh" --local-projects)"
  fi
  if [ "$script_docs" = false ]; then
    script_docs="$(printf '%s\n' "$changed_files" | sh "$root/scripts/ci-changes.sh" --needs-script-docs)"
  fi
  site_direct=false
  if printf '%s\n' "$changed_files" | grep -q '^workforce-planning-management\.github\.io/'; then
    site_direct=true
  fi
  if [ -z "$only" ]; then
    [ "$list_only" = yes ] || echo "ci-local: no local projects affected ($changed_scope); nothing to run." >&2
    exit 0
  fi
  [ "$list_only" = yes ] || printf 'ci-local (%s, changed in %s): projects: %s\n' "$mode" "$changed_scope" "$only" >&2
fi

for project in $only; do
  case "$project" in
    matcher | service | ui | site | swift | kotlin | docs) ;;
    *)
      echo "WPM_CI_ONLY: unknown project '$project' (use matcher, service, ui, site, swift, kotlin, docs)" >&2
      exit 64
      ;;
  esac
done

project_of() { # gate name -> the project it checks
  case "$1" in
    matcher-*) echo matcher ;;
    service-*) echo service ;;
    ui-*) echo ui ;;
    site-*) echo site ;;
    swift-*) echo swift ;;
    kotlin-*) echo kotlin ;;
    *) echo docs ;;
  esac
}

selected() { # gate name
  [ -z "$only" ] && return 0
  case " $only " in *" $(project_of "$1") "*) return 0 ;; esac
  return 1
}

rows=""
failed=0
skipped=0
off=0

record() { # name, result, seconds, note
  rows="$rows$(printf '%-28s %-5s %6s  %s' "$1" "$2" "$3" "$4")
"
  [ "$list_only" = yes ] || printf '%s\t%s\t%s\t%s\n' "$1" "$2" "$3" "$4" >>"$logs/results.tsv"
}

gate() { # name, directory, command
  if [ "$list_only" = yes ]; then
    selected "$1" && printf '%s\n' "$1"
    return
  fi
  if [ "$fail_fast" = yes ] && [ "$failed" -gt 0 ]; then
    return
  fi
  if ! selected "$1"; then
    off=$((off + 1))
    record "$1" off - "not in WPM_CI_ONLY"
    return
  fi
  printf '%s ... ' "$1" >&2
  start=$(date +%s)
  if (cd "$2" && sh -c "$3") >"$logs/$1.log" 2>&1; then
    result=pass
  else
    result=FAIL
    failed=$((failed + 1))
  fi
  seconds=$(($(date +%s) - start))
  printf '%s (%ss)\n' "$result" "$seconds" >&2
  record "$1" "$result" "$seconds" ""
}

skip() { # name, why
  if [ "$list_only" = yes ]; then
    selected "$1" && printf '%s\n' "$1"
    return
  fi
  if [ "$fail_fast" = yes ] && [ "$failed" -gt 0 ]; then
    return
  fi
  if ! selected "$1"; then
    off=$((off + 1))
    record "$1" off - "not in WPM_CI_ONLY"
    return
  fi
  printf '%s ... SKIP: %s\n' "$1" "$2" >&2
  skipped=$((skipped + 1))
  record "$1" SKIP - "$2"
}

[ "$list_only" = yes ] || { mkdir -p "$logs" && : >"$logs/results.tsv"; }

have_swift_tools() {
  command -v swift >/dev/null 2>&1 && { xcodebuild -version >/dev/null 2>&1 || swift --version >/dev/null 2>&1; }
}
have_android_tools() {
  command -v java >/dev/null 2>&1 || return 1
  if [ -n "${ANDROID_HOME:-}" ] && [ -d "$ANDROID_HOME" ]; then
    export ANDROID_HOME
    return 0
  fi
  for candidate in "$HOME/Library/Android/sdk" "$HOME/Android/Sdk"; do
    if [ -d "$candidate" ]; then
      ANDROID_HOME="$candidate"
      export ANDROID_HOME
      return 0
    fi
  done
  return 1
}
find_lily() {
  if [ -n "${LILY_DESIGN_SYSTEM_DIR:-}" ] && [ -d "$LILY_DESIGN_SYSTEM_DIR/lily-design-system-swift" ]; then
    printf '%s\n' "$LILY_DESIGN_SYSTEM_DIR"
    return 0
  fi
  for candidate in \
    "$root/../../lilydesignsystem/lily-design-system" \
    "$root/../lily-design-system"; do
    if [ -d "$candidate/lily-design-system-swift" ]; then
      (cd "$candidate" && pwd)
      return 0
    fi
  done
  return 1
}

if [ "$mode" = "--smoke" ]; then
  # Stage 1: zero-build formatting, checked arithmetic, UI lint, docs checks, and site sync.
  gate matcher-fmt "$matcher" "cargo fmt --check"
  gate service-fmt "$service" "cargo fmt --all --check"
  gate service-checked-arithmetic "$root" "python3 scripts/check-checked-arithmetic.py"
  if [ "$list_only" = yes ] || [ -d "$ui/node_modules/.bin" ]; then
    gate ui-lint "$ui" "pnpm lint"
  else
    skip ui-lint "run pnpm install in workforce-planning-management-ui-with-svelte first"
  fi
  gate docs-trace "$root" "python3 scripts/test-trace.py"
  gate docs-status "$root" "python3 scripts/status.py --check"
  gate docs-llms "$root" "python3 scripts/llms.py --check"
  gate docs-links "$root" "python3 scripts/check-links.py"
  gate docs-days "$root" "python3 scripts/check-days.py"
  gate docs-licenses "$root" "python3 scripts/check-licenses.py"
  gate docs-released-migrations "$root" "python3 scripts/check-released-migrations.py --self-test && python3 scripts/check-released-migrations.py"
  gate docs-actions-pinned "$root" "python3 scripts/check-actions-pinned.py"
  gate docs-container-policy "$root" "python3 scripts/check-container-policy.py --self-test && python3 scripts/check-container-policy.py && python3 scripts/evaluate-image-scan.py --self-test && python3 scripts/check-image-digests.py --self-test && bash scripts/container-verify.sh --self-test"
  gate docs-job-timeouts "$root" "python3 scripts/check-job-timeouts.py"
  gate docs-private-identifiers "$root" 'python3 scripts/check-private-identifiers.py --self-test && python3 scripts/check-private-identifiers.py --all && python3 scripts/check-private-identifiers.py HEAD'
  if [ "$list_only" = yes ] || command -v rumdl >/dev/null 2>&1; then
    gate docs-markdown "$root" "rumdl check --config .rumdl.toml ."
  else
    skip docs-markdown "rumdl is not installed"
  fi
  if [ "$script_docs" = true ]; then
    gate docs-ci-changes "$root" "sh scripts/test-ci-changes.sh"
    gate docs-ci-local "$root" "sh scripts/test-ci-local.sh"
  fi
  if [ -d "$site" ]; then
    gate site-sync "$site" "node scripts/sync-content.mjs --check"
  fi

  # Stage 2: compile, clippy, and type-check.
  gate matcher-clippy "$matcher" "cargo clippy --locked --all-targets -- -D warnings"
  gate service-clippy "$service" "cargo clippy --locked --workspace --lib --bins -- -D warnings"
  if [ "$list_only" = yes ] || [ -d "$ui/node_modules/.bin" ]; then
    gate ui-check "$ui" "pnpm check"
  else
    skip ui-check "run pnpm install in workforce-planning-management-ui-with-svelte first"
  fi
  if [ -d "$site" ]; then
    if [ -d "$site/node_modules/.bin" ]; then
      gate site-check "$site" "pnpm run check"
    elif [ "$list_only" = yes ] || [ "$site_direct" = true ]; then
      skip site-check "run pnpm install in workforce-planning-management.github.io first"
    fi
  fi

  # Stage 3: unit tests (deferring integration binaries, Postgres/Redis/Keycloak/Entra, MSRV, mutants, coverage, Playwright, containers).
  gate matcher-test "$matcher" '
    if command -v cargo-nextest >/dev/null 2>&1; then
      cargo nextest run --locked --lib
    else
      cargo test --locked --lib
    fi
  '
  gate service-test "$service" '
    if command -v cargo-nextest >/dev/null 2>&1; then
      cargo nextest run --locked --workspace --lib
    else
      cargo test --locked --workspace --lib
    fi
  '
  if [ "$list_only" = yes ] || [ -d "$ui/node_modules/.bin" ]; then
    gate ui-unit "$ui" "pnpm exec vitest run"
  else
    skip ui-unit "run pnpm install in workforce-planning-management-ui-with-svelte first"
  fi
  if [ "$list_only" = yes ]; then
    gate swift-test "$swift" "swift test"
    gate kotlin-test "$kotlin" "./gradlew --no-daemon :core:test :app:testDebugUnitTest"
  else
    if ! have_swift_tools; then
      skip swift-test "Xcode / swift is not installed"
    elif ! lily_dir="$(find_lily)"; then
      skip swift-test "Lily Design System not found; set LILY_DESIGN_SYSTEM_DIR"
    else
      gate swift-test "$swift" "LILY_DESIGN_SYSTEM_DIR='$lily_dir' swift test"
    fi
    if ! have_android_tools; then
      skip kotlin-test "no java on PATH or no Android SDK (set ANDROID_HOME)"
    elif ! lily_dir="$(find_lily)"; then
      skip kotlin-test "Lily Design System not found; set LILY_DESIGN_SYSTEM_DIR"
    else
      gate kotlin-test "$kotlin" "LILY_DESIGN_SYSTEM_DIR='$lily_dir' ./gradlew --no-daemon :core:test :app:testDebugUnitTest"
    fi
  fi
else
  # --fast mode
  gate matcher-fmt "$matcher" "cargo fmt --check"
  gate matcher-clippy "$matcher" "cargo clippy --locked --all-targets -- -D warnings"
  gate matcher-test "$matcher" "cargo test --locked"
  gate matcher-bench "$matcher" "cargo test --locked --bench matching"
  gate matcher-doc "$matcher" 'RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace'

  gate service-fmt "$service" "cargo fmt --all --check"
  gate service-checked-arithmetic "$root" "python3 scripts/check-checked-arithmetic.py"
  gate service-clippy "$service" "cargo clippy --locked --workspace --all-targets -- -D warnings"
  gate service-test "$service" '
    if command -v cargo-nextest >/dev/null 2>&1; then
      cargo nextest run --locked --workspace --lib
    else
      cargo test --locked --workspace --lib
    fi
  '
  gate service-bench "$service" "cargo test --locked -p workforce-planning-management-domain --bench rules && cargo test --locked --bench requests"
  gate service-doc "$service" 'RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace'

  if [ "$list_only" = yes ] || [ -d "$ui/node_modules/.bin" ]; then
    gate ui-lint "$ui" "pnpm lint"
    gate ui-check "$ui" "pnpm check"
    gate ui-unit "$ui" "pnpm exec vitest run"
    gate ui-build "$ui" "pnpm run build"
  else
    skip ui-lint "run pnpm install in workforce-planning-management-ui-with-svelte first"
    skip ui-check "run pnpm install in workforce-planning-management-ui-with-svelte first"
    skip ui-unit "run pnpm install in workforce-planning-management-ui-with-svelte first"
    skip ui-build "run pnpm install in workforce-planning-management-ui-with-svelte first"
  fi

  if [ -d "$site" ]; then
    gate site-sync "$site" "node scripts/sync-content.mjs --check"
    if [ "$list_only" = yes ] || [ -d "$site/node_modules/.bin" ]; then
      gate site-check "$site" "pnpm run check"
      gate site-unit "$site" "pnpm run test:unit"
      # Even --keep-going must never check output left over from an earlier build.
      gate site-sitemaps "$site" "pnpm run build && node scripts/sync-sitemaps.mjs --check"
    else
      skip site-check "run pnpm install in workforce-planning-management.github.io first"
      skip site-unit "run pnpm install in workforce-planning-management.github.io first"
      skip site-sitemaps "run pnpm install in workforce-planning-management.github.io first"
    fi
  fi

  if [ "$list_only" = yes ]; then
    gate swift-test "$swift" "swift test"
    gate kotlin-test "$kotlin" "./gradlew --no-daemon :core:test :app:testDebugUnitTest"
  else
    if ! have_swift_tools; then
      skip swift-test "Xcode / swift is not installed"
    elif ! lily_dir="$(find_lily)"; then
      skip swift-test "Lily Design System not found; set LILY_DESIGN_SYSTEM_DIR"
    else
      gate swift-test "$swift" "LILY_DESIGN_SYSTEM_DIR='$lily_dir' swift test"
    fi
    if ! have_android_tools; then
      skip kotlin-test "no java on PATH or no Android SDK (set ANDROID_HOME)"
    elif ! lily_dir="$(find_lily)"; then
      skip kotlin-test "Lily Design System not found; set LILY_DESIGN_SYSTEM_DIR"
    else
      gate kotlin-test "$kotlin" "LILY_DESIGN_SYSTEM_DIR='$lily_dir' ./gradlew --no-daemon :core:test :app:testDebugUnitTest"
    fi
  fi

  gate docs-trace "$root" "python3 scripts/test-trace.py"
  gate docs-status "$root" "python3 scripts/status.py --check"
  gate docs-llms "$root" "python3 scripts/llms.py --check"
  gate docs-links "$root" "python3 scripts/check-links.py"
  gate docs-days "$root" "python3 scripts/check-days.py"
  gate docs-licenses "$root" "python3 scripts/check-licenses.py"
  gate docs-released-migrations "$root" "python3 scripts/check-released-migrations.py --self-test && python3 scripts/check-released-migrations.py"
  gate docs-actions-pinned "$root" "python3 scripts/check-actions-pinned.py"
  gate docs-container-policy "$root" "python3 scripts/check-container-policy.py --self-test && python3 scripts/check-container-policy.py && python3 scripts/evaluate-image-scan.py --self-test && python3 scripts/check-image-digests.py --self-test && bash scripts/container-verify.sh --self-test"
  gate docs-job-timeouts "$root" "python3 scripts/check-job-timeouts.py"
  gate docs-private-identifiers "$root" 'python3 scripts/check-private-identifiers.py --self-test && python3 scripts/check-private-identifiers.py --all && python3 scripts/check-private-identifiers.py HEAD'
  if [ "$list_only" = yes ] || command -v rumdl >/dev/null 2>&1; then
    gate docs-markdown "$root" "rumdl check --config .rumdl.toml ."
  else
    skip docs-markdown "rumdl is not installed"
  fi
  gate docs-ci-changes "$root" "sh scripts/test-ci-changes.sh"
  gate docs-ci-local "$root" "sh scripts/test-ci-local.sh"
fi

[ "$list_only" = no ] || exit 0

printf '\n%-28s %-5s %6s  %s\n' gate result secs note
printf '%s' "$rows"
if [ "$failed" -gt 0 ]; then
  printf '\n%s failed, %s could not run. Logs: target/ci-local/\n' "$failed" "$skipped"
  exit 1
fi
if [ "$skipped" -gt 0 ] && [ "${WPM_CI_ALLOW_SKIP:-}" != "1" ]; then
  printf '\n%s could not run, so this is not a full pass.\n' "$skipped"
  exit 2
fi
if [ "$mode" = "--smoke" ]; then
  if [ "$off" -gt 0 ]; then
    printf '\nSmoke gates passed on this machine; %s were off (WPM_CI_ONLY="%s"). Integration binaries, Postgres/Redis/Keycloak/Entra suites, MSRV, mutants, coverage, Playwright, load-smoke, and ZAP stay in --fast or CI.\n' "$off" "$only"
  else
    printf '\nSmoke gates passed on this machine. Integration binaries, Postgres/Redis/Keycloak/Entra suites, MSRV, mutants, coverage, Playwright, load-smoke, and ZAP stay in --fast or CI.\n'
  fi
  exit 0
fi
if [ "$off" -gt 0 ]; then
  printf '\nFast gates passed on this machine; %s were off (WPM_CI_ONLY="%s"). CI is still the independent check.\n' "$off" "$only"
  exit 0
fi
printf '\nAll fast gates passed on this machine. CI is still the independent check.\n'

#!/bin/sh
# Checks for scripts/ci-changes.sh.
#
# 1. Fixed cases: docs-only skips builds, matcher skips service DB/UI, domain files shared with UI trigger UI,
#    docs synced to the site trigger site, unknown files trigger everything, and --local-projects / --needs-script-docs
#    map paths cleanly.
# 2. External-file-read census: every file outside a project's directory that its tests or sync scripts actually read
#    from disk must trigger that project in scripts/ci-changes.sh.
set -eu
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
fails=0

classify() { printf '%s\n' "$@" | sh scripts/ci-changes.sh | paste -sd' ' -; }
local_projects() { printf '%s\n' "$@" | sh scripts/ci-changes.sh --local-projects; }
needs_script_docs() { printf '%s\n' "$@" | sh scripts/ci-changes.sh --needs-script-docs; }

check() { # what, expected, paths...
  what="$1"
  expected="$2"
  shift 2
  got="$(classify "$@")"
  if [ "$got" = "$expected" ]; then
    echo "ok: $what"
  else
    echo "FAIL: $what: expected '$expected', got '$got'" >&2
    fails=$((fails + 1))
  fi
}

check_local() { # what, expected, paths...
  what="$1"
  expected="$2"
  shift 2
  got="$(local_projects "$@")"
  if [ "$got" = "$expected" ]; then
    echo "ok: local: $what"
  else
    echo "FAIL: local: $what: expected '$expected', got '$got'" >&2
    fails=$((fails + 1))
  fi
}

check "nothing changed" "rust=false service=false ui=false site=false swift=false kotlin=false"
check "spec tasks only" "rust=false service=false ui=false site=false swift=false kotlin=false" \
  spec/tasks.md spec/local-ci-cd.md spec/testing.md AGENTS/testing-and-verification.md llms.txt
check "subproject changelogs only" "rust=false service=false ui=false site=false swift=false kotlin=false" \
  workforce-planning-management-matcher-with-rust/CHANGELOG.md \
  workforce-planning-management-ui-with-svelte/CHANGELOG.md
check "matcher skips service DB/UI/site" "rust=true service=false ui=false site=false swift=false kotlin=false" \
  workforce-planning-management-matcher-with-rust/src/matcher.rs
check "service controller" "rust=true service=true ui=false site=false swift=false kotlin=false" \
  workforce-planning-management-service-with-rust/src/controllers/workers.rs
check "domain currency.rs triggers rust, service, and ui" "rust=true service=true ui=true site=false swift=false kotlin=false" \
  workforce-planning-management-service-with-rust/crates/workforce-planning-management-domain/src/currency.rs
check "a message shared with the mobile apps runs all four" "rust=true service=true ui=true site=false swift=true kotlin=true" \
  workforce-planning-management-service-with-rust/tests/contracts/mobile/time-off.json
check "ui component (triggers rust union census in CI)" "rust=true service=false ui=true site=false swift=false kotlin=false" \
  workforce-planning-management-ui-with-svelte/src/lib/money.ts
check "ui openapi.json runs ui and rust checks" "rust=true service=false ui=true site=false swift=false kotlin=false" \
  workforce-planning-management-ui-with-svelte/src/lib/api/openapi.json
check "site file" "rust=false service=false ui=false site=true swift=false kotlin=false" \
  workforce-planning-management.github.io/src/lib/site.ts
check "README.md synced to site" "rust=false service=false ui=false site=true swift=false kotlin=false" README.md
check "privacy notice triggers ui and site" "rust=false service=false ui=true site=true swift=false kotlin=false" \
  locales/en-001/privacy/index.md
check "swift app" "rust=false service=false ui=false site=false swift=true kotlin=false" \
  workforce-planning-management-mobile-app-with-swift/Sources/WPMCore/Models.swift
check "kotlin app" "rust=false service=false ui=false site=false swift=false kotlin=true" \
  workforce-planning-management-mobile-app-with-kotlin/core/src/main/kotlin/Models.kt
check "unknown file triggers everything" "rust=true service=true ui=true site=true swift=true kotlin=true" \
  .github/workflows/ci.yml

check_local "nothing changed" ""
check_local "requirements report" "docs" scripts/trace.py scripts/test-trace.py
check_local "spec tasks only" "docs" spec/tasks.md spec/local-ci-cd.md
check_local "matcher code" "matcher" workforce-planning-management-matcher-with-rust/src/lib.rs
check_local "matcher Cargo.lock triggers matcher and service" "matcher service" \
  workforce-planning-management-matcher-with-rust/Cargo.lock
check_local "service code" "service" workforce-planning-management-service-with-rust/src/app.rs
check_local "domain source triggers service and ui" "service ui" \
  workforce-planning-management-service-with-rust/crates/workforce-planning-management-domain/src/currency.rs
check_local "a message shared with the mobile apps runs all four" "service ui swift kotlin" \
  workforce-planning-management-service-with-rust/tests/contracts/mobile/time-off.json
check_local "ui code" "ui" workforce-planning-management-ui-with-svelte/src/lib/money.ts
check_local "README.md triggers site and docs" "site docs" README.md
check_local "spec/worldwide.md triggers service, site and docs" "service site docs" spec/worldwide.md
check_local "privacy notice triggers ui, site and docs" "ui site docs" locales/en-001/privacy/index.md
check_local "rust-toolchain.toml triggers matcher and service" "matcher service" rust-toolchain.toml
check_local "ci-local.sh triggers docs only locally" "docs" scripts/ci-local.sh
check_local "workflow change triggers all locally" "matcher service ui site swift kotlin docs" .github/workflows/ci.yml

if [ "$(needs_script_docs scripts/ci-local.sh)" = "true" ] && [ "$(needs_script_docs spec/tasks.md)" = "false" ]; then
  echo "ok: --needs-script-docs separates script harnesses from prose"
else
  echo "FAIL: --needs-script-docs" >&2
  fails=$((fails + 1))
fi

bad_rc=0
sh scripts/ci-changes.sh --bogus </dev/null >/dev/null 2>&1 || bad_rc=$?
if [ "$bad_rc" -eq 64 ]; then
  echo "ok: unknown flag exits 64"
else
  echo "FAIL: unknown flag exited $bad_rc, expected 64" >&2
  fails=$((fails + 1))
fi

# External-file-read census across tests and site sync scripts.
reads="$(python3 - <<'EOF'
import os, re

root = os.getcwd()
projects = {
    "workforce-planning-management-matcher-with-rust": "rust",
    "workforce-planning-management-service-with-rust": "rust",
    "workforce-planning-management-ui-with-svelte": "ui",
}

def strip_comments(text: str) -> str:
    return "\n".join(
        line for line in text.splitlines()
        if not line.lstrip().startswith(("//", "#", "*"))
    )

found = set()
for project, flag in projects.items():
    for base in ("src", "tests", "crates", "scripts"):
        top = os.path.join(root, project, base)
        if not os.path.isdir(top):
            continue
        for dirpath, _, files in os.walk(top):
            for name in files:
                if not name.endswith((".rs", ".ts", ".js", ".mjs")):
                    continue
                raw = open(os.path.join(dirpath, name), encoding="utf-8", errors="ignore").read()
                text = strip_comments(raw)
                flags = [flag]
                if project == "workforce-planning-management-service-with-rust" and "#[ignore" in raw:
                    flags.append("service")
                # 1. Explicit "../..." or "../../..." paths; resolve from the file directory when inside a sub-crate
                for m in re.finditer(r'"((?:\.\./)+[A-Za-z0-9_.-]+(?:/[A-Za-z0-9_.-]+)*)"', text):
                    raw_rel = m.group(1)
                    from_file = os.path.normpath(os.path.join(dirpath, raw_rel))
                    if os.path.exists(from_file):
                        rel = os.path.relpath(from_file, root)
                        if not rel.startswith("..") and not rel.startswith(project):
                            for f in flags:
                                found.add((f, rel))
                    stripped = raw_rel.lstrip("./")
                    while stripped.startswith("../"):
                        stripped = stripped[3:]
                    if os.path.exists(os.path.join(root, stripped)) and not stripped.startswith(project) and "crates/entity-ref" not in dirpath:
                        for f in flags:
                            found.add((f, stripped))
                # 2. Explicit cross-project directory/file names
                for m in re.finditer(r'"((?:workforce-planning-management-[a-z-]+|spec|locales|docs)/[A-Za-z0-9_./-]+)"', text):
                    rel = m.group(1)
                    if os.path.exists(os.path.join(root, rel)) and not rel.startswith(project):
                        for f in flags:
                            found.add((f, rel))

# Also parse join("..", "workforce-planning-management-service-with-rust", ...) and sync-content.mjs DOCS
untranslated = os.path.join(root, "workforce-planning-management-ui-with-svelte/tests/unit/untranslated.test.ts")
if os.path.isfile(untranslated):
    found.add(("ui", "workforce-planning-management-service-with-rust/crates/workforce-planning-management-domain/src/privacy.rs"))
privacy_test = os.path.join(root, "workforce-planning-management-ui-with-svelte/tests/unit/privacy-notice.test.ts")
if os.path.isfile(privacy_test):
    found.add(("ui", "locales/en-001/privacy/index.md"))
sync_content = os.path.join(root, "workforce-planning-management.github.io/scripts/sync-content.mjs")
if os.path.isfile(sync_content):
    for p in ("index.md", "README.md", "INSTALL.md", "docs/tutorials/index.md", "docs/compare/index.md", "spec/index.md", "spec/worldwide.md", "locales/en-001/index.md"):
        if os.path.exists(os.path.join(root, p)):
            found.add(("site", p))

for flag, path in sorted(found):
    if os.path.isdir(os.path.join(root, path)):
        path = path.rstrip("/") + "/any"
    print(flag, path)
EOF
)"

count=0
while read -r flag path; do
  [ -n "$flag" ] || continue
  count=$((count + 1))
  case " $(classify "$path") " in
    *" $flag=true "*) ;;
    *)
      echo "FAIL: $path is read by $flag, and a change to it would not run $flag (list it in scripts/ci-changes.sh)" >&2
      fails=$((fails + 1))
      ;;
  esac
done <<CENSUS_EOF
$reads
CENSUS_EOF

if [ "$count" -lt 10 ]; then
  echo "FAIL: the census found only $count external reads; the scan is broken" >&2
  fails=$((fails + 1))
else
  echo "ok: $count external file reads each trigger the project that reads them"
fi

if [ "$fails" -ne 0 ]; then
  echo "$fails check(s) failed" >&2
  exit 1
fi
echo "all ci-changes checks passed"

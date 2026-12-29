#!/bin/sh
# Checks for scripts/ci-local.sh and .githooks/pre-push (smoke, --changed, --list, WPM_CI_ONLY, and 3-mirror deduplication).
set -eu
unset WPM_CI_ONLY WPM_CI_ALLOW_SKIP WPM_SMOKE_SCRIPT_TESTS WPM_PRE_PUSH_DRY_RUN WPM_PRE_PUSH_MODE WPM_PRE_PUSH_STAMP WPM_PRE_PUSH_NO_CACHE WPM_PRE_PUSH_RUNNER 2>/dev/null || true
unset $(git rev-parse --local-env-vars) 2>/dev/null || true

root="$(cd "$(dirname "$0")/.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
fails=0

check() { # what, expected, actual
  if [ "$2" = "$3" ]; then
    echo "ok: $1"
  else
    echo "FAIL: $1: expected '$2', got '$3'" >&2
    fails=$((fails + 1))
  fi
}

# A valid module must never conceal an empty or missing one (WPM-T831).
echo '<report name="core"><counter type="LINE" covered="1" missed="0"/></report>' > "$work/core.xml"
echo '<report name="debug"/>' > "$work/app.xml"
rc=0
python3 "$root/scripts/mobile-coverage.py" "$work/core.xml" "$work/app.xml" >/dev/null 2>&1 || rc=$?

# Public repository holds no private identifiers of a real deployment (WPM-R309).
rc_priv=0
python3 "$root/scripts/check-private-identifiers.py" --self-test >/dev/null 2>&1 || rc_priv=$?
check "check-private-identifiers self-test passes (WPM-R309)" "0" "$rc_priv"
check "empty mobile coverage report fails" 1 "$rc"
rc=0
python3 "$root/scripts/mobile-coverage.py" "$work/core.xml" >/dev/null 2>&1 || rc=$?
check "missing mobile coverage report fails" 1 "$rc"
echo '<report name="debug"><counter type="LINE" covered="0" missed="1"/></report>' > "$work/app.xml"
python3 "$root/scripts/mobile-coverage.py" "$work/core.xml" "$work/app.xml" >/dev/null

check_contains() { # what, needle, haystack
  case " $3 " in
    *" $2 "*) echo "ok: $1" ;;
    *)
      echo "FAIL: $1: expected '$2' in '$3'" >&2
      fails=$((fails + 1))
      ;;
  esac
}

check_not_contains() { # what, needle, haystack
  case " $3 " in
    *" $2 "*)
      echo "FAIL: $1: did not expect '$2' in '$3'" >&2
      fails=$((fails + 1))
      ;;
    *) echo "ok: $1" ;;
  esac
}

cd "$root"
smoke_list="$(sh scripts/ci-local.sh --smoke --list | paste -sd' ' -)"
check_contains "--smoke --list includes matcher-fmt" "matcher-fmt" "$smoke_list"
check_contains "--smoke --list includes matcher-test" "matcher-test" "$smoke_list"
check_contains "--smoke --list includes service-fmt" "service-fmt" "$smoke_list"
check_contains "--smoke --list includes service-checked-arithmetic" "service-checked-arithmetic" "$smoke_list"
check_contains "--smoke --list includes service-clippy" "service-clippy" "$smoke_list"
check_contains "--smoke --list includes service-test" "service-test" "$smoke_list"
check_contains "--smoke --list includes ui-unit" "ui-unit" "$smoke_list"
check_contains "--smoke --list includes site-sync" "site-sync" "$smoke_list"
check_contains "--smoke --list includes docs-trace" "docs-trace" "$smoke_list"
check_contains "--smoke --list includes docs-status" "docs-status" "$smoke_list"
check_not_contains "--smoke --list defers service-bench" "service-bench" "$smoke_list"
check_not_contains "--smoke --list defers ui-build" "ui-build" "$smoke_list"
check_not_contains "--smoke --list defers site-sitemaps" "site-sitemaps" "$smoke_list"

fast_list="$(sh scripts/ci-local.sh --fast --list | paste -sd' ' -)"
check_contains "--fast --list includes docs-trace" "docs-trace" "$fast_list"
check_contains "--fast --list includes service-bench" "service-bench" "$fast_list"
check_contains "--fast --list includes ui-build" "ui-build" "$fast_list"
check_contains "--fast --list includes site-sitemaps" "site-sitemaps" "$fast_list"

check "WPM_CI_ONLY narrows --smoke --list to service" \
  "service-fmt service-checked-arithmetic service-clippy service-test" \
  "$(WPM_CI_ONLY=service sh scripts/ci-local.sh --smoke --list | paste -sd' ' -)"
check "WPM_CI_ONLY narrows --smoke --list to matcher" \
  "matcher-fmt matcher-clippy matcher-test" \
  "$(WPM_CI_ONLY=matcher sh scripts/ci-local.sh --smoke --list | paste -sd' ' -)"
check "WPM_CI_ONLY narrows --smoke --list to swift" "swift-test" \
  "$(WPM_CI_ONLY=swift sh scripts/ci-local.sh --smoke --list | paste -sd' ' -)"
check "WPM_CI_ONLY narrows --smoke --list to kotlin" "kotlin-test" \
  "$(WPM_CI_ONLY=kotlin sh scripts/ci-local.sh --smoke --list | paste -sd' ' -)"

status=0
sh scripts/ci-local.sh --bogus >/dev/null 2>&1 || status=$?
check "unknown flag exits 64" "64" "$status"

status=0
sh scripts/ci-local.sh --changed no-such-revision >/dev/null 2>&1 || status=$?
check "unknown --changed base exits 64" "64" "$status"

status=0
WPM_CI_ONLY=bogus sh scripts/ci-local.sh --fast >/dev/null 2>&1 || status=$?
check "unknown WPM_CI_ONLY project exits 64" "64" "$status"

# Throwaway repository tests for --changed, fail-fast, and 3-mirror pre-push deduplication.
repo="$work/repo"
git init -q -b main "$repo"
cd "$repo"
[ "$(git rev-parse --absolute-git-dir)" = "$(pwd -P)/.git" ] || { echo "not in throwaway repo" >&2; exit 1; }
git config user.email test@example.invalid
git config user.name test
git config commit.gpgsign false
mkdir -p scripts .githooks workforce-planning-management.github.io
cp "$root/scripts/ci-local.sh" scripts/ci-local.sh
cp "$root/scripts/ci-changes.sh" scripts/ci-changes.sh
cp "$root/.githooks/pre-push" .githooks/pre-push

commit() { # path, msg
  mkdir -p "$(dirname "$1")"
  echo "$2" >>"$1"
  git add "$1"
  git commit -q -m "$2"
  git rev-parse HEAD
}

printf 'target/\n' >.gitignore
git add .gitignore scripts/ci-local.sh scripts/ci-changes.sh .githooks/pre-push
git commit -q -m init
base="$(commit spec/tasks.md init-tasks)"
git update-ref refs/remotes/origin/main "$base"

check "--changed HEAD runs nothing" "" "$(sh scripts/ci-local.sh --changed HEAD --list | paste -sd' ' -)"

docs_sha="$(commit spec/testing.md docs)"
docs_only_list="$(sh scripts/ci-local.sh --changed --list | paste -sd' ' -)"
check_contains "docs commit selects docs-status" "docs-status" "$docs_only_list"
check_not_contains "docs commit skips service-fmt" "service-fmt" "$docs_only_list"
check_not_contains "docs commit skips ui-lint" "ui-lint" "$docs_only_list"

matcher_sha="$(commit workforce-planning-management-matcher-with-rust/src/lib.rs matcher)"
ui_sha="$(commit workforce-planning-management-ui-with-svelte/src/app.ts ui)"
span_list="$(sh scripts/ci-local.sh --changed "$docs_sha" --list | paste -sd' ' -)"
check_contains "--changed <base> across matcher + UI includes matcher-fmt" "matcher-fmt" "$span_list"
check_contains "--changed <base> across matcher + UI includes ui-unit" "ui-unit" "$span_list"
check_not_contains "--changed <base> across matcher + UI excludes service-fmt" "service-fmt" "$span_list"

mkdir -p workforce-planning-management-service-with-rust/src
echo "// dirty" >workforce-planning-management-service-with-rust/src/app.rs
wt_list="$(sh scripts/ci-local.sh --changed --list | paste -sd' ' -)"
check_contains "dirty service file selects service-fmt" "service-fmt" "$wt_list"
check_not_contains "dirty service file ignores earlier UI commit" "ui-unit" "$wt_list"
rm workforce-planning-management-service-with-rust/src/app.rs

# Test pre-push dry-run classification.
dry() {
  WPM_PRE_PUSH_DRY_RUN=1 sh .githooks/pre-push origin https://example.invalid/repo.git
}
check "pre-push dry-run docs" "docs" "$(echo "refs/heads/main $docs_sha refs/heads/main $base" | dry)"
check "pre-push dry-run matcher" "matcher docs" "$(echo "refs/heads/main $matcher_sha refs/heads/main $docs_sha" | dry)"
check "pre-push dry-run matcher+ui" "matcher ui docs" "$(echo "refs/heads/main $ui_sha refs/heads/main $docs_sha" | dry)"

# Mirror deduplication and delta execution tests (3-mirror pushurls).
runs_log="$work/runs.log"
fake_runner="$work/fake_runner.sh"
cat >"$fake_runner" <<EOF
#!/bin/sh
printf '%s|%s\n' "\$1" "\${WPM_CI_ONLY:-}" >>"$runs_log"
[ "\${FAKE_FAIL:-0}" = "0" ]
EOF
chmod +x "$fake_runner"
stamp_file="$repo/target/ci-local/pre-push.stamp"

run_hook() { # remote_name remote_url base_sha local_sha
  printf 'refs/heads/main %s refs/heads/main %s\n' "$4" "$3" |
    WPM_PRE_PUSH_RUNNER="sh $fake_runner" sh .githooks/pre-push "$1" "$2" >/dev/null 2>&1
}

# 1. Three consecutive pushes of the same commit (3 pushurls on origin): runner executes once.
: >"$runs_log"
rm -f "$stamp_file"
for url in https://github.invalid/r.git https://gitlab.invalid/r.git https://codefloe.invalid/r.git; do
  run_hook origin "$url" "$docs_sha" "$matcher_sha"
done
check "3-mirror push runs gates only once" "1" "$(wc -l <"$runs_log" | tr -d ' ')"
check "default mode is --smoke with matcher docs" "--smoke|matcher docs" "$(sed -n '1p' "$runs_log")"
check "stamp written to target/ci-local/pre-push.stamp" "yes" "$([ -f "$stamp_file" ] && echo yes || echo no)"

# 2. A mirror at an older base commit requiring ui too runs only the missing delta (`ui`).
run_hook origin https://codefloe.invalid/r.git "$matcher_sha" "$ui_sha"
check "older-mirror push runs only missing delta" "2" "$(wc -l <"$runs_log" | tr -d ' ')"
check "delta run checks only ui" "--smoke|ui" "$(sed -n '2p' "$runs_log")"

# 3. Failed gate leaves no stamp and re-runs on the next push.
: >"$runs_log"
rm -f "$stamp_file"
rc=0
printf 'refs/heads/main %s refs/heads/main %s\n' "$matcher_sha" "$docs_sha" |
  FAKE_FAIL=1 WPM_PRE_PUSH_RUNNER="sh $fake_runner" sh .githooks/pre-push origin https://github.invalid/r.git >/dev/null 2>&1 || rc=$?
check "failed runner exits 1" "1" "$rc"
check "failed run writes no stamp" "no" "$([ -e "$stamp_file" ] && echo yes || echo no)"
: >"$runs_log"
run_hook origin https://github.invalid/r.git "$docs_sha" "$matcher_sha"
check "retry after failure runs again" "1" "$(wc -l <"$runs_log" | tr -d ' ')"

# 4. Dirtying the working tree invalidates the stamp.
echo "// change" >>README.md
git add README.md
run_hook origin https://gitlab.invalid/r.git "$docs_sha" "$matcher_sha"
check "dirty working tree invalidates stamp" "2" "$(wc -l <"$runs_log" | tr -d ' ')"
git reset -q HEAD README.md
rm -f README.md

# 5. Switching WPM_PRE_PUSH_MODE=fast invalidates a smoke stamp.
WPM_PRE_PUSH_MODE=fast run_hook origin https://github.invalid/r.git "$docs_sha" "$matcher_sha"
check "mode change invalidates stamp" "3" "$(wc -l <"$runs_log" | tr -d ' ')"
check "fast mode passes --fast" "--fast|matcher docs" "$(sed -n '3p' "$runs_log")"

# 6. WPM_PRE_PUSH_MODE=off skips without running.
WPM_PRE_PUSH_MODE=off run_hook origin https://github.invalid/r.git "$docs_sha" "$matcher_sha"
check "WPM_PRE_PUSH_MODE=off skips runner" "3" "$(wc -l <"$runs_log" | tr -d ' ')"

# 7. Fail-fast vs --keep-going in --smoke using fake cargo in PATH.
mkdir -p "$work/bin" "$work/smoke-repo/scripts" "$work/smoke-repo/workforce-planning-management-matcher-with-rust"
cd "$work/smoke-repo"
cp "$root/scripts/ci-local.sh" "$work/smoke-repo/scripts/ci-local.sh"
cat >"$work/bin/cargo" <<'EOF'
#!/bin/sh
case "$1" in
  fmt) exit 1 ;;
  clippy) touch "$WORK_MARKER"; exit 0 ;;
  *) exit 0 ;;
esac
EOF
chmod +x "$work/bin/cargo"

rc=0
PATH="$work/bin:$PATH" WORK_MARKER="$work/clippy_ran" WPM_CI_ONLY=matcher sh scripts/ci-local.sh --smoke >/dev/null 2>&1 || rc=$?
check "--smoke fail-fast exits 1" "1" "$rc"
check "--smoke fail-fast stops before second gate" "no" "$([ -e "$work/clippy_ran" ] && echo yes || echo no)"

rc=0
PATH="$work/bin:$PATH" WORK_MARKER="$work/clippy_ran" WPM_CI_ONLY=matcher sh scripts/ci-local.sh --smoke --keep-going >/dev/null 2>&1 || rc=$?
check "--smoke --keep-going exits 1" "1" "$rc"
check "--smoke --keep-going runs subsequent gate" "yes" "$([ -e "$work/clippy_ran" ] && echo yes || echo no)"

# WPM-T854. The fast gate needs a new build even when the old output looks usable.
site=workforce-planning-management.github.io
mkdir -p "$site/node_modules/.bin" "$site/scripts" "$site/build" locales/en-001
cp "$root/$site/scripts/sync-sitemaps.mjs" "$site/scripts/"
touch "$site/scripts/sync-content.mjs"
echo current >locales/en-001/sitemap.xml
cat >"$work/bin/pnpm" <<'EOF'
#!/bin/sh
if [ "$*" = "run build" ]; then
  [ -z "${FAIL_BUILD:-}" ] || exit 1
  mkdir -p build/en-001
  echo current >build/en-001/sitemap.xml
fi
EOF
chmod +x "$work/bin/pnpm"
for state in missing stale failed; do
  if [ "$state" = stale ]; then
    mkdir -p "$site/build/en-001"
    echo stale >"$site/build/en-001/sitemap.xml"
  fi
  expected=0
  fail_build=""
  if [ "$state" = failed ]; then expected=1; fail_build=yes; fi
  rc=0
  PATH="$work/bin:$PATH" FAIL_BUILD="$fail_build" WPM_CI_ONLY=site sh scripts/ci-local.sh --fast >/dev/null 2>&1 || rc=$?
  check "--fast sitemap gate with $state build" "$expected" "$rc"
done

# 8. A path that is not ASCII reaches every check (WPM-T798). git quotes such a path unless asked not to, and half the Markdown was skipped.
names="$work/names-repo"
odd="locales/ar-001/دليل/index.md"
mkdir -p "$names/scripts" "$names/.githooks" "$names/locales/ar-001/دليل"
cd "$names"
git init -q .
cp "$root/scripts/check-links.py" "$root/scripts/check-days.py" "$root/scripts/ci-local.sh" "$root/scripts/ci-changes.sh" scripts/
cp "$root/.githooks/pre-commit" .githooks/
git add -A
git -c user.name=t -c user.email=t@example.com -c commit.gpgsign=false commit -qm base
printf '[gone](missing.md)\n\nReply within 30 days.\n' >"$odd"
check "a non-ASCII path is classified as documents only" "docs" \
  "$(sh scripts/ci-local.sh --smoke --changed --list | sed 's/-.*//' | sort -u | paste -sd' ' -)"
git add -A
for script in check-links check-days; do
  rc=0
  out="$(python3 "scripts/$script.py" 2>&1)" || rc=$?
  check "$script.py fails on a fault in a non-ASCII path" "1" "$rc"
  check "$script.py names the file" "yes" "$(printf '%s\n' "$out" | grep -q "^$odd:[0-9]*:" && echo yes || echo no)"
done
cat >"$work/bin/rumdl" <<'EOF'
#!/bin/sh
for last; do :; done
echo "$last" >>"$RUMDL_LOG"
EOF
chmod +x "$work/bin/rumdl"
PATH="$work/bin:$PATH" RUMDL_LOG="$work/rumdl.log" bash .githooks/pre-commit >/dev/null 2>&1 || true
check "pre-commit lints a staged non-ASCII path" "$odd" "$(cat "$work/rumdl.log" 2>/dev/null)"
rm "$odd"
for script in check-links check-days; do
  out="$(python3 "scripts/$script.py" 2>&1)" || true
  check "$script.py reports a listed file that is missing" "yes" \
    "$(printf '%s\n' "$out" | grep -q "^$odd: listed by git but missing" && echo yes || echo no)"
done

# 9. A test the threat model names must exist, and so must the model (WPM-T675).
model="spec/governance/threat-model.md"
check "check-links.py reports a missing threat model" "yes" \
  "$(python3 scripts/check-links.py 2>&1 | grep -q "^$model: missing" && echo yes || echo no)"
mkdir -p spec/governance tests
printf 'fn a_test_that_is_there() {}\n' >tests/real.rs
printf 'Kept by `tests/real.rs` and `a_test_that_is_there`.\n' >"$model"
git add -A
rc=0
python3 scripts/check-links.py >/dev/null 2>&1 || rc=$?
check "check-links.py accepts a threat model whose tests exist" "0" "$rc"
printf 'Kept by `tests/gone.rs` and `a_test_that_is_gone`.\n' >>"$model"
out="$(python3 scripts/check-links.py 2>&1)" || true
check "check-links.py names a test file and a test that are gone" "2" "$(printf '%s\n' "$out" | grep -c "^$model:2: names ")"

if [ "$fails" -ne 0 ]; then
  echo "$fails check(s) failed" >&2
  exit 1
fi
echo "all ci-local checks passed"

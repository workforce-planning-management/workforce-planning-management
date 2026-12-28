"""WPM-R335, WPM-R120. Exercise the real wrappers without touching a server or container."""

import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
SERVICE = ROOT / "workforce-planning-management-service-with-rust"
TARGET = "postgres://example/restore"


class Isolation(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.work = Path(work.name)
        self.trace = self.work / "calls"
        self.log = self.work / "old log"
        self.log.write_text("previous run")
        self.env = {
            "PATH": f"{self.work}:{os.environ['PATH']}",
            "TRACE": str(self.trace),
            "TMPDIR": str(self.work),
            "LOAD_LOG": str(self.log),
            "LOAD_BIN": str(self.work / "service"),
            "WORKFORCE_PLANNING_MANAGEMENT_BIN": str(self.work / "service"),
            "ADMIN_DATABASE_URL": "postgres://admin@example/postgres",
            "APP_ENV": "demo",
            "DATABASE_URL": "postgres://example/postgres",
            "DB_URL": "postgres://example/ambient",
            "DB_URL_FILE": "/absent",
            "DATABASE_URL_FILE": "/absent",
            "WORKFORCE_PLANNING_MANAGEMENT_TEST_DDL_URL": "postgres://example/other",
        }
        for name in ("oha", "pg_restore", "sleep", "psql"):
            self.stub(name, "exit 0")
        self.stub("cargo", "exit 1")
        self.stub("curl", 'exit "${CURL_STATUS:-1}"')
        self.stub("podman", """
case "$1" in
    run) echo owned-id; exit "${CREATE_STATUS:-0}";;
    exec|rm) exit 0;;
esac
exit 1
""")
        self.stub("service", """
echo "urls $DB_URL $DATABASE_URL ${DB_URL_FILE-unset} ${DATABASE_URL_FILE-unset} ${WORKFORCE_PLANNING_MANAGEMENT_TEST_DDL_URL-unset}" >> "$TRACE"
exit "${SERVICE_STATUS:-0}"
""")

    def stub(self, name, body):
        path = self.work / name
        path.write_text(f'#!/bin/sh\necho "{name} $*" >> "$TRACE"\n{body}\n')
        path.chmod(0o700)

    def invoke(self, script, *args, **settings):
        result = subprocess.run(
            [ROOT / script, *args], env={**self.env, **settings}, cwd=self.work,
            capture_output=True, text=True, timeout=10,
        )
        return result.returncode, self.trace.read_text()

    def test_load_scenarios_require_the_writes_and_the_stored_rows(self):
        # WPM-T749. Even five successful HTTP responses cannot stand in for a missing write.
        self.stub("generator", 'echo "$REPORT"')
        self.stub("psql", 'echo "1|1|1|0|1"')
        writes = {label: {"success": 1} for label in (
            "POST time-entries", "POST leave-requests", "PUT worker", "POST shifts", "POST announcements",
        )}
        report = {
            "total_success": 5, "total_errors": 0, "total_unfinished": 0,
            "phases": {"main": {}},
        }
        for error, endpoints in (("missing or repeated write", {}), ("unexpected stored", writes)):
            with self.subTest(error=error):
                report["phases"]["main"]["endpoints"] = endpoints
                result = subprocess.run(
                    ["bash", "-c", 'source "$1"; check_load_scenarios generator unused',
                     "test", ROOT / "scripts/check-load-scenarios.sh"],
                    env={**self.env, "REPORT": json.dumps(report)}, cwd=self.work,
                    capture_output=True, text=True, timeout=10,
                )
                self.assertEqual(result.returncode, 1, result.stderr)
                self.assertIn(error, result.stderr)

    def test_load_percentiles(self):
        # WPM-T853. Exercise both the oha conversion and the final gate.
        self.stub("curl", """
case "$*" in
  *health/live*) if [ ! -e "$TMPDIR/started" ]; then touch "$TMPDIR/started"; exit 1; fi;;
  *) echo '{"pid":"plan"}';;
esac
""")
        self.stub("oha", """
case "$*" in
  */failed*) echo '{"summary":{"successRate":1},"statusCodeDistribution":{"500":1}}'; exit 0;;
  */null*) data='{"p95":null}';;
  */nan*) data='{"p95":NaN}';;
  */inf*) data='{"p95":Infinity}';;
  */zero*) data='{"p95":0}';;
  */slow*) data='{"p95":2.001}';;
  *) data='{}';;
esac
printf '{"summary":{"successRate":1},"latencyPercentiles":%s,"statusCodeDistribution":{"200":1}}' "$data"
""")
        paths = self.work / "paths"
        output = self.work / "rows"
        unknown = ["/missing", "/null", "/nan", "/inf"]
        paths.write_text("".join(path + "\n" for path in [*unknown, "/zero", "/slow"]))
        for bar, expected in [("2000", 1), ("0", 0), ("0", 1)]:
            failure_only = bar == "0" and expected == 1
            if failure_only:
                paths.write_text("/failed\n")
            (self.work / "started").unlink(missing_ok=True)
            result = subprocess.run(
                [ROOT / "scripts/load-test.sh", "1"], cwd=self.work,
                env={**self.env, "LOAD_CHECK": "1", "LOAD_BAR_MS": bar,
                     "LOAD_PATHS": str(paths), "LOAD_OUT": str(output)},
                capture_output=True, text=True, timeout=30,
            )
            self.assertEqual(result.returncode, expected, result.stdout + result.stderr)
            rows = [json.loads(line) for line in output.read_text().splitlines()]
            if failure_only:
                self.assertEqual(rows[0]["failed"], 1)
                self.assertIn("/failed", result.stdout)
                continue
            self.assertEqual([r["p95_ms"] for r in rows], [None] * 4 + [0, 2001])
            misses = [line for line in result.stdout.splitlines() if line.startswith("missed the bar")]
            self.assertEqual(len(misses), 5 if expected else 0)
            if expected:
                for endpoint in unknown:
                    self.assertTrue(any(endpoint in line and "unavailable" in line for line in misses))

    def test_replay_targets_the_import(self):
        status, calls = self.invoke("scripts/restore.sh", "backup", TARGET)
        self.assertEqual(status, 0)
        self.assertIn(f"--dbname {TARGET} backup", calls)
        self.assertIn(f"urls {TARGET} {TARGET} unset unset", calls)

    def test_replay_failure_reaches_operator(self):
        status, calls = self.invoke("scripts/restore.sh", "backup", TARGET, SERVICE_STATUS="8")
        self.assertEqual(status, 8)
        self.assertIn("service task replay_erasures", calls)

    def test_parallel_test_and_ddl_use_the_clone(self):
        status, calls = self.invoke(SERVICE / "scripts/nextest-db.sh", "service", SERVICE_STATUS="7")
        self.assertEqual(status, 7)
        name = re.search(r'CREATE DATABASE "(\w+)"', calls)[1]
        url = f"postgres://example/{name}"
        self.assertIn(f"urls {url} {url} unset unset unset", calls)
        self.assertIn(f'DROP DATABASE IF EXISTS "{name}"', calls)

    def test_failed_clone_cleanup_fails_a_successful_test(self):
        self.stub("psql", 'case "$*" in *"DROP DATABASE"*) exit 1;; esac')
        status, calls = self.invoke(SERVICE / "scripts/nextest-db.sh", "service")
        self.assertIn("service", calls)
        self.assertNotEqual(status, 0)

    def test_busy_port_preserves_resources(self):
        status, calls = self.invoke("scripts/load-test.sh", CURL_STATUS="0")
        self.assertNotEqual(status, 0)
        self.assertNotIn("podman", calls)
        self.assertEqual(self.log.read_text(), "previous run")

    def test_failed_container_creation_confers_no_ownership(self):
        status, calls = self.invoke("scripts/load-test.sh", CREATE_STATUS="125")
        self.assertNotEqual(status, 0)
        self.assertIn("podman run", calls)
        self.assertNotIn("podman rm", calls)
        self.assertEqual(self.log.read_text(), "previous run")

    def test_failed_migration_removes_only_own_container(self):
        status, calls = self.invoke("scripts/load-test.sh", SERVICE_STATUS="9")
        self.assertEqual(status, 9)
        self.assertEqual(re.findall("podman rm .*", calls), ["podman rm -f owned-id"])
        url = "postgres://postgres:postgres@127.0.0.1:55460/load"
        self.assertIn(f"urls {url} {url} unset unset", calls)
        self.assertEqual(self.log.read_text(), "previous run")

    def test_template_collision_never_drops_a_database(self):
        self.stub("psql", 'case "$*" in *"CREATE DATABASE"*) exit 1;; esac')
        status, calls = self.invoke("scripts/verify-db-roles.sh")
        self.assertNotEqual(status, 0)
        self.assertIn("CREATE DATABASE", calls)
        self.assertNotIn("DROP ", calls)

    def test_role_collision_preserves_both_roles(self):
        self.stub("psql", 'case "$*" in *"CREATE ROLE"*) exit 1;; esac')
        status, calls = self.invoke("scripts/verify-db-roles.sh")
        self.assertNotEqual(status, 0)
        self.assertIn("CREATE ROLE", calls)
        self.assertIn("DROP DATABASE", calls)
        self.assertNotIn("DROP ROLE", calls)

    def stub_role_suite(self):
        self.stub("psql", """
case "$*" in
  *"CREATE DATABASE "*" TEMPLATE "*) exit "${CLONE_STATUS:-0}";;
  *"wpm_app"*"-c "*) case "$*" in *"SELECT count"*) exit 0;; *) exit 1;; esac;;
esac
""")
        self.stub("cargo", """
case "$*" in
  *"db migrate"|*"--exact"*) service;;
  *"--list") echo "requests::one: test";;
esac
""")

    def test_failed_clone_creation_preserves_unowned_clone(self):
        self.stub_role_suite()
        status, calls = self.invoke("scripts/verify-db-roles.sh", CLONE_STATUS="1")
        self.assertNotEqual(status, 0)
        template, clone = re.findall(r"CREATE DATABASE (\w+)", calls)
        self.assertNotEqual(template, "wpm_roles_template")
        self.assertNotEqual(clone, "wpm_roles_run")
        self.assertEqual(re.findall(r"DROP DATABASE (?:IF EXISTS )?(\w+)", calls), [template])
        self.assertRegex(calls, rf"urls (postgres://wpm_migrator[^ ]+/{template}) \1 unset unset")

    def test_role_and_ddl_connections_go_to_same_clone(self):
        self.stub_role_suite()
        status, calls = self.invoke("scripts/verify-db-roles.sh")
        self.assertEqual(status, 0, calls)
        template, clone = re.findall(r"CREATE DATABASE (\w+)", calls)
        self.assertRegex(calls, rf"urls (postgres://wpm_app[^ ]+/{clone}) \1 unset unset postgres://wpm_migrator[^ ]+/{clone}")
        self.assertEqual(re.findall(r"DROP DATABASE (\w+)", calls), [clone, template])

    def test_restore_drill_failed_create_leaves_no_drop(self):
        self.stub("psql", 'case "$*" in *"CREATE DATABASE"*) exit 1;; *) echo 0;; esac')
        status, calls = self.invoke("scripts/restore-drill.sh")
        self.assertNotEqual(status, 0)
        self.assertIn("CREATE DATABASE", calls)
        self.assertNotIn("DROP ", calls)


if __name__ == "__main__":
    unittest.main()

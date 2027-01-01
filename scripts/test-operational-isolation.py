"""WPM-R119, WPM-R120, WPM-R335. Exercise the real wrappers without touching a server or container."""

import hashlib
import hmac
import io
import json
import os
from pathlib import Path
import re
import subprocess
import tarfile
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
case "$*" in
    "db status") printf '1\tapplied\tworkers\n2\t%s\tlater\n' "${SECOND_MIGRATION:-applied}"; exit "${DB_STATUS:-0}";;
esac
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

    def test_release_needs_system_package_versions_for_both_images(self):
        # WPM-R333, WPM-T725. Use a private copy because cargo writes into the source tree.
        script = self.work / "scripts/container-release.sh"
        script.parent.mkdir()
        script.write_bytes((ROOT / "scripts/container-release.sh").read_bytes())
        api = self.work / SERVICE.name
        api.mkdir()
        (api / "Cargo.toml").write_text('version = "1.2.3"\n')
        ui = self.work / "workforce-planning-management-ui-with-svelte"
        ui.mkdir()
        (ui / "package.json").write_text('{"dependencies":{"example":"1.0.0"}}')
        self.stub("cargo-cyclonedx", "exit 1")
        self.stub("cargo", """echo '{"components":[{"name":"example"}]}' > workforce-planning-management.cdx.json""")
        self.stub("podman", """
case "$1" in
    save) cp "$TMPDIR/image.tar" "$5";;
    run) case "$*" in *"--entrypoint node"*) printf 'example\\t1.0.0\\nindirect\\t2.0.0\\n';; *) echo "$PACKAGES";; esac;;
    *) exit 1;;
esac
""")

        def add(archive, name, data):
            entry = tarfile.TarInfo(name)
            entry.size = len(data)
            archive.addfile(entry, io.BytesIO(data))

        output = self.work / "out"
        valid = b"ca-certificates\t1.0\ntzdata\t2026a\n"
        packages = "libc6\t2.41-1"
        labels = {"org.opencontainers.image.version": "1.2.3", "org.opencontainers.image.revision": "unknown"}
        for inventory, rows, error in (
            (valid, packages, None),
            (None, packages, "API image lacks"),
            (b"ca-certificates\t1.0\n", packages, "missing system packages: tzdata"),
            (valid + b"broken\n", packages, "API: invalid system package"),
            (valid, "", "UI: empty system package"),
            (valid, "libc6\t", "UI: invalid system package"),
        ):
            with self.subTest(inventory=inventory, rows=rows):
                layer = io.BytesIO()
                with tarfile.open(fileobj=layer, mode="w:gz") as tar:
                    if inventory is not None:
                        add(tar, "./app/os-data-packages.tsv", inventory)
                with tarfile.open(self.work / "image.tar", "w") as tar:
                    add(tar, "index.json", b'{"manifests":[{"digest":"sha256:m"}]}')
                    add(tar, "blobs/sha256/m", b'{"layers":[{"digest":"sha256:l"}],"config":{"digest":"sha256:c"}}')
                    add(tar, "blobs/sha256/c", json.dumps({"config": {"Labels": labels}}).encode())
                    add(tar, "blobs/sha256/l", layer.getvalue())
                result = subprocess.run(
                    ["bash", script, "--out", output, "--unsigned", "--skip-build", "--skip-scan"],
                    env={**self.env, "PACKAGES": rows}, cwd=self.work,
                    capture_output=True, text=True, timeout=25,
                )
                self.assertEqual((output / "release-manifest.json").exists(), error is None)
                if error:
                    self.assertNotEqual(result.returncode, 0)
                    self.assertIn(error, result.stderr)
                else:
                    self.assertEqual(result.returncode, 0, result.stderr)
                    for image, versions in (("api", {"ca-certificates": "1.0", "tzdata": "2026a"}),
                                            ("ui", {"libc6": "2.41-1"})):
                        data = json.loads((output / f"wpm-{image}.sbom.cdx.json").read_text())
                        if image == "ui":
                            self.assertEqual({c["name"] for c in data["components"] if c.get("type") == "library"},
                                             {"example", "indirect"})
                        self.assertEqual({c["name"]: c["version"] for c in data["components"]
                                          if c.get("type") == "operating-system"}, versions)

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

    def operator(self, script, *args, **urls):
        """A script an operator runs by hand or from cron, with only the given database settings."""
        env = {k: v for k, v in self.env.items() if k not in ("DB_URL", "DATABASE_URL", "DB_URL_FILE", "DATABASE_URL_FILE")}
        self.trace.write_text("")
        result = subprocess.run(
            [ROOT / script, *args], env={**env, **urls, "WORKFORCE_PLANNING_MANAGEMENT_BACKUP_ALLOW_PLAINTEXT": "1"},
            cwd=self.work, capture_output=True, text=True, timeout=10,
        )
        return result, self.trace.read_text()

    def test_backup_and_ledger_export_use_the_selected_database(self):
        # WPM-R335: the database the service would use, DB_URL and else DATABASE_URL.
        self.stub("pg_dump", 'while [ $# -gt 0 ]; do [ "$1" = --file ] && echo dump > "$2"; shift; done')
        self.stub("psql", 'case "$*" in *current_database*) echo named;; esac')
        for script, out in (("scripts/backup.sh", "backups"), ("scripts/export-erasure-ledger.sh", "ledger.csv")):
            for urls in (
                {"DB_URL": "postgres://example/chosen"},
                {"DATABASE_URL": "postgres://example/chosen"},
                {"DB_URL": "postgres://example/chosen", "DATABASE_URL": "postgres://example/chosen"},
            ):
                with self.subTest(script=script, urls=urls):
                    result, calls = self.operator(script, str(self.work / out), **urls)
                    self.assertEqual(result.returncode, 0, result.stderr)
                    self.assertIn("postgres://example/chosen", calls)
            with self.subTest(script=script, urls="two databases"):
                result, calls = self.operator(
                    script, str(self.work / out),
                    DB_URL="postgres://example/one", DATABASE_URL="postgres://example/two",
                )
                self.assertEqual(result.returncode, 2, result.stderr)
                self.assertIn("DB_URL and DATABASE_URL differ", result.stderr)
                self.assertEqual(calls, "")

    def test_backup_and_ledger_export_read_the_database_from_a_file(self):
        # WPM-R335: DB_URL_FILE, read and refused as the service reads and refuses it.
        self.stub("pg_dump", 'while [ $# -gt 0 ]; do [ "$1" = --file ] && echo dump > "$2"; shift; done')
        self.stub("psql", 'case "$*" in *current_database*) echo named;; esac')
        named = self.work / "url file"
        blank = self.work / "blank"
        blank.write_text(" \n")
        for script, out in (("scripts/backup.sh", "backups"), ("scripts/export-erasure-ledger.sh", "ledger.csv")):
            for ending in ("", "\n", "\r\n"):
                with self.subTest(script=script, ending=ending):
                    named.write_bytes(f"postgres://example/filed{ending}".encode())
                    result, calls = self.operator(script, str(self.work / out), DB_URL_FILE=str(named))
                    self.assertEqual(result.returncode, 0, result.stderr)
                    self.assertIn("postgres://example/filed", calls)
                    self.assertNotIn("\r", calls)
            for urls, said in (
                ({"DB_URL_FILE": str(named), "DB_URL": "postgres://example/filed"}, "DB_URL_FILE is set beside"),
                ({"DB_URL_FILE": str(named), "DATABASE_URL": "postgres://example/other"}, "DB_URL_FILE is set beside"),
                ({"DB_URL_FILE": str(self.work / "absent"), }, "cannot be read"),
                ({"DB_URL_FILE": str(blank)}, "holds no address"),
            ):
                with self.subTest(script=script, urls=urls):
                    result, calls = self.operator(script, str(self.work / out), **urls)
                    self.assertEqual(result.returncode, 2, result.stderr)
                    self.assertIn(said, result.stderr)
                    self.assertEqual(calls, "")

    def test_a_backup_from_an_older_release_is_not_replayed_into(self):
        status, calls = self.invoke("scripts/restore.sh", "backup", TARGET, SECOND_MIGRATION="pending")
        self.assertEqual(status, 5)
        self.assertIn("service db status", calls)
        self.assertNotIn("replay_erasures", calls)
        self.assertNotIn("db migrate", calls, "migrating is the operator's decision")

    def test_unreadable_migrations_stop_before_the_replay(self):
        status, calls = self.invoke("scripts/restore.sh", "backup", TARGET, DB_STATUS="9")
        self.assertEqual(status, 9)
        self.assertNotIn("replay_erasures", calls)

    def test_an_encrypted_backup_is_never_written_out_decrypted(self):
        # WPM-R117: the plaintext goes to pg_restore through a pipe, as backup.sh wrote it, and to no file.
        key, dump = self.work / "key", self.work / "backup.enc"
        key.write_text("k" * 40 + "\n")
        subprocess.run(
            ["openssl", "enc", "-aes-256-cbc", "-pbkdf2", "-iter", "600000", "-salt",
             "-pass", f"file:{key}", "-out", dump],
            input=b"PLAINTEXT-OF-EVERYONE", check=True,
        )
        data = dump.read_bytes()
        mac_key = hashlib.pbkdf2_hmac("sha256", b"wpm-backup-mac:" + b"k" * 40, data[8:16], 600_000, dklen=32)
        Path(f"{dump}.hmac").write_text(hmac.new(mac_key, data, hashlib.sha256).hexdigest() + "\n")
        received = self.work / "received"
        self.stub("pg_restore", f'cat > "{received}"; grep -rlI PLAINTEXT-OF-EVERYONE "$TMPDIR" >> "$TRACE.files"; true')
        status, calls = self.invoke(
            "scripts/restore.sh", str(dump), TARGET, WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE=str(key)
        )
        self.assertEqual(status, 0, calls)
        self.assertEqual(received.read_text(), "PLAINTEXT-OF-EVERYONE")
        found = {Path(name).name for name in Path(f"{self.trace}.files").read_text().split()}
        self.assertEqual(found, {"received", "pg_restore"}, "only the stub and what it wrote")

    def test_the_weekly_scan_names_every_image_a_release_published(self):
        # WPM-R333: the tag keeps its v, and a release with a UI image needs both.
        for assets, images in (
            ("wpm-api-amd64.oci.tar\nwpm-ui-amd64.oci.tar\n", "reg/o/r/wpm-api:v1.2.3\nreg/o/r/wpm-ui:v1.2.3\n"),
            ("wpm-api.oci.tar\n", "reg/o/r/wpm-api:v1.2.3\n"),
            ("workforce-planning-management.cdx.json\n", "reg/o/r-api:v1.2.3\n"),
        ):
            with self.subTest(assets=assets):
                result = subprocess.run(
                    ["bash", ROOT / "scripts/released-images.sh", "v1.2.3", "reg/o/r"], input=assets,
                    capture_output=True, text=True, timeout=10,
                )
                self.assertEqual((result.returncode, result.stdout), (0, images), result.stderr)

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

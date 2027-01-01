"""The WPM-R251 report counts citations from tests, including both mobile applications."""

import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


def check_index(script):
    return subprocess.run([sys.executable, script, "--check-index"], capture_output=True, text=True)


class Repository(unittest.TestCase):
    def test_topic_indexes_are_current(self):
        result = check_index(Path(__file__).with_name("trace.py"))
        self.assertEqual(result.returncode, 0, result.stderr)


class Trace(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        (self.root / "scripts").mkdir()
        self.script = self.root / "scripts/trace.py"
        shutil.copyfile(Path(__file__).with_name("trace.py"), self.script)
        self.write("spec/topic.md", "".join(f"## WPM-R{n} — Example\n" for n in range(901, 911)))
        self.write("spec/tasks.md", """- [x] WPM-T901 Example
      @R901–R907 and @R911
- [~] WPM-T902 @R908
- [ ] WPM-T903 @R909
""")

    def write(self, path, text):
        file = self.root / path
        file.parent.mkdir(parents=True, exist_ok=True)
        # This test is scanned too. Only the temporary files should cite the sample requirements.
        file.write_text(text.replace("@R", "WPM-R"))

    def report(self, *args):
        return subprocess.check_output([sys.executable, self.script, *args], cwd=self.root, text=True)

    def test_indexes_link_definitions_and_preserve_the_report_and_handwritten_text(self):
        markers = "<!-- begin topic index -->\n<!-- end topic index -->\n"
        self.write("spec/requirements.md", "# Summary\n" + markers + "After\n")
        self.write("spec/design.md", "## WPM-D1\n" + markers)
        self.write("spec/plan.md", "- **@R901** copy\n- **@R913** only here\n## WPM-D5\n")
        self.write("spec/nested/index.md", "### WPM-D5\n- **WPM-D7** mentions @R912\n")
        self.write("spec/nested/README.md", "### WPM-D5\n- **WPM-D7** mentions @R912\n")
        before = self.report("--json")
        self.assertNotEqual(check_index(self.script).returncode, 0)
        self.report("--write-index")
        self.assertEqual(self.report("--json"), before)
        self.assertEqual(check_index(self.script).returncode, 0)
        requirements = (self.root / "spec/requirements.md").read_text()
        self.assertTrue(requirements.startswith("# Summary\n"))
        self.assertTrue(requirements.endswith("After\n"))
        self.assertIn("[plan.md](plan.md) | WPM-R" + "913 |", requirements)
        self.assertEqual(requirements.count("WPM-R" + "901"), 1)
        self.assertNotIn("WPM-R" + "912", requirements)
        decisions = (self.root / "spec/design.md").read_text()
        self.assertIn("[nested/index.md](nested/index.md) | WPM-D5, WPM-D7 |", decisions)
        self.assertNotIn("plan.md", decisions)
        self.assertNotIn("README.md", decisions)
        self.assertEqual(decisions.count("WPM-D1"), 1)
        self.write("spec/topic.md", "## @R903\n")
        self.assertIn("requirements.md", check_index(self.script).stderr)

    def test_bad_markers_in_one_index_leave_both_files_alone(self):
        original = "<!-- begin topic index -->\n<!-- end topic index -->\n"
        self.write("spec/requirements.md", original)
        for broken in ("", original * 2, "<!-- end topic index -->\n<!-- begin topic index -->\n"):
            self.write("spec/design.md", broken)
            result = subprocess.run([sys.executable, self.script, "--write-index"], capture_output=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual((self.root / "spec/requirements.md").read_text(), original)
            self.assertEqual((self.root / "spec/design.md").read_text(), broken)

    def test_a_requirement_is_not_built_by_a_spec_round_or_by_what_a_done_task_left_out(self):
        self.write("spec/tasks.md", """- [x] WPM-T901 **Spec round.** *(@R901)* Says what @R901 will be.
- [x] WPM-T902 **The first part.** *(@R902)* Built. **Not done:** the other person's view (@R903),
      which waits for its own task.
      **Verified:** the view of @R904.
- [ ] WPM-T903 **Not started.** *(@R905, @R906)* Nothing yet.
- [x] WPM-T904 **Something else.** Keeps the rows that @R905 will need.
- [x] WPM-T905 **One of its two parts.** *(@R906)* Built.
""")
        self.write("spec/requirements.md", "")
        report = json.loads(self.report("--json"))
        # 902 and 906 are in a done task's header, and 904 in what it says it did. 901 is only specified, 903 was left out,
        # and 905 belongs to a task not started and is only mentioned elsewhere.
        self.assertEqual(report["built_and_cited_by_no_test"], [902, 904, 906])

    def test_mobile_and_script_tests_count_but_application_code_and_fixtures_do_not(self):
        swift = "workforce-planning-management-mobile-app-with-swift"
        kotlin = "workforce-planning-management-mobile-app-with-kotlin"
        self.write(f"{swift}/Tests/WPMCoreTests/Test.swift", "// @R901")
        self.write(f"{swift}/Tests/WPMUITests/Test.swift", "// @R902")
        self.write(f"{kotlin}/core/src/test/kotlin/Test.kt", "// @R903")
        self.write(f"{kotlin}/app/src/test/kotlin/Test.kt", "// @R904")
        self.write("scripts/test-example.py", "# @R905")
        self.write("scripts/test-example.sh", "# @R906")
        self.write(f"{swift}/Sources/App.swift", "// @R907")
        self.write(f"{kotlin}/app/src/main/kotlin/App.kt", "// @R907")
        self.write(f"{swift}/Tests/fixtures/Example.swift", "// @R907")
        self.write("scripts/other.py", "# @R907")
        result = json.loads(self.report("--json"))
        self.assertEqual(result["built"], 7)
        self.assertEqual(result["built_and_cited_by_a_test"], 6)
        self.assertEqual(result["built_and_cited_by_no_test"], [907])
        self.assertEqual(result["cited_by_a_done_task_but_defined_nowhere"], [911])
        self.assertIn("WPM-R" + "907", self.report().splitlines())

    def test_ranges_in_the_test_part_of_a_domain_module_count(self):
        self.write("workforce-planning-management-service-with-rust/crates/domain/src/example.rs",
                   "// @R901\n#[cfg(test)]\n// @R902–R907")
        self.assertEqual(json.loads(self.report("--json"))["built_and_cited_by_no_test"], [901])


if __name__ == "__main__":
    unittest.main()

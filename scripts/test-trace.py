"""The WPM-R251 report counts citations from tests, including both mobile applications."""

import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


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

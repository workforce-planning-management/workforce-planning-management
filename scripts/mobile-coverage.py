#!/usr/bin/env python3
"""Say how many of the mobile apps' lines their tests run (WPM-T794). It reports; it holds no floor.

usage: mobile-coverage.py REPORT...

A report is JaCoCo's XML (the Android app) or the JSON of `xcrun llvm-cov export -summary-only` (the iPhone app: `make coverage` there).
`xccov` is not used: it gives a Swift package's own targets no lines. The table goes to the output and, in GitHub Actions, to the job's summary.
"""

import json
import os
import sys
import xml.etree.ElementTree as ElementTree


def jacoco(path):
    report = ElementTree.parse(path).getroot()
    for counter in report.findall("counter"):
        if counter.get("type") == "LINE":
            covered = int(counter.get("covered"))
            # The Android plugin names the app's report after its build type.
            yield {"debug": "app"}.get(report.get("name"), report.get("name")), covered, covered + int(counter.get("missed"))


def llvm(path):
    with open(path, encoding="utf-8") as file:
        files = json.load(file)["data"][0]["files"]
    for module in ("WPMCore", "WPMUI"):
        # The app's own code: not its tests, nor Lily's, nor what Xcode generates.
        lines = [f["summary"]["lines"] for f in files if f"/Sources/{module}/" in f["filename"]]
        yield module, sum(line["covered"] for line in lines), sum(line["count"] for line in lines)


def main(paths):
    if not paths:
        sys.exit(__doc__)
    rows = []
    for path in paths:
        report = list((jacoco if path.endswith(".xml") else llvm)(path))
        if not report or any(total <= 0 for _, _, total in report):
            sys.exit(f"mobile-coverage: {path} holds no lines")
        rows.extend(report)
    expected = set()
    if any(path.endswith(".xml") for path in paths):
        expected.update(("core", "app"))
    if any(not path.endswith(".xml") for path in paths):
        expected.update(("WPMCore", "WPMUI"))
    if len(rows) != len(expected) or {row[0] for row in rows} != expected:
        sys.exit("mobile-coverage: missing or duplicate module")
    table = ["| Module | Lines run | Lines | Share |", "| --- | ---: | ---: | ---: |"]
    table += [f"| {name} | {covered} | {total} | {covered / total:.1%} |" for name, covered, total in rows]
    print("\n".join(table))
    if summary := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(summary, "a", encoding="utf-8") as file:
            file.write("### Lines the tests run\n\n" + "\n".join(table) + "\n")


if __name__ == "__main__":
    main(sys.argv[1:])

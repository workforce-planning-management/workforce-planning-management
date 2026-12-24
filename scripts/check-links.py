#!/usr/bin/env python3
"""Check that every relative Markdown link in the repository resolves.

Run from anywhere: `python3 scripts/check-links.py`. Exits 1 and lists each
dead link. External (http, https, mailto) links are not fetched, so this runs
offline and never flakes; a link to a sibling repository must be plain text,
not a link, because it cannot resolve in a fresh clone.

Skipped on purpose: `.sota/` (scan records) and two spec folders that are
reference material written for other repositories, whose example links point
at files that exist only there.

The threat model rests its "mitigated" on tests it names, so each test file and test it names must exist too (WPM-T675).
"""
import os
import re
import subprocess
import sys

ROOT = subprocess.run(
    ["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True, check=True
).stdout.strip()
SKIP = (".sota", "spec/special-files-for-public-repos", "spec/oxford-spelling")
LINK = re.compile(r"\[([^\]]*)\]\(([^)\s#]+)(#[^)]*)?\)")


def markdown_files():
    out = subprocess.run(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard", "*.md"],
        capture_output=True, encoding="utf-8", check=True, cwd=ROOT,
    ).stdout.split("\0")  # -z: without it git quotes a path that is not ASCII, and the file is never found
    return sorted(f for f in set(out) if f and not f.startswith(SKIP))


THREAT_MODEL = "spec/governance/threat-model.md"
PARTS = (
    "",
    "workforce-planning-management-service-with-rust/",
    "workforce-planning-management-ui-with-svelte/",
)


def missing_tests(text, files, source):
    """What the threat model names in backticks and the repository lacks: a source or test file, or a test's name."""
    missing = []
    for number, line in enumerate(text.split("\n"), 1):
        for named in re.findall(r"`([^`\s]+)`", line):
            if re.fullmatch(r"(tests|src|scripts|crates|spec|\.github)/[\w./@-]+\.\w+", named):
                if not any(part + named in files for part in PARTS):
                    missing.append((number, named))
            # A test's name is a sentence: four words or more.
            elif re.fullmatch(r"[a-z0-9]+(_[a-z0-9]+){3,}", named) and not re.search(rf"\bfn {named}\b", source):
                missing.append((number, named))
    return missing


def threat_model_problems():
    if not os.path.exists(os.path.join(ROOT, THREAT_MODEL)):
        return [f"{THREAT_MODEL}: missing, so the tests it names are not checked"]
    listed = subprocess.run(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
        capture_output=True, encoding="utf-8", check=True, cwd=ROOT,
    ).stdout.split("\0")
    files = {f for f in listed if f and os.path.exists(os.path.join(ROOT, f))}
    source = []
    for name in files:
        if name.endswith(".rs"):
            with open(os.path.join(ROOT, name), encoding="utf-8") as handle:
                source.append(handle.read())
    with open(os.path.join(ROOT, THREAT_MODEL), encoding="utf-8") as handle:
        text = handle.read()
    return [
        f"{THREAT_MODEL}:{number}: names {named}, which does not exist"
        for number, named in missing_tests(text, files, "\n".join(source))
    ]


def main():
    dead = threat_model_problems()
    names = markdown_files()
    for name in names:
        path = os.path.join(ROOT, name)
        if not os.path.exists(path):
            dead.append(f"{name}: listed by git but missing, so not checked (stage its deletion)")
            continue
        with open(path, encoding="utf-8") as handle:
            for number, line in enumerate(handle, 1):
                for match in LINK.finditer(line):
                    target = match.group(2)
                    if re.match(r"(https?:|mailto:)", target):
                        continue
                    resolved = os.path.normpath(os.path.join(os.path.dirname(path), target))
                    if not os.path.exists(resolved):
                        dead.append(f"{name}:{number}: {target}")
    for item in dead:
        print(item)
    print(f"{len(dead)} dead link(s) in {len(names)} file(s)")
    return 1 if dead else 0


if __name__ == "__main__":
    sys.exit(main())

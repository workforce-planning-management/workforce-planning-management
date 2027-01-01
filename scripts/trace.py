#!/usr/bin/env python3
"""List the requirements marked built that no test cites (WPM-T512, WPM-R251). Missing citations are advisory.

A requirement is one defined in `spec/` (a `## WPM-R<n>` heading, or a `- **WPM-R<n>` item). No requirement carries a
"built" mark of its own, so a requirement counts as **built** when a task marked done (`- [x]`) in `spec/tasks.md` cites
it, and naming an id is not building it, so:

- a spec round (an entry titled "... spec round" or "Specify ...") builds nothing;
- an id in a done entry's trace header, `*(...)*` or `(...)` after the title, is built;
- elsewhere in a done entry an id is built unless it is in what the entry left out ("Not done:", "Not built:", "Left:" and the
  like, up to the next bold heading), or a task not started (`- [ ]`) has it in its header.

A requirement counts as **cited by a test** when its id appears in:

- a test file: the service's `tests/`, the matcher's `tests/` and `benches/`, the UI's and the site's `tests/`;
- the Swift package's Tests, Android core and app test source sets, and scripts/test-*.py and scripts/test-*.sh;
- the test code inside the service's and the matcher's `src/`: from the first `#[cfg(test)]` in a file to its end.

A citation is a name, not a check: a test that names WPM-R123 and asserts nothing still counts. So this measures where
the trace is missing, not how well anything is tested.

    python3 scripts/trace.py            # the counts, then each built requirement no test cites
    python3 scripts/trace.py --json     # the same, as JSON
    python3 scripts/trace.py --write-index  # refresh the two topic indexes (WPM-T727)
    python3 scripts/trace.py --check-index  # fail on stale indexes
"""
import argparse
from collections import defaultdict
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
API = ROOT / "workforce-planning-management-service-with-rust"
MATCHER = ROOT / "workforce-planning-management-matcher-with-rust"
UI = ROOT / "workforce-planning-management-ui-with-svelte"
SITE = ROOT / "workforce-planning-management.github.io"
SWIFT = ROOT / "workforce-planning-management-mobile-app-with-swift"
ANDROID = ROOT / "workforce-planning-management-mobile-app-with-kotlin"

SPEC = ROOT / "spec"
REGISTRIES = {"R": "requirements.md", "D": "design.md"}
DEFINED = re.compile(r"^(?:##+ |- \*\*)WPM-([RD])(\d+)\b", re.M)
REQ = re.compile(r"\bWPM-R(\d+)\b")
# A range such as "WPM-R101–R104" or "WPM-R1-R3" cites every id in it.
RANGE = re.compile(r"\bWPM-R(\d+)\s*[–-]\s*(?:WPM-)?R(\d+)\b")
ENTRY = re.compile(r"^- \[( |x|~)\] ")
# A task entry's trace header: italic and bracketed anywhere in it, or plain brackets straight after its bold title.
HEADER = re.compile(r"\*\((?:traces to )?(.*?)\)\*", re.S)
PLAIN_HEADER = re.compile(r"\*\*[^*]+\*\*\s*\(([^()]*WPM-[^()]*)\)", re.S)
SPEC_ROUND = re.compile(r"\*\*[^*]*\b[Ss]pec(?:ification)? round\b|\*\*Specify ")
LEFT_OUT = re.compile(
    r"\b(?:Not done|Not built|Not included|Still open|Left)\b[^.\n]{0,40}?:.*?(?=\*\*[A-Z]|\n\s*\n|\Z)", re.S
)
TEST_SUFFIXES = {".rs", ".ts", ".js", ".mjs", ".svelte", ".py", ".swift", ".kt"}
SKIP_DIRS = {"node_modules", "target", ".svelte-kit", "build", "fixtures"}


def ids_in(text: str) -> set[int]:
    found = {int(n) for n in REQ.findall(text)}
    for start, end in RANGE.findall(text):
        a, b = int(start), int(end)
        if a < b <= a + 50:
            found.update(range(a, b + 1))
    return found


def definitions():
    for path in SPEC.rglob("*.md"):
        name = path.relative_to(SPEC).as_posix()
        for kind, number in DEFINED.findall(path.read_text()):
            yield kind, int(number), name


def topic_tables():
    # A plan entry can point to a topic, and README.md can mirror the adjacent index.md.
    sources = defaultdict(set)
    for kind, number, name in definitions():
        if name not in REGISTRIES.values() and name != "tasks.md":
            sources[kind, number].add(name)
    rows = {kind: defaultdict(list) for kind in REGISTRIES}
    for (kind, number), names in sorted(sources.items()):
        for name in names - {"plan.md"} or names:
            path = Path(name)
            if path.name == "README.md" and path.with_name("index.md").as_posix() in names:
                continue
            rows[kind][name].append(f"WPM-{kind}{number}")
    for kind, topics in rows.items():
        table = ["| File | IDs |", "| --- | --- |"]
        for name, ids in sorted(topics.items()):
            table.append(f"| [{name}]({name}) | {', '.join(ids)} |")
        yield SPEC / REGISTRIES[kind], "\n".join(table)


def indexes(write: bool) -> int:
    begin, end = "<!-- begin topic index -->", "<!-- end topic index -->"
    changes = {}
    for path, table in topic_tables():
        text = path.read_text()
        if text.count(begin) != 1 or text.count(end) != 1 or text.find(begin) > text.find(end):
            print(f"{path.name}: expected one ordered pair of topic index markers", file=sys.stderr)
            return 1
        updated = text.partition(begin)[0] + f"{begin}\n\n{table}\n\n{end}" + text.partition(end)[2]
        if text != updated:
            changes[path] = updated
    if changes and not write:
        stale = ", ".join(path.name for path in changes)
        print(f"{stale}: run python3 scripts/trace.py --write-index", file=sys.stderr)
        return 1
    for path, updated in changes.items():
        path.write_text(updated)
    return 0


def entries():
    """Each task entry of `spec/tasks.md`: its mark, and the `- [ ]` line with its indented continuation."""
    mark, lines = None, []
    for line in (ROOT / "spec" / "tasks.md").read_text().splitlines():
        m = ENTRY.match(line)
        if m or (line.strip() and not line.startswith((" ", "\t"))):
            if mark is not None:
                yield mark, "\n".join(lines)
            mark, lines = (m.group(1), [line]) if m else (None, [])
        elif mark is not None:
            lines.append(line)
    if mark is not None:
        yield mark, "\n".join(lines)


def header_ids(text: str) -> set[int]:
    header = HEADER.search(text) or PLAIN_HEADER.search(text)
    return ids_in(header.group(1)) if header else set()


def built() -> set[int]:
    """The ids a done task built (see the module's description for what does not count)."""
    headed: set[int] = set()
    mentioned: set[int] = set()
    not_started: set[int] = set()
    for mark, text in entries():
        if SPEC_ROUND.search(text[:300]):
            continue
        if mark == "x":
            headed |= header_ids(text)
            mentioned |= ids_in(LEFT_OUT.sub(" ", text))
        elif mark == " ":
            not_started |= header_ids(text)
    return headed | (mentioned - not_started)


def files(base: Path):
    if not base.is_dir():
        return
    for path in base.rglob("*"):
        if path.is_file() and path.suffix in TEST_SUFFIXES and not SKIP_DIRS & set(path.relative_to(base).parts):
            yield path


def cited() -> set[int]:
    found: set[int] = set()
    for path in (ROOT / "scripts").glob("test-*"):
        if path.is_file() and path.suffix in {".py", ".sh"}:
            found.update(ids_in(path.read_text()))
    for base in (
        API / "tests", MATCHER / "tests", MATCHER / "benches", UI / "tests", SITE / "tests",
        SWIFT / "Tests", ANDROID / "core/src/test", ANDROID / "app/src/test", ANDROID / "app/src/androidTest",
    ):
        for path in files(base):
            found.update(ids_in(path.read_text(errors="replace")))
    for base in (API / "src", API / "crates", MATCHER / "src"):
        for path in files(base):
            if path.suffix != ".rs":
                continue
            text = path.read_text(errors="replace")
            at = text.find("#[cfg(test)]")
            if at >= 0:
                found.update(ids_in(text[at:]))
    return found


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--json", action="store_true")
    mode.add_argument("--write-index", action="store_true")
    mode.add_argument("--check-index", action="store_true")
    args = parser.parse_args()
    if args.write_index or args.check_index:
        return indexes(args.write_index)
    every = {number for kind, number, _ in definitions() if kind == "R"}
    done, tested = built(), cited()
    built_known = done & every
    untested = sorted(built_known - tested)
    report = {
        "requirements": len(every),
        "built": len(built_known),
        "built_and_cited_by_a_test": len(built_known & tested),
        "built_and_cited_by_no_test": untested,
        "cited_by_a_done_task_but_defined_nowhere": sorted(done - every),
    }
    if args.json:
        print(json.dumps(report, indent=2))
        return 0
    print(f"requirements defined in spec/: {report['requirements']}")
    print(f"built (cited by a done task): {report['built']}")
    print(f"built and cited by a test: {report['built_and_cited_by_a_test']}")
    print(f"built and cited by no test: {len(untested)}")
    if report["cited_by_a_done_task_but_defined_nowhere"]:
        print("cited by a done task but defined nowhere: "
              + ", ".join(f"WPM-R{n}" for n in report["cited_by_a_done_task_but_defined_nowhere"]))
    for n in untested:
        print(f"WPM-R{n}")
    return 0


if __name__ == "__main__":
    sys.exit(main())

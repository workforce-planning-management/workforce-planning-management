#!/usr/bin/env python3
"""Fail if a GitHub Actions job has no `timeout-minutes` (WPM-T508), or if CI's summary job misses one (WPM-T799).

GitHub's own limit is six hours, so a hung step holds a runner, and the merge it gates, for that long.
Each job in `.github/workflows/*.yml` sets its own limit, about twice its slowest recent run and at
least ten minutes. A job that calls a reusable workflow (`uses:` at the job's level) runs no steps
of its own, so it is skipped.

`ci.yml` ends with `every-gate`, the one check to require on `main`. It must need every other job there: a job
it does not name could fail and the merge would still look green.

    python3 scripts/check-job-timeouts.py
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
JOB = re.compile(r"^  ([A-Za-z0-9_-]+):\s*$")
KEY = re.compile(r"^    ([A-Za-z0-9_-]+):")


def missing(path: Path) -> list[str]:
    """The jobs in one workflow file with neither `timeout-minutes` nor a job-level `uses`."""
    bad, in_jobs, job, keys = [], False, None, set()

    def close() -> None:
        if job and "timeout-minutes" not in keys and "uses" not in keys:
            bad.append(job)

    for line in path.read_text().splitlines():
        if re.match(r"^\S", line):
            if in_jobs:
                close()
                job = None
            in_jobs = line.rstrip() == "jobs:"
            continue
        if not in_jobs:
            continue
        if m := JOB.match(line):
            close()
            job, keys = m.group(1), set()
        elif job and (m := KEY.match(line)):
            keys.add(m.group(1))
    if in_jobs:
        close()
    return bad


def unrequired(path: Path, summary: str = "every-gate") -> list[str]:
    """What is wrong with the `needs` of the summary job: a job it misses, or a name that is no job."""
    body = path.read_text().split("\njobs:\n", 1)[1]
    jobs = {m.group(1) for line in body.splitlines() if (m := JOB.match(line))}
    if summary not in jobs:
        return [f"there is no job `{summary}`"]
    block = re.split(r"^  [A-Za-z0-9_-]+:\s*$", body.split(f"\n  {summary}:\n", 1)[1], maxsplit=1, flags=re.M)[0]
    found = re.search(r"^    needs: \[([^\]]*)\]", block, re.M)
    needs = {name.strip() for name in found.group(1).split(",")} if found else set()
    others = jobs - {summary}
    return [f"`{summary}` does not need `{job}`" for job in sorted(others - needs)] + [
        f"`{summary}` needs `{name}`, which is no job" for name in sorted(needs - others)
    ]


def main() -> int:
    problems = [f".github/workflows/ci.yml: {p}" for p in unrequired(ROOT / ".github" / "workflows" / "ci.yml")]
    workflow_dirs = [
        ROOT / ".github" / "workflows",
        ROOT / "workforce-planning-management.github.io" / ".github" / "workflows",
    ]
    for wdir in workflow_dirs:
        if not wdir.is_dir():
            continue
        for path in sorted(wdir.glob("*.y*ml")):
            problems += [f"{path.relative_to(ROOT)}: job `{job}` has no timeout-minutes" for job in missing(path)]
    for problem in problems:
        print(problem)
    if problems:
        return 1
    print("every job has a time limit, and CI's summary job needs every other")
    return 0


if __name__ == "__main__":
    sys.exit(main())

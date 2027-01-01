#!/usr/bin/env python3
"""Refuse a change to a migration that a release has shipped (WPM-T910).

A database that ran a migration refuses to start when its file changes. This compares every migration file of the newest release
tag (`vX.Y.Z`) with the working tree, so it needs no constant to be moved after a release. The checkout must hold the tags.
"""
import re
import subprocess
import sys
from pathlib import Path

MIGRATIONS = "workforce-planning-management-service-with-rust/migrations"


def git(root: Path, *args: str) -> bytes:
    return subprocess.run(["git", "-C", str(root), *args], check=True, capture_output=True).stdout


def newest_release(tags: list[str]) -> str | None:
    releases = [(tuple(map(int, m.groups())), tag) for tag in tags if (m := re.fullmatch(r"v(\d+)\.(\d+)\.(\d+)", tag))]
    return max(releases)[1] if releases else None


def edited(root: Path, tag: str) -> list[str]:
    """The released migration files that are now missing or different."""
    found = []
    for name in git(root, "ls-tree", "-r", "--name-only", tag, "--", MIGRATIONS).decode().splitlines():
        file = root / name
        if not file.is_file() or file.read_bytes() != git(root, "show", f"{tag}:{name}"):
            found.append(name)
    return found


def main(root: Path) -> int:
    tag = newest_release(git(root, "tag", "--list", "v*").decode().split())
    if tag is None:
        print("released migrations: no release tag in this checkout; fetch the tags", file=sys.stderr)
        return 1
    changed = edited(root, tag)
    for name in changed:
        print(f"released migrations: {name} differs from {tag}: add a new migration instead", file=sys.stderr)
    if not changed:
        print(f"released migrations: unchanged since {tag}")
    return 1 if changed else 0


def self_test() -> int:
    import tempfile

    assert newest_release(["v0.2.0", "v0.10.0", "v0.9.1", "v1.0.0-rc1", "other"]) == "v0.10.0"
    assert newest_release([]) is None
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        git(root, "init", "--quiet")
        folder = root / MIGRATIONS
        folder.mkdir(parents=True)
        for name in ("1_a.sql", "2_b.sql"):
            (folder / name).write_text("SELECT 1;\n")
        git(root, "add", "-A")
        git(root, "-c", "user.name=t", "-c", "user.email=t@example.org", "-c", "commit.gpgsign=false", "commit", "--quiet", "-m", "x")
        assert main(root) == 1, "no tag is a failure, not a pass"
        git(root, "-c", "tag.gpgsign=false", "tag", "v0.1.0")
        (folder / "3_c.sql").write_text("SELECT 3;\n")
        assert edited(root, "v0.1.0") == [], "a new migration is fine"
        (folder / "1_a.sql").write_text("SELECT 1; -- a comment\n")
        (folder / "2_b.sql").unlink()
        assert edited(root, "v0.1.0") == [f"{MIGRATIONS}/1_a.sql", f"{MIGRATIONS}/2_b.sql"]
    print("self-test ok")
    return 0


if __name__ == "__main__":
    sys.exit(self_test() if "--self-test" in sys.argv[1:] else main(Path(__file__).resolve().parents[1]))

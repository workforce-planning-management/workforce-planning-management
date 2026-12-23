#!/usr/bin/env python3
"""Fail if a change adds an identifier of a real deployment to this public repository (WPM-R309, WPM-D248, WPM-T689).

This repository is public, so a document, a commit message or a pull request must carry a placeholder, not a
project number, an organisation or billing path, a service address, a customer id, or a private email address. Secrets
are gitleaks's job (the `secrets` CI job); this script is for identifiers, which are not secret but are not public either.

It reads **the lines a change adds** and the **commit messages** in a range, not the whole tree, so what is already public stays
public and the check stays quiet. Classes:

    number     a run of 10 or more digits on a line that talks about a project, billing, organisation, folder, customer,
               account, tenant or workspace, or `projects/<digits>`
    path       `organizations/<digits>`, `folders/<digits>`, `billingAccounts/<id>`
    service    a `*.run.app` host
    customer   a Workspace customer id (`C0` and seven characters) on a line about a customer
    email      (in documents and configuration, and commit messages; not in source and test fixtures) an address that is not `noreply`, an `example` or `localhost` domain, or one the repository already publishes as
               a contact (CODEOWNERS, MAINTAINERS.md, SECURITY.md, CITATION.cff, CONTRIBUTING.md)

A line can opt out with `private-identifiers: ok <reason>` on the same line; the reason is required.

    python3 scripts/check-private-identifiers.py                # origin/main...HEAD (or HEAD~1)
    python3 scripts/check-private-identifiers.py A..B           # a commit range
    python3 scripts/check-private-identifiers.py HEAD           # the working tree against HEAD
    python3 scripts/check-private-identifiers.py --all          # every tracked file, as a survey
    python3 scripts/check-private-identifiers.py --self-test    # synthetic cases, one per class
"""
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CONTACT_FILES = ["CODEOWNERS", "MAINTAINERS.md", "SECURITY.md", "CITATION.cff", "CONTRIBUTING.md"]
CONTEXT = re.compile(r"project|billing|organi[sz]ation|folder|customer|account|tenant|workspace", re.I)
NUMBER = re.compile(r"(?<![\w.#/-])[0-9]{10,}(?![\w.])")
PROJECTS = re.compile(r"\bprojects/[0-9]{8,}\b")
PATH = re.compile(r"\b(?:organizations|folders)/[0-9]{6,}\b|\bbillingAccounts/[0-9A-Fa-f]{6}-[0-9A-Fa-f]{6}")
SERVICE = re.compile(r"\b[a-z0-9-]+\.run\.app\b", re.I)
CUSTOMER = re.compile(r"\bC0[0-9a-z]{7}\b")
EMAIL = re.compile(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}\b")
OPT_OUT = re.compile(r"private-identifiers: ok \S")
PUBLIC_EMAIL_DOMAINS = re.compile(r"(^|\.)(example|example\.com|example\.org|example\.net|localhost|invalid|test)$|noreply|^users\.noreply\.", re.I)
# GitHub's support address, which Dependabot signs its own commits off with: it is GitHub's, not a deployment's (WPM-T797).
PUBLIC_ADDRESSES = {"support@github.com"}
DOC_SUFFIX = {".md", ".yml", ".yaml", ".toml", ".json", ".txt", ".sh", ".cff", ".env", ".example", ""}
SKIP_SUFFIX = {".lock", ".png", ".jpg", ".svg", ".ico", ".woff", ".woff2", ".pdf"}
SKIP_PATHS = ("workforce-planning-management.github.io/src/content/",)
# This file holds one synthetic example of each class for its own self-test, so it is the one file not scanned.
SELF = "scripts/check-private-identifiers.py"
SKIP_NAMES = {"pnpm-lock.yaml", "pnpm-workspace.yaml", "Cargo.lock", "package-lock.json"}


def git(*args: str) -> str:
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, check=True).stdout


def published_contacts() -> set[str]:
    """Addresses the repository already lists as contacts: they are public on purpose."""
    found: set[str] = set()
    for name in CONTACT_FILES:
        path = ROOT / name
        if path.is_file():
            found.update(m.group(0).lower() for m in EMAIL.finditer(path.read_text(errors="ignore")))
    return found


def findings(text: str, contacts: set[str], emails: bool = True) -> list[tuple[str, str]]:
    """(class, match) for each private identifier in one line of text."""
    if OPT_OUT.search(text):
        return []
    out: list[tuple[str, str]] = []
    for m in PROJECTS.finditer(text):
        out.append(("number", m.group(0)))
    if CONTEXT.search(text):
        out.extend(("number", m.group(0)) for m in NUMBER.finditer(text))
        out.extend(("customer", m.group(0)) for m in CUSTOMER.finditer(text) if re.search("customer", text, re.I))
    out.extend(("path", m.group(0)) for m in PATH.finditer(text))
    out.extend(("service", m.group(0)) for m in SERVICE.finditer(text))
    for m in EMAIL.finditer(text if emails else ""):
        address = m.group(0)
        if address.lower().startswith("git@"):
            continue
        domain = address.rsplit("@", 1)[1]
        if PUBLIC_EMAIL_DOMAINS.search(domain) or PUBLIC_EMAIL_DOMAINS.search(address) or address.lower() in contacts | PUBLIC_ADDRESSES:
            continue
        out.append(("email", address))
    return out


def added_lines(rng: str) -> list[tuple[str, str]]:
    """(file, line) for every line the range adds, outside the generated and binary files."""
    diff = git("diff", "--unified=0", "--no-color", rng, "--", ".")
    current, rows = "", []
    for line in diff.splitlines():
        if line.startswith("+++ b/"):
            current = line[6:]
        elif line.startswith("+") and not line.startswith("+++"):
            if current == SELF or Path(current).suffix in SKIP_SUFFIX or Path(current).name in SKIP_NAMES or current.startswith(SKIP_PATHS):
                continue
            rows.append((current, line[1:]))
    return rows


def default_range() -> str:
    for base in ("origin/main", "main"):
        if subprocess.run(["git", "rev-parse", "--verify", "-q", base], cwd=ROOT, capture_output=True).returncode == 0:
            merge_base = git("merge-base", base, "HEAD").strip()
            if merge_base != git("rev-parse", "HEAD").strip():
                return f"{merge_base}..HEAD"
    return "HEAD~1..HEAD"


def self_test() -> int:
    contacts = {"maintainer@public.example.org"}
    cases = [
        ("project number 123456789012 is ours", "number"),
        ("gcloud projects describe projects/123456789012", "number"),
        ("organizations/123456789012", "path"),
        ("billingAccounts/0A1B2C-3D4E5F-678901", "path"),
        ("the service is at https://wpm-abc123-ew.a.run.app/", "service"),
        ("the customer id is C03abc12x", "customer"),
        ("write to someone@private-domain.org", "email"),
        ("write to someone.else@github.com", "email"),
    ]
    bad = 0
    for text, kind in cases:
        got = {k for k, _ in findings(text, contacts)}
        if kind not in got:
            print(f"self-test: {kind} not found in {text!r}: {got}", file=sys.stderr)
            bad += 1
    clean = [
        "noreply@anthropic.com",
        "user@example.org and a@localhost",
        "Signed-off-by: dependabot[bot] <support@github.com>",
        "a number 12345678901234 with no context",
        "maintainer@public.example.org",
        "project 123456789012 # private-identifiers: ok a synthetic fixture",
        "organizations/courses",
        "a run.app mention without a host",
    ]
    for text in clean:
        got = findings(text, contacts)
        if got:
            print(f"self-test: false positive on {text!r}: {got}", file=sys.stderr)
            bad += 1
    print("self-test failed" if bad else "self-test ok: one case per class, and what must pass does")
    return 1 if bad else 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    contacts = published_contacts()
    rows: list[tuple[str, str]]
    messages = ""
    if "--all" in argv:
        rows = []
        for name in git("ls-files", "-z").split("\0"):
            path = ROOT / name
            if not name or name == SELF or path.suffix in SKIP_SUFFIX or path.name in SKIP_NAMES or name.startswith(SKIP_PATHS) or not path.is_file():
                continue
            try:
                rows.extend((name, line) for line in path.read_text(encoding="utf-8").splitlines())
            except (UnicodeDecodeError, OSError):
                continue
    else:
        rng = next((a for a in argv if not a.startswith("--")), default_range())
        rows = added_lines(rng)
        # `HEAD` alone means the working tree against HEAD: no commits to read, only lines.
        messages = git("log", "--format=%B", rng) if ".." in rng else ""
    bad = []
    for name, line in rows:
        bad.extend((name, kind, hit) for kind, hit in findings(line, contacts, Path(name).suffix in DOC_SUFFIX))
    for line in messages.splitlines():
        bad.extend(("(commit message)", kind, hit) for kind, hit in findings(line, contacts))
    for name, kind, hit in bad:
        print(f"{name}: {kind}: {hit}", file=sys.stderr)
    if bad:
        print(f"{len(bad)} private identifier(s): use a placeholder, or add `private-identifiers: ok <reason>` to the line", file=sys.stderr)
        return 1
    print("no private identifiers added")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

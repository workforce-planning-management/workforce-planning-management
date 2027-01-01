#!/usr/bin/env python3
"""Enforce WPM containerization policy (spec/containerization-in-wpm.md, WPM-R330–R333).

Checks:
  1. Zero `Dockerfile` / `*.dockerfile` files in the repository (`Containerfile` only).
  2. Every external container image reference across Containerfiles, YAML workflows/compose,
     scripts, and `tests/keycloak.rs` is fully qualified (`domain.tld/...`), pinned by
     `@sha256:<64-hex>`, and listed in `spec/governance/container-supply-chain-inventory.md`
     (with `docker.io` references documenting an independent alternative).
  3. Zero Google container/signing dependencies (`gcr.io`, `pkg.dev`, `fulcio.sigstore.dev`,
     `rekor.sigstore.dev`, `sigstore/cosign-installer`, `actions/attest-build-provenance`)
     and zero `docker ` CLI invocations in workflows, scripts, or Makefiles.
  4. Every runtime `Containerfile` sets an explicit numeric non-root `USER <uid>:<gid>`
     (`uid > 0`, `gid > 0`) in its final stage and uses executable-form JSON-array
     `ENTRYPOINT` (and `CMD` if present).
  5. Every service in `compose.yaml`, `workforce-planning-management-service-with-rust/compose.test.yaml`,
     and `deploy/zot/compose.yaml` sets `read_only: true`, `cap_drop: [ALL]`,
     `no-new-privileges`, `pids_limit`, `mem_limit`, and `cpus`, binds host ports to
     `127.0.0.1:`, never sets `privileged: true`, and never mounts container engine sockets.
  6. `deploy/scan-exceptions.json` is valid JSON with complete, non-expired entries.

    python3 scripts/check-container-policy.py
    python3 scripts/check-container-policy.py --self-test
"""
from __future__ import annotations

import datetime as dt
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
INVENTORY = ROOT / "spec" / "governance" / "container-supply-chain-inventory.md"
EXCEPTIONS = ROOT / "deploy" / "scan-exceptions.json"
COMPOSE_FILES = [
    "compose.yaml",
    "workforce-planning-management-service-with-rust/compose.test.yaml",
    "deploy/zot/compose.yaml",
]
FORBIDDEN_PROVIDERS = re.compile(
    r"(gcr\.io|[\w.-]+\.pkg\.dev|fulcio\.sigstore\.dev|rekor\.sigstore\.dev|"
    r"sigstore/cosign-installer|actions/attest-build-provenance)"
)
# Applied to the line with its indentation removed: a `run: |` block, a Makefile recipe and a function body all indent.
DOCKER_CLI = re.compile(
    r"(?:^@?|[;&|(]\s*|\brun:\s*|\b(?:then|do|else|sudo|exec|env)\s+)"
    r"docker\s+(?:build|buildx|run|pull|push|save|load|compose|login|exec|rm|stop|start|tag|create|volume|network)\b"
)
IMAGE_FULL = re.compile(r"^[a-z0-9.-]+\.[a-z]{2,}/[\w./-]+:[\w.-]+@sha256:[0-9a-f]{64}$")
QUALIFIED_HOST = re.compile(r"^[a-z0-9.-]+\.[a-z]{2,}/")
NUMERIC_USER = re.compile(r"^USER\s+([1-9][0-9]*):([1-9][0-9]*)\s*$", re.IGNORECASE)
JSON_EXEC = re.compile(r"^(?:ENTRYPOINT|CMD)\s+\[.+\]\s*$", re.IGNORECASE)
REQUIRED_EXCEPTION_FIELDS = ("id", "package", "image", "reason", "owner", "mitigation", "expires_on")
SELF_NAMES = {"scripts/check-container-policy.py", "scripts/check-actions-pinned.py"}


def git_files() -> list[str]:
    out = subprocess.run(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard", "-z"],
        cwd=ROOT,
        capture_output=True,
        encoding="utf-8",
        check=True,
    ).stdout
    return sorted(f for f in set(out.split("\0")) if f and (ROOT / f).is_file())


def check_containerfile_text(name: str, text: str) -> list[str]:
    bad: list[str] = []
    stages: list[dict[str, object]] = []
    current: dict[str, object] | None = None
    arg_defaults: dict[str, str] = {}
    for num, raw in enumerate(text.splitlines(), 1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if m := re.match(r"^ARG\s+(\w+)\s*=\s*[\"']?([^\s\"']+)", line, re.IGNORECASE):
            arg_defaults[m.group(1)] = m.group(2)
        if m := re.match(r"^FROM\s+(?:--platform=\S+\s+)?(\S+)(?:\s+AS\s+(\S+))?", line, re.IGNORECASE):
            target = m.group(1)
            if target.startswith("${") and target.endswith("}"):
                target = arg_defaults.get(target[2:-1], target)
            current = {
                "base": target,
                "user": None,
                "entrypoint": None,
                "cmd": None,
                "line": num,
            }
            stages.append(current)
            continue
        if current is None:
            continue
        if re.match(r"^USER\s+", line, re.IGNORECASE):
            current["user"] = line
        elif re.match(r"^ENTRYPOINT\s+", line, re.IGNORECASE):
            current["entrypoint"] = line
        elif re.match(r"^CMD\s+", line, re.IGNORECASE):
            current["cmd"] = line

    if not stages:
        return [f"{name}: contains no FROM stage"]
    # Skip standalone base-builder Containerfiles that are only consumed as FROM bases.
    if name.startswith("deploy/base/Containerfile."):
        return bad
    final = stages[-1]
    user_line = final["user"]
    if not isinstance(user_line, str) or not NUMERIC_USER.match(user_line):
        bad.append(f"{name}: final stage must set explicit numeric non-root USER <uid>:<gid> (got {user_line!r})")
    ep = final["entrypoint"]
    if not isinstance(ep, str) or not JSON_EXEC.match(ep):
        bad.append(f"{name}: final stage must use executable-form JSON-array ENTRYPOINT (got {ep!r})")
    cmd = final["cmd"]
    if cmd is not None and (not isinstance(cmd, str) or not JSON_EXEC.match(cmd)):
        bad.append(f"{name}: final stage CMD must use executable-form JSON array (got {cmd!r})")
    return bad


def extract_compose_services(text: str) -> dict[str, str]:
    services: dict[str, str] = {}
    in_services = False
    current_name: str | None = None
    buf: list[str] = []
    for line in text.splitlines():
        if re.match(r"^\S", line):
            if in_services and current_name:
                services[current_name] = "\n".join(buf)
                current_name, buf = None, []
            in_services = line.strip() == "services:"
            continue
        if not in_services:
            continue
        if m := re.match(r"^  ([A-Za-z0-9_-]+):\s*$", line):
            if current_name:
                services[current_name] = "\n".join(buf)
            current_name, buf = m.group(1), []
        elif current_name:
            buf.append(line)
    if in_services and current_name:
        services[current_name] = "\n".join(buf)
    return services


def check_compose_text(name: str, text: str) -> list[str]:
    bad: list[str] = []
    services = extract_compose_services(text)
    if not services:
        return [f"{name}: no services found"]
    for svc, block in services.items():
        if not re.search(r"^\s+read_only:\s*true\s*$", block, re.M):
            bad.append(f"{name} ({svc}): missing read_only: true")
        if not re.search(r"^\s+cap_drop:\s*\n\s+-\s+ALL\s*$", block, re.M):
            bad.append(f"{name} ({svc}): missing cap_drop: [ALL]")
        if "no-new-privileges:true" not in block:
            bad.append(f"{name} ({svc}): missing security_opt no-new-privileges:true")
        if not re.search(r"^\s+user:\s*[\"']?[1-9][0-9]*:[1-9][0-9]*[\"']?\s*$", block, re.M):
            bad.append(f"{name} ({svc}): missing explicit numeric non-root user")
        for key in ("pids_limit", "mem_limit", "cpus"):
            if not re.search(rf"^\s+{key}:\s*\S+", block, re.M):
                bad.append(f"{name} ({svc}): missing {key}")
        if re.search(r"^\s+privileged:\s*true\s*$", block, re.M):
            bad.append(f"{name} ({svc}): privileged: true is forbidden")
        if "docker.sock" in block or "podman.sock" in block:
            bad.append(f"{name} ({svc}): mounting a container engine socket is forbidden")
        for entry in unbound_ports(block):
            bad.append(f"{name} ({svc}): port mapping {entry!r} is not bound to 127.0.0.1")
        for m in re.finditer(r"^\s+(network_mode|pid|ipc|userns_mode):\s*[\"']?host\b", block, re.M):
            bad.append(f"{name} ({svc}): {m.group(1)}: host is forbidden")
        for m in re.finditer(r"^\s+(cap_add|devices):", block, re.M):
            bad.append(f"{name} ({svc}): {m.group(1)} is forbidden")
    return bad


def unbound_ports(block: str) -> list[str]:
    """Every entry under a service's `ports:`, in any form, that does not say it listens on 127.0.0.1 only.

    What cannot be read as such an entry is reported too: an alias, a flow mapping, a bare container port.
    """
    lines = block.splitlines()
    found: list[str] = []
    for start, line in enumerate(lines):
        head = re.match(r"^(\s*)ports:(.*)$", line)
        if not head:
            continue
        indent, rest = len(head.group(1)), head.group(2).split(" #")[0].strip()
        if rest:  # flow style: ports: ["127.0.0.1:80:80"]
            entries = [[item.strip()] for item in rest.strip("[]").split(",") if item.strip()]
        else:
            entries = []
            for follow in lines[start + 1 :]:
                text = follow.strip()
                if not text or text.startswith("#"):
                    continue
                depth = len(follow) - len(follow.lstrip())
                if depth < indent or (depth == indent and not text.startswith("-")):
                    break
                if text.startswith("-"):
                    entries.append([text[1:].strip()])
                elif entries:
                    entries[-1].append(text)
        for entry in entries:
            first = entry[0].split(" #")[0].strip()
            if re.match(r"(?:target|published|host_ip|protocol|mode|name|app_protocol):", first):  # long form
                fields = dict(part.split(":", 1) for part in entry if ":" in part)
                if fields.get("host_ip", "").split(" #")[0].strip().strip("\"'") != "127.0.0.1":
                    found.append(" ".join(entry))
            elif not first.strip("\"'").startswith("127.0.0.1:"):
                found.append(first.strip("\"'"))
    return found


# The same limit as scripts/evaluate-image-scan.py: no exception is for good (WPM-D281).
MAX_EXCEPTION_DAYS = 100
EXCEPTION_IMAGES = {"wpm-api", "wpm-ui", "api", "ui"}


def check_exceptions_data(data: dict, today: dt.date) -> list[str]:
    bad: list[str] = []
    entries = data.get("exceptions")
    if not isinstance(entries, list):
        return ["scan-exceptions.json: missing list field 'exceptions'"]
    for idx, entry in enumerate(entries):
        if not isinstance(entry, dict):
            bad.append(f"scan-exceptions.json[{idx}]: entry must be an object")
            continue
        for field in REQUIRED_EXCEPTION_FIELDS:
            val = entry.get(field)
            if not isinstance(val, str) or not val.strip():
                bad.append(f"scan-exceptions.json[{idx}]: missing or blank field {field!r}")
        exp = entry.get("expires_on")
        if isinstance(exp, str) and exp.strip():
            try:
                parsed = dt.date.fromisoformat(exp.strip())
            except ValueError:
                bad.append(f"scan-exceptions.json[{idx}]: invalid expires_on {exp!r}")
            else:
                if parsed < today:
                    bad.append(f"scan-exceptions.json[{idx}]: exception {entry.get('id')} expired on {exp}")
                elif parsed > today + dt.timedelta(days=MAX_EXCEPTION_DAYS):
                    bad.append(
                        f"scan-exceptions.json[{idx}]: exception {entry.get('id')} expires on {exp}, more than "
                        f"{MAX_EXCEPTION_DAYS} calendar days ahead"
                    )
        if entry.get("image") not in EXCEPTION_IMAGES:
            bad.append(f"scan-exceptions.json[{idx}]: image must name one image ({', '.join(sorted(EXCEPTION_IMAGES))})")
    return bad


def collect_external_images(files: list[str]) -> list[tuple[str, int, str]]:
    found: list[tuple[str, int, str]] = []
    for rel in files:
        path = ROOT / rel
        name = path.name
        if path.suffix in {".md", ".json", ".lock", ".svg", ".png"} or rel in SELF_NAMES:
            continue
        try:
            lines = path.read_text(encoding="utf-8").splitlines()
        except (UnicodeDecodeError, OSError):
            continue
        stages: set[str] = set()
        for num, raw in enumerate(lines, 1):
            line = raw.strip()
            if path.suffix in {".yml", ".yaml"}:
                if m := re.match(r"^image:\s*[\"']?([^\s\"']+)", line):
                    ref = m.group(1)
                    if not ref.startswith(("$", "*")) and not ref.endswith(":local"):
                        found.append((rel, num, ref))
            if name.startswith("Containerfile") or name.startswith("Dockerfile"):
                if m := re.match(r"^ARG\s+\w*IMAGE\s*=\s*[\"']?([^\s\"']+)", line, re.IGNORECASE):
                    ref = m.group(1)
                    if not ref.startswith("localhost/"):
                        found.append((rel, num, ref))
                if m := re.match(r"^FROM\s+(?:--platform=\S+\s+)?(\S+)(?:\s+AS\s+(\S+))?", line, re.IGNORECASE):
                    ref = m.group(1)
                    if ref.lower() != "scratch" and ref not in stages and not ref.startswith("$"):
                        found.append((rel, num, ref))
                    if m.group(2):
                        stages.add(m.group(2))
                if m := re.search(r"--from=(\S+)", line):
                    ref = m.group(1)
                    if "/" in ref and ref not in stages:
                        found.append((rel, num, ref))
            if path.suffix == ".sh":
                if not line.startswith("#"):
                    for ref in re.findall(r"\b((?:docker\.io|quay\.io|ghcr\.io)/[\w./:-]+@sha256:[0-9a-f]{64})", line):
                        found.append((rel, num, ref))
        if rel == "workforce-planning-management-service-with-rust/tests/keycloak.rs":
            text = "\n".join(lines)
            img = re.search(r'const\s+KEYCLOAK_IMAGE\s*:\s*&str\s*=\s*"([^"]+)"', text)
            tag = re.search(r'const\s+KEYCLOAK_TAG\s*:\s*&str\s*=\s*"([^"]+)"', text)
            dig = re.search(r'const\s+KEYCLOAK_DIGEST\s*:\s*&str\s*=\s*"([^"]+)"', text)
            if img and tag and dig:
                found.append((rel, 1, f"{img.group(1)}:{tag.group(1)}@{dig.group(1)}"))
    return found


def self_test() -> int:
    bad = 0
    # 1. Containerfile checks
    good_cf = "FROM scratch AS runtime\nUSER 10001:10001\nENTRYPOINT [\"/app/wpm\"]\nCMD [\"start\"]\n"
    if check_containerfile_text("Containerfile", good_cf):
        print("self-test: valid Containerfile rejected", file=sys.stderr)
        bad += 1
    bad_cf = "FROM scratch AS runtime\nUSER wpm\nENTRYPOINT /app/wpm\n"
    if len(check_containerfile_text("Containerfile", bad_cf)) != 2:
        print("self-test: bad Containerfile not caught", file=sys.stderr)
        bad += 1
    # 2. Compose checks
    bad_compose = "services:\n  app:\n    image: x\n    ports:\n      - \"5432:5432\"\n    privileged: true\n"
    errs = check_compose_text("compose.yaml", bad_compose)
    if not any("privileged" in e for e in errs) or not any("127.0.0.1" in e for e in errs):
        print(f"self-test: bad compose not caught: {errs}", file=sys.stderr)
        bad += 1
    # Every way of publishing on all interfaces, or of leaving the sandbox.
    head = "services:\n  app:\n    image: x\n"
    for form in (
        '    ports: ["5432:5432"]\n',
        '    ports:\n      - "5432:5432/tcp"\n',
        '    ports:\n      - "5432"\n',
        '    ports:\n      - "5000-5010:5000-5010"\n',
        '    ports:\n      - "[::]:5432:5432"\n',
        "    ports:\n      - target: 5432\n        published: 5432\n",
        "    ports:\n    - 5432:5432\n",
        "    network_mode: host\n",
        "    cap_add: [SYS_ADMIN]\n",
        "    devices:\n      - /dev/kvm\n",
    ):
        if not any("127.0.0.1" in e or "forbidden" in e for e in check_compose_text("c", head + form)):
            print(f"self-test: not caught: {form!r}", file=sys.stderr)
            bad += 1
    bound = head + '    ports:\n      - "127.0.0.1:5432:5432"\n      - host_ip: 127.0.0.1\n        target: 80\n    volumes:\n      - data:/data\n'
    if any("port" in e for e in check_compose_text("c", bound)):
        print("self-test: a loopback port rejected", file=sys.stderr)
        bad += 1
    for line in ("          docker build .", "\tdocker run x", "  sudo docker push x", "\t@docker compose up"):
        if not DOCKER_CLI.search(line.strip()):
            print(f"self-test: docker call not caught: {line!r}", file=sys.stderr)
            bad += 1
    for line in ("echo 'not podman-docker run'", "see docker build in the docs"):
        if DOCKER_CLI.search(line):
            print(f"self-test: not a docker call: {line!r}", file=sys.stderr)
            bad += 1
    # 3. Exceptions checks
    expired = {"exceptions": [{"id": "X", "package": "p", "image": "api", "reason": "r", "owner": "o", "mitigation": "m", "expires_on": "2020-01-01"}]}
    if not any("expired" in e for e in check_exceptions_data(expired, dt.date(2026, 12, 25))):
        print("self-test: expired exception not caught", file=sys.stderr)
        bad += 1
    valid = {"exceptions": [{"id": "X", "package": "p", "image": "api", "reason": "r", "owner": "o", "mitigation": "m", "expires_on": "2027-01-01"}]}
    if check_exceptions_data(valid, dt.date(2026, 12, 25)):
        print("self-test: valid exception rejected", file=sys.stderr)
        bad += 1
    for change in ({"expires_on": "9999-12-31"}, {"image": "*"}):
        if not check_exceptions_data({"exceptions": [{**valid["exceptions"][0], **change}]}, dt.date(2026, 12, 25)):
            print(f"self-test: {change} accepted", file=sys.stderr)
            bad += 1
    print("self-test failed" if bad else "self-test ok: container policy checks behave as required")
    return 1 if bad else 0


def main() -> int:
    if "--self-test" in sys.argv[1:]:
        return self_test()
    problems: list[str] = []
    files = git_files()

    # 1. No Dockerfiles
    for rel in files:
        base = Path(rel).name.lower()
        if base == "dockerfile" or base.startswith("dockerfile.") or base.endswith(".dockerfile"):
            problems.append(f"{rel}: rename Dockerfile to Containerfile (WPM-R330)")

    # 2. External images qualified, pinned, and inventoried
    if not INVENTORY.is_file():
        problems.append("spec/governance/container-supply-chain-inventory.md is missing")
        inventory_text = ""
    else:
        inventory_text = INVENTORY.read_text(encoding="utf-8")
    for rel, num, ref in collect_external_images(files):
        if not QUALIFIED_HOST.match(ref):
            problems.append(f"{rel}:{num}: image {ref!r} is not fully qualified")
        elif not IMAGE_FULL.match(ref):
            problems.append(f"{rel}:{num}: image {ref!r} must include version tag and @sha256 digest")
        elif ref not in inventory_text:
            problems.append(f"{rel}:{num}: image {ref!r} is missing from spec/governance/container-supply-chain-inventory.md")

    # 3. Forbidden Google container/signing deps and docker CLI invocations
    for rel in files:
        if rel in SELF_NAMES or rel.startswith(("spec/", "docs/", "locales/")) or rel.endswith((".md", ".lock", ".json")):
            continue
        path = ROOT / rel
        try:
            lines = path.read_text(encoding="utf-8").splitlines()
        except (UnicodeDecodeError, OSError):
            continue
        for num, line in enumerate(lines, 1):
            if m := FORBIDDEN_PROVIDERS.search(line):
                problems.append(f"{rel}:{num}: forbidden Google/Sigstore dependency {m.group(1)!r}")
            if path.suffix in {".sh", ".yml", ".yaml"} or path.name == "Makefile":
                if not line.lstrip().startswith("#") and DOCKER_CLI.search(line.strip()):
                    problems.append(f"{rel}:{num}: docker CLI call found (use podman, WPM-R330)")

    # 4. Containerfiles
    for rel in files:
        if Path(rel).name.startswith("Containerfile"):
            problems.extend(check_containerfile_text(rel, (ROOT / rel).read_text(encoding="utf-8")))

    # 5. Compose files
    for rel in COMPOSE_FILES:
        p = ROOT / rel
        if not p.is_file():
            problems.append(f"{rel}: missing expected compose file")
        else:
            problems.extend(check_compose_text(rel, p.read_text(encoding="utf-8")))

    # 6. Scan exceptions
    if not EXCEPTIONS.is_file():
        problems.append("deploy/scan-exceptions.json is missing")
    else:
        try:
            data = json.loads(EXCEPTIONS.read_text(encoding="utf-8"))
        except json.JSONDecodeError as exc:
            problems.append(f"deploy/scan-exceptions.json: invalid JSON: {exc}")
        else:
            problems.extend(check_exceptions_data(data, dt.date.today()))

    for problem in problems:
        print(problem, file=sys.stderr)
    if problems:
        print(f"{len(problems)} container policy problem(s)", file=sys.stderr)
        return 1
    print("container policy ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())

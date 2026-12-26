#!/usr/bin/env python3
"""List pinned container images and check upstream OCI registries for newer digests (WPM-R333).

Queries the OCI Distribution v2 HTTP API directly (no Docker or Google software).

    python3 scripts/check-image-digests.py --list
    python3 scripts/check-image-digests.py --report
    python3 scripts/check-image-digests.py --propose
    python3 scripts/check-image-digests.py --self-test
"""
from __future__ import annotations

import json
import re
import subprocess
import sys
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PINNED = re.compile(r"\b([a-z0-9.-]+\.[a-z]{2,})/([\w./-]+):([\w.-]+)@(sha256:[0-9a-f]{64})\b")
SKIP_SUFFIX = {".lock", ".png", ".jpg", ".svg", ".json"}
ACCEPT_HEADERS = (
    "application/vnd.oci.image.index.v1+json, "
    "application/vnd.docker.distribution.manifest.list.v2+json, "
    "application/vnd.oci.image.manifest.v1+json, "
    "application/vnd.docker.distribution.manifest.v2+json"
)


def parse_refs(text: str) -> set[tuple[str, str, str, str]]:
    return set(PINNED.findall(text))


def collect_repo_refs() -> list[tuple[str, str, str, str]]:
    files = subprocess.run(
        ["git", "ls-files", "-z"], cwd=ROOT, capture_output=True, encoding="utf-8", check=True
    ).stdout.split("\0")
    refs: set[tuple[str, str, str, str]] = set()
    for rel in files:
        p = ROOT / rel
        if not rel or not p.is_file() or p.suffix in SKIP_SUFFIX or rel.endswith(".md"):
            continue
        try:
            text = p.read_text(encoding="utf-8")
        except (UnicodeDecodeError, OSError):
            continue
        refs.update(parse_refs(text))
    kc = ROOT / "workforce-planning-management-service-with-rust" / "tests" / "keycloak.rs"
    if kc.is_file():
        t = kc.read_text(encoding="utf-8")
        im = re.search(r'const\s+KEYCLOAK_IMAGE\s*:\s*&str\s*=\s*"([^"]+)"', t)
        tg = re.search(r'const\s+KEYCLOAK_TAG\s*:\s*&str\s*=\s*"([^"]+)"', t)
        dg = re.search(r'const\s+KEYCLOAK_DIGEST\s*:\s*&str\s*=\s*"([^"]+)"', t)
        if im and tg and dg:
            host, repo = im.group(1).split("/", 1)
            refs.add((host, repo, tg.group(1), dg.group(1)))
    return sorted(refs)


def fetch_token(registry: str, repo: str) -> str | None:
    endpoints = {
        "docker.io": ("https://auth.docker.io/token", "registry.docker.io"),
        "ghcr.io": ("https://ghcr.io/token", "ghcr.io"),
        "quay.io": ("https://quay.io/v2/auth", "quay.io"),
    }
    if registry not in endpoints:
        return None
    auth_url, service = endpoints[registry]
    query = urllib.parse.urlencode({"service": service, "scope": f"repository:{repo}:pull"})
    with urllib.request.urlopen(f"{auth_url}?{query}", timeout=15) as resp:
        return json.loads(resp.read().decode("utf-8")).get("token")


def upstream_digest(registry: str, repo: str, tag: str) -> str:
    api_host = "registry-1.docker.io" if registry == "docker.io" else registry
    token = fetch_token(registry, repo)
    headers = {"Accept": ACCEPT_HEADERS}
    if token:
        headers["Authorization"] = f"Bearer {token}"
    req = urllib.request.Request(f"https://{api_host}/v2/{repo}/manifests/{tag}", method="HEAD", headers=headers)
    with urllib.request.urlopen(req, timeout=15) as resp:
        dig = resp.headers.get("Docker-Content-Digest")
        if not dig:
            raise RuntimeError("missing Docker-Content-Digest header")
        return dig


def self_test() -> int:
    sample = "FROM docker.io/library/rust:1.100.1-slim-bookworm@sha256:" + "a" * 64
    refs = parse_refs(sample)
    if refs != {("docker.io", "library/rust", "1.100.1-slim-bookworm", "sha256:" + "a" * 64)}:
        print(f"self-test failed: {refs}", file=sys.stderr)
        return 1
    print("self-test ok: digest reference parsing works")
    return 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    refs = collect_repo_refs()
    if "--list" in argv or ("--report" not in argv and "--propose" not in argv):
        for reg, repo, tag, dig in refs:
            print(f"{reg}/{repo}:{tag}@{dig}")
        return 0
    propose = "--propose" in argv
    updates = 0
    errors = 0
    for reg, repo, tag, current in refs:
        label = f"{reg}/{repo}:{tag}"
        try:
            latest = upstream_digest(reg, repo, tag)
        except (urllib.error.URLError, RuntimeError, TimeoutError, OSError) as exc:
            print(f"ERROR   {label}: {exc}")
            errors += 1
            continue
        if latest == current:
            print(f"CURRENT {label} {current}")
        else:
            updates += 1
            print(f"UPDATE  {label}: {current} -> {latest}")
    print(f"{len(refs)} image(s) checked: {updates} update(s) available, {errors} error(s)")
    if propose and updates:
        return 1
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

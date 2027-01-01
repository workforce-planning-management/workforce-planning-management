#!/usr/bin/env python3
"""Evaluate a Trivy JSON report against WPM's vulnerability & coverage gate (WPM-R333, WPM-D281).

Rules:
  1. Scanner coverage check: reject zero-package reports before trusting zero findings.
     - API images (`wpm-api` / `workforce-planning-management`) require `rust-binary` packages (>= 50).
     - UI images (`wpm-ui` / `workforce-planning-management-ui`) require both `os-pkgs` and `node-pkg` (> 0).
     - Other images require at least 1 scanned package.
  2. Block on any CISA Known Exploited Vulnerability (KEV) match across ALL severities, unless
     never silently suppressed (KEV always blocks).
  3. Block on any fixable HIGH or CRITICAL vulnerability not covered by a valid, non-expired
     exception in `deploy/scan-exceptions.json`.
  4. Print counts, active exceptions, and a review list of remaining unfixed HIGH/CRITICAL findings.

    python3 scripts/evaluate-image-scan.py --report r.json --image localhost/wpm-api:local --exceptions deploy/scan-exceptions.json [--kev kev.json]
    python3 scripts/evaluate-image-scan.py --self-test
"""
from __future__ import annotations

import argparse
import datetime as dt
import json
import sys
from pathlib import Path


# How far ahead an exception may expire: none is for good (WPM-D281).
MAX_EXCEPTION_DAYS = 100


def load_kev(path: Path) -> set[str]:
    """The known exploited vulnerabilities. A list that is missing or empty is a failure, not "none" (WPM-R333)."""
    if not path.is_file():
        raise ValueError(f"the CISA KEV list {path} is not there")
    data = json.loads(path.read_text(encoding="utf-8"))
    vulns = data.get("vulnerabilities") or []
    found = {v["cveID"] for v in vulns if isinstance(v, dict) and v.get("cveID")}
    if not found:
        raise ValueError(f"the CISA KEV list {path} names no vulnerability")
    return found


def image_kind(image: str) -> str:
    low = image.lower()
    if "wpm-ui" in low or "workforce-planning-management-ui" in low:
        return "ui"
    if "wpm-api" in low or "workforce-planning-management" in low:
        return "api"
    return "other"


def match_exception(
    vuln_id: str,
    pkg_name: str,
    kind: str,
    exceptions: list[dict],
    today: dt.date,
) -> dict | None:
    for ex in exceptions:
        if ex.get("id") != vuln_id or ex.get("package") != pkg_name:
            continue
        target_img = ex.get("image", "")
        if target_img not in (f"wpm-{kind}", kind):
            continue
        try:
            exp = dt.date.fromisoformat(ex["expires_on"])
        except (KeyError, ValueError, TypeError):
            continue
        if today <= exp <= today + dt.timedelta(days=MAX_EXCEPTION_DAYS):
            return ex
    return None


def is_fixable(finding: dict) -> bool:
    status = str(finding.get("Status") or "").lower()
    fixed_ver = str(finding.get("FixedVersion") or "").strip()
    return status == "fixed" or bool(fixed_ver)


def evaluate(
    report: dict,
    image: str,
    exceptions: list[dict],
    kev_ids: set[str] | None,
    today: dt.date,
) -> tuple[int, list[str], str]:
    """`kev_ids` is `None` when the list was not looked at, and the summary then says so."""
    kind = image_kind(image)
    results = report.get("Results") or []
    pkg_counts: dict[str, int] = {}
    for res in results:
        cls = res.get("Class") or res.get("Type") or "unknown"
        pkgs = res.get("Packages") or []
        rtype = res.get("Type") or ""
        pkg_counts[cls] = pkg_counts.get(cls, 0) + len(pkgs)
        if rtype == "rustbinary":
            pkg_counts["rust-binary"] = pkg_counts.get("rust-binary", 0) + len(pkgs)
        elif rtype == "node-pkg":
            pkg_counts["node-pkg"] = pkg_counts.get("node-pkg", 0) + len(pkgs)

    lines: list[str] = []
    # Coverage assertions
    total_pkgs = sum(len(r.get("Packages") or []) for r in results)
    if kind == "api":
        rust_pkgs = pkg_counts.get("rust-binary", 0)
        if rust_pkgs < 50:
            return (
                1,
                [f"coverage check FAILED for {image}: expected >= 50 cargo-auditable rust-binary packages, found {rust_pkgs}"],
                "coverage failed",
            )
        lines.append(f"coverage ok ({image}): rust-binary={rust_pkgs}, total={total_pkgs}")
    elif kind == "ui":
        os_pkgs = pkg_counts.get("os-pkgs", 0)
        node_pkgs = pkg_counts.get("node-pkg", 0)
        if os_pkgs == 0 or node_pkgs == 0:
            return (
                1,
                [f"coverage check FAILED for {image}: expected os-pkgs > 0 and node-pkg > 0, got os-pkgs={os_pkgs} node-pkg={node_pkgs}"],
                "coverage failed",
            )
        lines.append(f"coverage ok ({image}): os-pkgs={os_pkgs}, node-pkg={node_pkgs}, total={total_pkgs}")
    else:
        if total_pkgs == 0:
            return (1, [f"coverage check FAILED for {image}: scanner reported 0 packages"], "coverage failed")
        lines.append(f"coverage ok ({image}): total={total_pkgs}")

    counts = {"CRITICAL": [0, 0], "HIGH": [0, 0]}
    blocked: list[str] = []
    excepted: list[str] = []
    review: list[str] = []
    kev_hits = 0

    for res in results:
        target = res.get("Target") or ""
        for v in res.get("Vulnerabilities") or []:
            vid = str(v.get("VulnerabilityID") or "")
            pkg = str(v.get("PkgName") or "")
            sev = str(v.get("Severity") or "UNKNOWN").upper()
            fixable = is_fixable(v)
            in_kev = kev_ids is not None and vid in kev_ids
            if in_kev:
                kev_hits += 1
                blocked.append(f"BLOCKED (CISA KEV): {vid} ({sev}) in {pkg} ({target})")
                continue
            if sev in counts:
                counts[sev][0] += 1
                counts[sev][1] += int(fixable)
            if sev in ("HIGH", "CRITICAL") and fixable:
                ex = match_exception(vid, pkg, kind, exceptions, today)
                if ex is not None:
                    excepted.append(
                        f"EXCEPTED ({sev}, fixable): {vid} in {pkg} — owner: {ex['owner']}, expires: {ex['expires_on']}"
                    )
                else:
                    blocked.append(
                        f"BLOCKED ({sev}, fixable): {vid} in {pkg} ({v.get('InstalledVersion')} -> {v.get('FixedVersion')}, {target})"
                    )
            elif sev in ("HIGH", "CRITICAL"):
                review.append(f"REVIEW ({sev}, unfixed): {vid} in {pkg} ({target})")

    summary = (
        f"critical {counts['CRITICAL'][0]} ({counts['CRITICAL'][1]} fixable), "
        f"high {counts['HIGH'][0]} ({counts['HIGH'][1]} fixable), "
        f"kev {kev_hits if kev_ids is not None else 'not checked'}, excepted {len(excepted)}, blocked {len(blocked)}"
    )
    lines.extend(excepted)
    lines.extend(review)
    lines.extend(blocked)
    return (1 if blocked else 0), lines, summary


def self_test() -> int:
    today = dt.date(2026, 12, 25)
    pkgs = [{"Name": f"crate-{i}", "Version": "1.0.0"} for i in range(60)]
    ok_report = {"Results": [{"Target": "app/workforce-planning-management", "Class": "lang-pkgs", "Type": "rustbinary", "Packages": pkgs, "Vulnerabilities": []}]}
    rc, _, _ = evaluate(ok_report, "localhost/wpm-api:test", [], set(), today)
    assert rc == 0, "expected clean covered API report to pass"

    zero_report = {"Results": [{"Target": "app/workforce-planning-management", "Class": "lang-pkgs", "Type": "rustbinary", "Packages": [], "Vulnerabilities": []}]}
    rc, lines, _ = evaluate(zero_report, "localhost/wpm-api:test", [], set(), today)
    assert rc == 1 and "coverage check FAILED" in lines[0], "expected zero-pkg report to fail"

    fix_high = {"Results": [{"Target": "bin", "Class": "lang-pkgs", "Type": "rustbinary", "Packages": pkgs, "Vulnerabilities": [{"VulnerabilityID": "CVE-2026-0001", "PkgName": "foo", "Severity": "HIGH", "Status": "fixed", "FixedVersion": "1.0.1"}]}]}
    rc, lines, _ = evaluate(fix_high, "localhost/wpm-api:test", [], set(), today)
    assert rc == 1 and any("BLOCKED (HIGH, fixable)" in l for l in lines), "expected fixable HIGH to block"

    ex = [{"id": "CVE-2026-0001", "package": "foo", "image": "wpm-api", "reason": "r", "owner": "o", "mitigation": "m", "expires_on": "2027-01-01"}]
    rc, lines, _ = evaluate(fix_high, "localhost/wpm-api:test", ex, set(), today)
    assert rc == 0 and any("EXCEPTED" in l for l in lines), "expected valid exception to pass"

    rc, lines, _ = evaluate(fix_high, "localhost/wpm-api:test", ex, {"CVE-2026-0001"}, today)
    assert rc == 1 and any("CISA KEV" in l for l in lines), "expected KEV to block even with exception"

    # A list that is not there, or empty, stops the gate; a scan without one says so; no exception is for good.
    import tempfile

    with tempfile.TemporaryDirectory() as tmp:
        empty = Path(tmp) / "kev.json"
        empty.write_text('{"vulnerabilities": []}', encoding="utf-8")
        for unusable in (empty, Path(tmp) / "absent.json"):
            try:
                load_kev(unusable)
            except ValueError:
                continue
            raise AssertionError(f"{unusable.name} accepted as a KEV list")
    _, _, summary = evaluate(fix_high, "localhost/wpm-api:test", ex, None, today)
    assert "kev not checked" in summary, summary
    for change in ({"expires_on": "2099-01-01"}, {"image": "*"}):
        rc, _, _ = evaluate(fix_high, "localhost/wpm-api:test", [{**ex[0], **change}], set(), today)
        assert rc == 1, f"expected {change} not to except anything"

    print("self-test ok: coverage, fixable HIGH/CRITICAL, exception, and KEV gates all verified")
    return 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    ap = argparse.ArgumentParser()
    ap.add_argument("--report", required=True)
    ap.add_argument("--image", required=True)
    ap.add_argument("--exceptions", default=str(Path(__file__).resolve().parent.parent / "deploy" / "scan-exceptions.json"))
    known = ap.add_mutually_exclusive_group(required=True)
    known.add_argument("--kev", help="the CISA known exploited vulnerabilities list, as downloaded")
    known.add_argument("--kev-not-checked", action="store_true", help="an offline scan: the summary says so")
    args = ap.parse_args(argv)

    report = json.loads(Path(args.report).read_text(encoding="utf-8"))
    exc_data = json.loads(Path(args.exceptions).read_text(encoding="utf-8"))
    try:
        kev_ids = None if args.kev_not_checked else load_kev(Path(args.kev))
    except ValueError as error:
        print(f"gate not evaluated: {error}", file=sys.stderr)
        return 2
    rc, lines, summary = evaluate(report, args.image, exc_data.get("exceptions") or [], kev_ids, dt.date.today())
    print(f"Scan summary for `{args.image}`: {summary}.")
    for line in lines:
        print(line)
    return rc


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

#!/usr/bin/env python3
"""Check the container demo end to end through the interface (WPM-T752, part of WPM-T679).

    python3 scripts/demo-smoke.py [http://localhost:5173]

Against a running demo (`podman compose up --build -d --wait`, then `task seed` or `scripts/demo-data.py` so there is
someone to read), it signs in as the example address, reads through the interface's proxy, saves through it, and checks
that a save marked as coming from another site is refused. The save is the step that was broken and that no test ran:
every stubbed test passed while the real interface could not write to the real service.

It writes one announcement titled "Smoke check" to the demo's fictitious data. Standard library only. Exit 0 when every
step holds; otherwise 1, naming the step.
"""

from __future__ import annotations

import http.cookiejar
import json
import sys
import urllib.error
import urllib.parse
import urllib.request

DEMO_EMAIL = "example@example.com"
TIMEOUT_SECONDS = 30


class Step(Exception):
    """A step that did not hold."""


def main(argv: list[str]) -> int:
    base = (argv[1] if len(argv) > 1 else "http://localhost:5173").rstrip("/")
    jar = http.cookiejar.CookieJar()
    opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(jar))

    def call(method: str, path: str, *, headers: dict[str, str] | None = None, body: bytes | None = None):
        request = urllib.request.Request(base + path, data=body, method=method, headers=headers or {})
        try:
            with opener.open(request, timeout=TIMEOUT_SECONDS) as response:
                return response.status, response.read()
        except urllib.error.HTTPError as error:
            return error.code, error.read()
        except (urllib.error.URLError, OSError) as error:
            raise Step(f"{method} {path}: no answer from {base} ({error})") from error

    def expect(what: str, got: int, wanted: int, detail: bytes = b"") -> None:
        if got != wanted:
            raise Step(f"{what}: expected {wanted}, got {got} {detail[:300].decode('utf-8', 'replace')}")
        print(f"ok    {what}")

    try:
        status, _ = call("GET", "/robots.txt")
        expect("the interface answers", status, 200)

        # Sign in as the example address. The form post names its own origin, as a browser's does.
        form = urllib.parse.urlencode({"email": DEMO_EMAIL}).encode()
        status, page = call(
            "POST",
            "/en-001/signin",
            headers={"content-type": "application/x-www-form-urlencoded", "origin": base},
            body=form,
        )
        expect("sign-in as the example address", status, 200, page)
        if not any(cookie.value.startswith("demo:") or "demo" in cookie.value for cookie in jar):
            raise Step("sign-in set no demo session cookie: is WORKFORCE_PLANNING_MANAGEMENT_DEMO_API_URL set on the interface?")
        print("ok    a demo session cookie is set")

        status, raw = call("GET", "/api/proxy/workers?limit=5")
        expect("a read through the proxy", status, 200, raw)
        workers = json.loads(raw)
        if not isinstance(workers, list) or not workers:
            raise Step("the read returned no workers: seed the demo first (task seed, or scripts/demo-data.py)")
        organization = workers[0]["organization_ref"]

        announcement = json.dumps(
            {"organization_ref": organization, "title": "Smoke check", "body": "Written by scripts/demo-smoke.py."}
        ).encode()
        own = {"content-type": "application/json", "origin": base, "sec-fetch-site": "same-origin"}
        status, raw = call("POST", "/api/proxy/announcements", headers=own, body=announcement)
        expect("a save through the proxy", status, 200, raw)
        saved = json.loads(raw)
        if not saved.get("pid"):
            raise Step(f"the save returned no pid: {raw[:300]!r}")

        status, raw = call("GET", f"/api/proxy/announcements?organization={urllib.parse.quote(organization)}")
        expect("the saved announcement can be read back", status, 200, raw)
        if saved["pid"] not in raw.decode("utf-8", "replace"):
            raise Step("the saved announcement is not in the list read back")
        print("ok    it is in the list")

        other = {"content-type": "application/json", "origin": "https://elsewhere.example", "sec-fetch-site": "cross-site"}
        status, raw = call("POST", "/api/proxy/announcements", headers=other, body=announcement)
        expect("a save from another site is refused", status, 403, raw)
    except Step as failed:
        print(f"FAIL  {failed}", file=sys.stderr)
        return 1
    print("The demo reads and saves through the interface.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))

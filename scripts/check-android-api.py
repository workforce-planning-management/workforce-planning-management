#!/usr/bin/env python3
"""Fail when the Android app's core calls something the oldest supported Android does not have (WPM-T792).

Android's lint reports newer calls in `app` but says nothing about `core`, which is a plain JVM module: tried 2026-12-24
with AGP 9.5.1, the lint plugin on `core` and `checkDependencies`. So this reads the built APK, after library desugaring has
replaced what it can (`java.time`, `java.util.Base64`), and looks each platform call up in the SDK's table of API levels.

    scripts/check-android-api.py [APK]    # after ./gradlew :app:assembleDebug; needs ANDROID_HOME

It does not cover calls made by libraries, or by reflection.
"""

import os
import re
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path

APP = Path(__file__).resolve().parent.parent / "workforce-planning-management-mobile-app-with-kotlin"
CORE = "Lio/github/workforceplanningmanagement/mobile/core/"
CLASS = re.compile(r"^\s+Class descriptor\s+: '([^']+)'")
CALL = re.compile(r"\b(?:invoke-\S+|[si](?:get|put)\S*) .*?(L(?:java|javax|android|org/json|org/xml)/[^;]*);\.([^:]+):(\S+)")
NEW = re.compile(r"\b(?:new-instance|check-cast|instance-of|const-class) .*?(L(?:java|javax|android)/[^;]*);")


def number(name):
    return [int(part) for part in re.findall(r"\d+", name)]


def newest(folder, wanted):
    found = [p for p in folder.glob("*") if (p / wanted).exists()]
    if not found:
        sys.exit(f"no {wanted} under {folder}")
    return max(found, key=lambda p: number(p.name)) / wanted


def level(text):
    """An API level from the table: "33", or "36.1" for a minor one."""
    return tuple(number(text))


def load(table):
    classes = {}
    for c in ET.parse(table).getroot().iter("class"):
        since = level(c.get("since", "1"))
        members = {m.get("name"): level(m.get("since")) if m.get("since") else since for m in c if m.tag in ("method", "field")}
        parents = [p.get("name") for p in c if p.tag in ("extends", "implements")]
        classes[c.get("name")] = (since, members, parents)
    return classes


def since(classes, owner, member):
    """The level `member` arrived in, looking through what `owner` extends; None when the table does not have it."""
    if owner not in classes:
        return None
    first, members, parents = classes[owner]
    if member is None:
        return first
    if member in members:
        return max(first, members[member])
    inherited = [s for s in (since(classes, p, member) for p in parents) if s]
    return max(first, min(inherited)) if inherited else None


def main():
    apk = Path(sys.argv[1]) if len(sys.argv) > 1 else APP / "app/build/outputs/apk/debug/app-debug.apk"
    sdk = Path(os.environ.get("ANDROID_HOME") or os.environ.get("ANDROID_SDK_ROOT") or "")
    if not apk.is_file() or not (sdk / "platforms").is_dir():
        sys.exit(f"need a built APK ({apk}) and ANDROID_HOME ({sdk})")
    minimum = re.search(r"minSdk = (\d+)", (APP / "app/build.gradle.kts").read_text(encoding="utf-8"))
    oldest = (int(minimum.group(1)),)
    classes = load(newest(sdk / "platforms", "data/api-versions.xml"))
    dexdump = newest(sdk / "build-tools", "dexdump")
    problems, unknown, seen, calls = set(), set(), set(), 0
    with tempfile.TemporaryDirectory() as folder, zipfile.ZipFile(apk) as z:
        for name in (n for n in z.namelist() if re.fullmatch(r"classes\d*\.dex", n)):
            dump = subprocess.run([dexdump, "-d", z.extract(name, folder)], capture_output=True, text=True, errors="replace", check=True)
            inside = None
            for line in dump.stdout.splitlines():
                if m := CLASS.match(line):
                    inside = m.group(1) if m.group(1).startswith(CORE) else None
                    seen.update([inside] if inside else [])
                elif inside and (m := CALL.search(line)):
                    owner, member, kind = m.group(1)[1:], m.group(2), m.group(3)
                    name_in_table = member + kind if kind.startswith("(") else member
                    calls += 1
                    found = since(classes, owner, name_in_table)
                    where = f"{inside[len(CORE):-1]}: {owner}.{name_in_table}"
                    if found is None:
                        unknown.add(where)
                    elif found > oldest:
                        problems.add(f"{where} needs API level {'.'.join(map(str, found))}")
                elif inside and (m := NEW.search(line)):
                    found = since(classes, m.group(1)[1:], None)
                    if found and found > oldest:
                        problems.add(f"{inside[len(CORE):-1]}: {m.group(1)[1:]} needs API level {'.'.join(map(str, found))}")
    if not seen or not calls:
        sys.exit("found no core class, or no call, in the APK: the check read nothing")
    for line in sorted(unknown):
        print(f"not in the table of API levels: {line}")
    for line in sorted(problems):
        print(line)
    print(f"{len(problems)} call(s) newer than API level {oldest[0]}, {len(unknown)} not in the table, in {calls} calls of {len(seen)} core classes")
    return 1 if problems or unknown else 0


if __name__ == "__main__":
    sys.exit(main())

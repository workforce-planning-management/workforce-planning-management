// @vitest-environment node
// The reader's calendar (WPM-T378, WPM-D149): today in the reader's time zone, and the week's first day and weekend
// from CLDR for the reader's region, with a fallback table that agrees with the runtime's CLDR data.

import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import { describe, expect, it } from "vitest";

import {
  calendarLocale,
  FALLBACK_REGIONS,
  isoDateIn,
  readerRegion,
  todayIso,
  utcDateIso,
  weekInfo,
} from "../../src/lib/reader-calendar";

describe("today is the reader's date, not the UTC date", () => {
  it("is a day ahead of UTC in Kiritimati (UTC+14) and a day behind in Pago Pago (UTC-11)", () => {
    const noonUtc = new Date("2026-10-14T12:00:00Z");
    expect(todayIso("UTC", noonUtc)).toBe("2026-10-14");
    expect(todayIso("Pacific/Kiritimati", noonUtc)).toBe("2026-10-15");
    const earlyUtc = new Date("2026-10-14T05:00:00Z");
    expect(todayIso("Pacific/Pago_Pago", earlyUtc)).toBe("2026-10-13");
    // Near midnight in India, the UTC date is still yesterday.
    expect(todayIso("Asia/Kolkata", new Date("2026-12-31T19:00:00Z"))).toBe(
      "2027-01-01",
    );
  });

  it("places an instant on its day in a zone, in ASCII digits and the Gregorian calendar", () => {
    const at = new Date("2026-10-30T22:30:00Z");
    expect(isoDateIn(at, "Europe/London")).toBe("2026-10-30");
    expect(isoDateIn(at, "Asia/Tokyo")).toBe("2026-10-31");
    expect(isoDateIn(at, "America/Los_Angeles")).toBe("2026-10-30");
    expect(isoDateIn(at, "Not/AZone")).toMatch(/^\d{4}-\d{2}-\d{2}$/);
  });

  it("uses the runtime's zone when none is given", () => {
    expect(todayIso()).toMatch(/^\d{4}-\d{2}-\d{2}$/);
  });
});

describe("the reader's region", () => {
  it("is the page locale's country, else the browser's first country, else none", () => {
    expect(readerRegion("en-us", ["en-GB"])).toBe("US");
    expect(readerRegion("ar-001", ["ar-EG", "en-US"])).toBe("EG");
    expect(readerRegion("ar-001", ["ar", "fr-FR"])).toBe("FR");
    expect(readerRegion("ar-001", ["ar", "en"])).toBeNull();
    expect(readerRegion("ar-001")).toBeNull();
  });
});

describe("week start and weekend from CLDR", () => {
  it("a world locale is Monday-first with a Saturday–Sunday weekend (CLDR's 001), Arabic included", () => {
    for (const loc of ["en-001", "ar-001", "ur-001", "hi-001", "zh-001"]) {
      const w = weekInfo(loc);
      expect([w.firstDay, w.weekend], loc).toEqual([1, [6, 0]]);
      expect(w.region).toBeNull();
    }
  });

  it("a Saturday week start and a Friday–Saturday weekend for a reader in Egypt on ar-001", () => {
    const w = weekInfo("ar-001", ["ar-EG"]);
    expect(w).toMatchObject({ firstDay: 6, weekend: [5, 6], region: "EG" });
    expect(calendarLocale("ar-001", w)).toBe("ar-001-u-fw-sat");
  });

  it("a Sunday week start and a Friday–Saturday weekend in Saudi Arabia; Sunday-first in the US", () => {
    expect(weekInfo("ar-001", ["ar-SA"])).toMatchObject({
      firstDay: 0,
      weekend: [5, 6],
    });
    expect(weekInfo("en-us")).toMatchObject({ firstDay: 0, weekend: [6, 0] });
    expect(calendarLocale("en-us", weekInfo("en-us"))).toBe("en-US-u-fw-sun");
  });

  it("a Thursday–Friday weekend in Afghanistan, Friday only in Iran, Sunday only in India", () => {
    expect(weekInfo("ur-001", ["ps-AF"]).weekend).toEqual([4, 5]);
    expect(weekInfo("en-001", ["fa-IR"]).weekend).toEqual([5]);
    expect(weekInfo("hi-001", ["hi-IN"])).toMatchObject({
      firstDay: 0,
      weekend: [0],
    });
  });

  it("the fallback table gives the same week as the runtime's CLDR data for every region it names, and for others", () => {
    const differ: string[] = [];
    for (const region of [
      ...FALLBACK_REGIONS,
      "GB",
      "DE",
      "FR",
      "AE",
      "TR",
      "NG",
      "BR",
      "CN",
    ]) {
      const tag = `en-${region.toLowerCase()}`;
      const intl = weekInfo(tag);
      const table = weekInfo(tag, [], { intl: false });
      expect(intl.source).toBe("intl");
      expect(table.source).toBe("table");
      if (
        intl.firstDay !== table.firstDay ||
        intl.weekend.join() !== table.weekend.join()
      )
        differ.push(
          `${region}: intl ${intl.firstDay}/${intl.weekend} table ${table.firstDay}/${table.weekend}`,
        );
    }
    expect(differ, differ.join("\n")).toEqual([]);
    expect(weekInfo("ar-001", [], { intl: false })).toMatchObject({
      firstDay: 1,
      weekend: [6, 0],
    });
  });
});

describe("no page takes today as the UTC date", () => {
  it("finds no `new Date().toISOString().slice(0, 10)` in src/", () => {
    const here = join(__dirname, "..", "..");
    const walk = (dir: string): string[] =>
      readdirSync(dir).flatMap((name) => {
        const path = join(dir, name);
        return statSync(path).isDirectory()
          ? walk(path)
          : /\.(svelte|ts)$/.test(path)
            ? [path]
            : [];
      });
    const offenders = walk(join(here, "src"))
      .filter((f) =>
        /new Date\(\)\.toISOString\(\)\.slice\(0, 10\)/.test(
          readFileSync(f, "utf8"),
        ),
      )
      .map((f) => relative(here, f));
    expect(offenders).toEqual([]);
  });
});

describe('the UTC date a service is sent for "from now" (WPM-T710)', () => {
  const before = new Date("2026-12-10T23:59:59.999Z");
  const after = new Date("2026-12-11T00:00:00.000Z");

  it("changes at UTC midnight, to the millisecond", () => {
    expect(utcDateIso(before)).toBe("2026-12-10");
    expect(utcDateIso(after)).toBe("2026-12-11");
    expect(utcDateIso(new Date("2026-12-10T00:00:00Z"))).toBe("2026-12-10");
  });

  it("is not the reader's date: at +13:00 the reader is a day ahead, at -10:00 a day behind", () => {
    // 23:30 UTC on the 10th: 12:30 on the 11th in Tongatapu (+13:00). A shift under way now started on the UTC 10th.
    const lateUtc = new Date("2026-12-10T23:30:00Z");
    expect(todayIso("Pacific/Tongatapu", lateUtc)).toBe("2026-12-11");
    expect(utcDateIso(lateUtc)).toBe("2026-12-10");
    // 00:30 UTC on the 11th: 14:30 on the 10th in Honolulu (-10:00).
    const earlyUtc = new Date("2026-12-11T00:30:00Z");
    expect(todayIso("Pacific/Honolulu", earlyUtc)).toBe("2026-12-10");
    expect(utcDateIso(earlyUtc)).toBe("2026-12-11");
  });

  it("does not depend on the zone the code runs in", () => {
    const zone = process.env.TZ;
    try {
      for (const tz of ["Pacific/Tongatapu", "Pacific/Honolulu", "UTC"]) {
        process.env.TZ = tz;
        expect(utcDateIso(before), tz).toBe("2026-12-10");
        expect(utcDateIso(after), tz).toBe("2026-12-11");
      }
    } finally {
      if (zone === undefined) delete process.env.TZ;
      else process.env.TZ = zone;
    }
  });
});

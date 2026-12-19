// @vitest-environment node
// The theme picker offers exactly the installed Lily themes (WPM-R247, WPM-T757).
import { readdirSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { THEMES, THEME_LABELS } from "../../src/lib/themes";

const installed = readdirSync("node_modules/@lilydesignsystem/themes/dist")
  .filter((name) => name.endsWith(".css"))
  .map((name) => name.replace(/\.css$/, ""));

describe("the themes the picker offers", () => {
  it("are the installed stylesheets, each once", () => {
    expect([...THEMES].sort()).toEqual([...installed].sort());
  });

  it("include both NHS Wales DHCW themes (their names are checked in the browser)", () => {
    const dhcw =
      "united-kingdom-national-health-service-wales-dhcw-design-system";
    expect(THEMES).toContain(dhcw);
    expect(THEMES).toContain(`${dhcw}-dark`);
  });

  it("end with every United Kingdom and United States theme, and only those", () => {
    const national = (slug: string) => /^united-(kingdom|states)-/.test(slug);
    const first = THEMES.findIndex(national);
    expect(THEMES.slice(first).every(national)).toBe(true);
    expect(THEMES.slice(0, first)).toEqual(THEMES.slice(0, first).sort());
  });

  it("name only themes that are offered", () => {
    for (const slug of Object.keys(THEME_LABELS))
      expect(THEMES).toContain(slug);
  });
});

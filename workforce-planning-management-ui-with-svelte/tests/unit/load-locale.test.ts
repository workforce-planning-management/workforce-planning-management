// One language is fetched when it is needed (WPM-R328, WPM-D273). This file fetches as it goes, so it must not load them all first.

import { describe, expect, it } from "vitest";

import { reroute } from "../../src/hooks";
import { loadLocale, translate } from "../../src/lib/i18n.svelte";

describe("loadLocale", () => {
  it("falls back to English until the language has arrived", async () => {
    expect(translate("nav.workers", "de-001")).toBe("Workers");
    await loadLocale("de-001");
    expect(translate("nav.workers", "de-001")).toBe("Arbeitskräfte");
    // Only that one was fetched.
    expect(translate("nav.workers", "fr-001")).toBe("Workers");
  });

  it("brings the language with a regional locale", async () => {
    await loadLocale("es-es");
    expect(translate("nav.workers", "es-001")).not.toBe("Workers");
    expect(translate("nav.workers", "es-es")).toBe(
      translate("nav.workers", "es-001"),
    );
  });
});

describe("the router", () => {
  it("has the page's language before it says which page it is", async () => {
    const url = new URL("http://ui.test/cy-001/workers");
    expect(translate("nav.workers", "cy-001")).toBe("Workers");
    expect(await reroute({ url, fetch })).toBe("/workers");
    expect(translate("nav.workers", "cy-001")).not.toBe("Workers");
  });

  it("leaves an address with no locale as it is", async () => {
    const url = new URL("http://ui.test/workers");
    expect(await reroute({ url, fetch })).toBeUndefined();
  });
});

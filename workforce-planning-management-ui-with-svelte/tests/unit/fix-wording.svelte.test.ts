// Wording added by the audit fixes: why a scenario lever did not act (WPM-R337, WPM-T930), and the question a sign-in link
// asks in a browser that did not begin it (WPM-R299, WPM-D314).
import { render, screen } from "@testing-library/svelte";
import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";

import { i18n, loadLocale, t, tf } from "../../src/lib/i18n.svelte";
import { appliedLever } from "../../src/lib/scenario-levers";
import Verify from "../../src/routes/verify/+page.svelte";
import VerifySso from "../../src/routes/verify/sso/+page.svelte";
import { actions } from "../../src/routes/verify/sso/+page.server";

// Each reason the service gives (`describe_levers`) and the catalogue entry that says it.
const WHY = [
  ["the plan has no budget", "noBudget"],
  ["no demand line has a unit cost", "noUnitCost"],
  ["it starts after the month hires are approved", "startsLate"],
  ["the plan has no demand line", "noLines"],
  ["it matches no demand line", "matchesNone"],
  ["demand lines name no skill pool", "noPool"],
  ["it matches no demand line in its months", "matchesNoneThen"],
  ["no demand line takes it", "notTaken"],
  ["no demand line serves a listed objective", "noObjective"],
] as const;

describe("why a lever did not act", () => {
  // Welsh, so that the service's English passed straight through could not look like a catalogue entry.
  beforeAll(async () => {
    await loadLocale("cy-001");
    i18n.set("cy-001");
  });
  afterAll(() => i18n.set("en-001"));

  it.each(WHY)("has its own words for: %s", (why, key) => {
    expect(appliedLever(`some_lever (not applied: ${why})`)).toBe(
      tf("plan.versions.notAppliedWhy", {
        lever: "some_lever",
        why: t(`plan.versions.why.${key}`),
      }),
    );
    expect(t(`plan.versions.why.${key}`)).not.toBe(why);
  });

  it("shows a reason it does not know as it is", () => {
    expect(appliedLever("x (not applied: a new reason)")).toContain(
      "a new reason",
    );
  });
});

describe("a sign-in link opened in another browser", () => {
  it.each([
    ["magic link", Verify],
    ["single sign-on", VerifySso],
  ])("asks before signing in (%s)", (_name, page) => {
    const { container } = render(page, {
      props: { data: { confirm: true } as never },
    });
    expect(screen.getByRole("button").closest("form")?.method).toBe("post");
    expect(container.querySelector("a[href$='/signin']")).toBeNull();
  });

  it("spends nothing when the answer carries no code", async () => {
    const fetch = vi.fn();
    const answer = await actions.default!({
      url: new URL("http://localhost/verify/sso"),
      fetch,
      cookies: {},
    } as never);
    expect(answer).toEqual({ error: "missingToken" });
    expect(fetch).not.toHaveBeenCalled();
  });
});

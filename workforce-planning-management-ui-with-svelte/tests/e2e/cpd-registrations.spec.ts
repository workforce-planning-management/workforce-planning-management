// Professional registrations on the CPD page (WPM-T713): the status is an expiry status from the two recorded dates,
// said under the heading, and a registration that has not started yet reads "Not started": not a warning, and not in
// force. The API is stubbed per test; an unstubbed /api/proxy call 404s loudly.

import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import { WORKER, signIn, useTheme } from "./support";

test("a registration that has not started says so, and the list says what its status rests on", async ({
  page,
}) => {
  await signIn(page);
  await page.route("**/api/proxy/**", (route) =>
    route.fulfill({ status: 404, body: "unstubbed: " + route.request().url() }),
  );
  const json = (pattern: string, body: unknown) =>
    page.route(pattern, (route) => route.fulfill({ json: body }));
  await json("**/api/proxy/workers?*", [WORKER]);
  await json("**/api/proxy/skills", []);
  await json("**/api/proxy/cpd/overview", {
    derivation: "",
    headcount: 1,
    requirements: [],
    registrations: { expiring: 1, expired: 0 },
  });
  await json("**/api/proxy/cpd-requirements", []);
  await json(`**/api/proxy/workers/${WORKER.pid}/cpd-progress`, {
    derivation: "",
    worker_pid: WORKER.pid,
    requirements: [],
    registrations: [
      {
        body: "Nursing council",
        expires_on: "2029-03-31",
        status: "not_started",
      },
      {
        body: "Health professions council",
        expires_on: "2028-01-31",
        status: "valid",
      },
      {
        body: "Pharmacy council",
        expires_on: "2026-12-31",
        status: "expiring",
      },
    ],
  });
  await json(`**/api/proxy/workers/${WORKER.pid}/cpd-entries`, []);
  await json("**/api/proxy/calendar**", { events: [] });

  await page.goto("/en-001/cpd");
  await page.getByTestId("cpd-worker").selectOption(WORKER.pid);

  await expect(page.getByTestId("cpd-registrations-basis")).toHaveText(
    "The status comes from the recorded start and expiry dates. It is not a check against the regulator's register.",
  );
  const list = page.getByTestId("cpd-registration-list");
  const pending = list
    .getByRole("listitem")
    .filter({ hasText: "Nursing council" });
  const chip = pending.locator(".chip");
  // The catalogue's words, not the service's token.
  await expect(chip).toHaveText("Not started");
  await expect(chip).toHaveAttribute("data-status", "not_started");
  // Not a warning, and drawn apart from one that is in force.
  await expect(chip).not.toHaveClass(/\bwarn\b/);
  await expect(chip).toHaveCSS("border-top-style", "dashed");
  const valid = list
    .getByRole("listitem")
    .filter({ hasText: "Health professions council" })
    .locator(".chip");
  await expect(valid).toHaveCSS("border-top-style", "solid");
  await expect(valid).not.toHaveClass(/\bwarn\b/);
  await expect(
    list
      .getByRole("listitem")
      .filter({ hasText: "Pharmacy council" })
      .locator(".chip"),
  ).toHaveClass(/\bwarn\b/);

  // The whole page, calendar included, in the app's real light and dark themes.
  for (const theme of ["light", "dark"] as const) {
    await useTheme(page, theme);
    await page.getByTestId("cpd-worker").selectOption(WORKER.pid);
    await expect(list).toBeVisible();
    await expect(page.locator("td[data-outside-period]").first()).toBeVisible();
    const result = await new AxeBuilder({ page })
      .withTags(["wcag2a", "wcag2aa"])
      .analyze();
    expect(
      result.violations.map((v) => `${v.id}: ${v.nodes[0]?.target.join(" ")}`),
      `axe (${theme})`,
    ).toEqual([]);
    await page.getByTestId("cpd-registrations-basis").scrollIntoViewIfNeeded();
    await page.screenshot({
      path: `test-results/cpd-registrations-${theme}.png`,
    });
  }

  await page.goto("/de-001/cpd");
  await page.getByTestId("cpd-worker").selectOption(WORKER.pid);
  await expect(page.getByTestId("cpd-registrations-basis")).toContainText(
    "keine Prüfung gegen das Register",
  );
});

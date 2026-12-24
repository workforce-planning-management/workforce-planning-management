// Wellbeing and privacy. The API is stubbed per test; an unstubbed /api/proxy call 404s loudly.

import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";
import { settled, stubSignedIn, useTheme } from "./support";

test.describe("Wellbeing and privacy", () => {
  test.beforeEach(async ({ page }) => {
    await stubSignedIn(page);
  });

  test("wellbeing area renders rules and aggregate-only uptake", async ({
    page,
  }) => {
    await page.route("**/api/proxy/wellbeing-entitlements", (route) =>
      route.fulfill({
        json: [
          {
            pid: "w1",
            name: "Seasonal flu vaccination",
            kind: "health",
            benefit_plan_pid: null,
            description: "Free NHS flu jab for frontline staff.",
            info_url: null,
            min_age: null,
            max_age: null,
            departments: ["engineering"],
            job_titles: [],
            doses: 2,
            active_from: null,
            active_until: null,
          },
          {
            pid: "w2",
            name: "Cycle-to-work scheme",
            kind: "benefit",
            benefit_plan_pid: "bp1",
            description: "Save on a bike through salary sacrifice.",
            info_url: null,
            min_age: null,
            max_age: null,
            departments: [],
            job_titles: [],
            doses: 1,
            active_from: null,
            active_until: null,
          },
        ],
      }),
    );
    await page.route("**/api/proxy/wellbeing/uptake", (route) =>
      route.fulfill({
        json: {
          as_of: "2026-07-24T00:00:00Z",
          derivation:
            "uptake = (booked + done) / all acknowledgements; counts only",
          entitlements: [
            {
              entitlement_pid: "w1",
              name: "Seasonal flu vaccination",
              kind: "health",
              by_response: { booked: 3, done: 1, declined: 1, dismissed: 0 },
              uptake_rate: { numerator: 4, denominator: 5, value: 0.8 },
              enrolment_conversion: null,
            },
            {
              entitlement_pid: "w2",
              name: "Cycle-to-work scheme",
              kind: "benefit",
              by_response: { booked: 0, done: 2, declined: 0, dismissed: 2 },
              uptake_rate: { numerator: 2, denominator: 4, value: 0.5 },
              enrolment_conversion: {
                numerator: 2,
                denominator: 4,
                value: 0.5,
              },
            },
          ],
        },
      }),
    );
    await page.route("**/api/proxy/pulse-surveys", (route) =>
      route.fulfill({
        json: [
          {
            pid: "s1",
            name: "July pulse",
            question: "How are you doing this week?",
            active_from: null,
            active_until: null,
            open: true,
          },
        ],
      }),
    );
    await page.route("**/api/proxy/pulse-surveys/s1/results", (route) =>
      route.fulfill({
        json: {
          as_of: "2026-07-25T00:00:00Z",
          survey: {
            pid: "s1",
            name: "July pulse",
            question: "How are you doing this week?",
          },
          overall: {
            suppressed: false,
            count: 6,
            distribution: [1, 1, 1, 1, 2],
            mean: 3.5,
          },
          departments: [
            {
              department: "engineering",
              suppressed: false,
              count: 5,
              distribution: [1, 1, 1, 1, 1],
              mean: 3.0,
            },
            { department: "finance", suppressed: true },
          ],
          derivation:
            "anonymous by construction; cells under 5 responses are suppressed",
        },
      }),
    );
    await page.goto("/wellbeing");
    await expect(
      page.getByTestId("wellbeing-rules").getByText("Seasonal flu vaccination"),
    ).toBeVisible();
    await expect(
      page.getByTestId("wellbeing-rules").getByText("engineering"),
    ).toBeVisible();
    await expect(
      page.getByTestId("wellbeing-rules").getByText("Cycle-to-work scheme"),
    ).toBeVisible();
    await expect(
      page.getByTestId("wellbeing-rules").getByText("Benefit"),
    ).toBeVisible();
    await expect(
      page.getByTestId("wellbeing-uptake").getByText("80% (4/5)"),
    ).toBeVisible();
    await expect(
      page.getByTestId("wellbeing-uptake").getByText(/Enrolled after prompt/),
    ).toBeVisible();
    await expect(
      page
        .getByTestId("wellbeing-uptake")
        .getByText(/50% \(2\/4\)/)
        .first(),
    ).toBeVisible();
    await expect(page.getByTestId("pulse-overall")).toContainText("3.5");
    await expect(
      page.getByTestId("pulse-results").getByText("Hidden below 5 responses"),
    ).toBeVisible();
  });

  test("privacy area renders the retention report and runs the sweep", async ({
    page,
  }) => {
    await page.route("**/api/proxy/retention", (route) =>
      route.fulfill({
        json: {
          as_of: "2026-07-25T00:00:00Z",
          horizon_days: 365,
          soft_deleted_past_horizon: { workers: 2, time_entries: 14 },
          expired_consent_candidates: 3,
          derivation:
            "soft-deleted rows older than the horizon are hard-deleted by the sweep",
        },
      }),
    );
    await page.route("**/api/proxy/retention/sweep", (route) =>
      route.fulfill({
        json: {
          horizon_days: 365,
          deleted: { workers: 2, time_entries: 14 },
          rows_deleted: 16,
          candidates_scrubbed: 3,
        },
      }),
    );
    await page.goto("/privacy");
    const report = page.getByTestId("retention-report");
    await expect(report.getByText("365")).toBeVisible();
    await expect(report.getByText("time_entries")).toBeVisible();
    // Deleting for good is asked about first, and "no" deletes nothing (WPM-T822).
    page.once("dialog", (dialog) => void dialog.dismiss());
    await page.getByTestId("run-sweep").click();
    await expect(page.getByTestId("sweep-result")).toHaveCount(0);
    page.once("dialog", (dialog) => void dialog.accept());
    await page.getByTestId("run-sweep").click();
    await expect(page.getByTestId("sweep-result")).toContainText(
      "16 rows deleted",
    );
  });
});

test.describe("pulse results read survey by survey (WPM-T722)", () => {
  const survey = (n: number) => ({
    pid: `s${n}`,
    name: `Pulse ${n}`,
    question: "How are you doing this week?",
    active_from: null,
    active_until: null,
    open: true,
  });
  const results = (n: number) => ({
    as_of: "2026-07-25T00:00:00Z",
    survey: {
      pid: `s${n}`,
      name: `Pulse ${n}`,
      question: "How are you doing this week?",
    },
    overall: {
      suppressed: false,
      count: 6,
      distribution: [1, 1, 1, 1, 2],
      mean: 3.5,
    },
    departments: [],
    derivation: "Counts are responses.",
  });
  const axeOf = async (page: Page) =>
    (
      await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa"]).analyze()
    ).violations.map((v) => `${v.id}: ${v.nodes[0]?.target.join(" ")}`);

  async function stub(page: Page, fails: (n: number) => boolean) {
    await stubSignedIn(page);
    await page.route("**/api/proxy/wellbeing-entitlements", (route) =>
      route.fulfill({ json: [] }),
    );
    await page.route("**/api/proxy/wellbeing/uptake", (route) =>
      route.fulfill({ json: { derivation: "Counts only.", entitlements: [] } }),
    );
    await page.route("**/api/proxy/pulse-surveys", (route) =>
      route.fulfill({ json: [survey(1), survey(2), survey(3)] }),
    );
    await page.route("**/api/proxy/pulse-surveys/*/results", (route) => {
      const n = Number(
        route
          .request()
          .url()
          .match(/s(\d)\/results$/)?.[1],
      );
      return fails(n)
        ? route.fulfill({ status: 500, json: { description: "boom" } })
        : route.fulfill({ json: results(n) });
    });
  }

  test("a survey whose results could not be read keeps its place and says so", async ({
    page,
  }) => {
    await stub(page, (n) => n === 2);
    await page.goto("/wellbeing");
    const panels = page.getByTestId("pulse-results");
    await expect(panels).toHaveCount(3);
    await expect(panels.nth(0).getByTestId("pulse-overall")).toContainText(
      "3.5",
    );
    await expect(panels.nth(2).getByTestId("pulse-overall")).toContainText(
      "3.5",
    );
    const failed = panels.nth(1);
    await expect(failed).toContainText("Pulse 2");
    await expect(failed.getByTestId("pulse-not-read")).toHaveText(
      "The results of this survey could not be read.",
    );
    // No figure is drawn for it: not a mean, not a count, not "too few responses".
    await expect(failed.getByTestId("pulse-overall")).toHaveCount(0);
    await expect(page.getByTestId("pulse-error")).toHaveCount(0);
    await expect(page.getByTestId("error")).toHaveCount(0);

    for (const theme of ["light", "dark"] as const) {
      await useTheme(page, theme);
      await expect(page.getByTestId("pulse-not-read")).toBeVisible();
      await settled(page);
      expect(await axeOf(page), `axe (${theme})`).toEqual([]);
      await page.getByTestId("pulse-not-read").scrollIntoViewIfNeeded();
      await page.screenshot({
        path: `test-results/pulse-not-read-${theme}.png`,
      });
    }

    await page.goto("/de-001/wellbeing");
    await expect(page.getByTestId("pulse-not-read")).toHaveText(
      "Die Ergebnisse dieser Umfrage konnten nicht gelesen werden.",
    );
  });

  test("when every survey's results fail, the section stays and says so once", async ({
    page,
  }) => {
    await stub(page, () => true);
    await page.goto("/wellbeing");
    await expect(page.getByTestId("pulse-error")).toHaveText(
      "The survey results could not be read.",
    );
    // The surveys are still named; none carries a figure or a second error line.
    await expect(page.getByTestId("pulse-results")).toHaveCount(3);
    await expect(page.getByTestId("pulse-overall")).toHaveCount(0);
    await expect(page.getByTestId("pulse-not-read")).toHaveCount(0);
    for (const theme of ["light", "dark"] as const) {
      await useTheme(page, theme);
      await expect(page.getByTestId("pulse-error")).toBeVisible();
      await settled(page);
      expect(await axeOf(page), `axe (${theme})`).toEqual([]);
    }
  });
});

test.describe("one read for every survey's results (WPM-T722)", () => {
  const survey = (n: number) => ({
    pid: `s${n}`,
    name: `Pulse ${n}`,
    question: "How are you doing this week?",
    active_from: null,
    active_until: null,
    open: true,
  });
  const results = (n: number) => ({
    as_of: "2026-07-25T00:00:00Z",
    survey: {
      pid: `s${n}`,
      name: `Pulse ${n}`,
      question: "How are you doing this week?",
    },
    overall: {
      suppressed: false,
      count: 6,
      distribution: [1, 1, 1, 1, 2],
      mean: 3.5,
    },
    departments: [],
    derivation: "Counts are responses.",
  });
  const axeOf = async (page: Page) =>
    (
      await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa"]).analyze()
    ).violations.map((v) => `${v.id}: ${v.nodes[0]?.target.join(" ")}`);

  async function stub(page: Page, many: number) {
    await stubSignedIn(page);
    await page.route("**/api/proxy/wellbeing-entitlements", (route) =>
      route.fulfill({ json: [] }),
    );
    await page.route("**/api/proxy/wellbeing/uptake", (route) =>
      route.fulfill({ json: { derivation: "Counts only.", entitlements: [] } }),
    );
    await page.route("**/api/proxy/pulse-surveys", (route) =>
      route.fulfill({
        json: Array.from({ length: many }, (_, i) => survey(i + 1)),
      }),
    );
    const calls = { batch: 0, single: 0 };
    page.on("request", (request) => {
      const path = new URL(request.url()).pathname;
      if (path.endsWith("/api/proxy/pulse-surveys/results")) calls.batch += 1;
      else if (/\/pulse-surveys\/[^/]+\/results$/.test(path)) calls.single += 1;
    });
    return calls;
  }

  for (const many of [3, 9])
    test(`${many} surveys are one results read, and one the answer leaves out is not known`, async ({
      page,
    }) => {
      const calls = await stub(page, many);
      // Every survey but the second is in the answer, in another order than the list's.
      await page.route("**/api/proxy/pulse-surveys/results", (route) =>
        route.fulfill({
          json: Array.from({ length: many }, (_, i) => results(i + 1))
            .filter((r) => r.survey.pid !== "s2")
            .reverse(),
        }),
      );
      await page.goto("/wellbeing");
      const panels = page.getByTestId("pulse-results");
      await expect(panels).toHaveCount(many);
      await expect(page.getByTestId("pulse-overall")).toHaveCount(many - 1);
      await expect(panels.nth(0)).toContainText("Pulse 1");
      await expect(panels.nth(0).getByTestId("pulse-overall")).toContainText(
        "3.5",
      );
      // Left out of the answer: it could not be read. Not "too few responses", not a zero, not gone.
      await expect(panels.nth(1)).toContainText("Pulse 2");
      await expect(panels.nth(1).getByTestId("pulse-not-read")).toHaveText(
        "The results of this survey could not be read.",
      );
      await expect(panels.nth(1).getByTestId("pulse-overall")).toHaveCount(0);
      expect(calls.batch).toBe(1);
      expect(calls.single).toBe(0);
    });

  test("a service without the read (404) is read survey by survey instead", async ({
    page,
  }) => {
    const calls = await stub(page, 3);
    await page.route("**/api/proxy/pulse-surveys/results", (route) =>
      route.fulfill({ status: 404, json: { description: "no such route" } }),
    );
    await page.route("**/api/proxy/pulse-surveys/*/results", (route) => {
      const n = Number(
        route
          .request()
          .url()
          .match(/s(\d)\/results$/)?.[1],
      );
      return route.fulfill({ json: results(n) });
    });
    await page.goto("/wellbeing");
    await expect(page.getByTestId("pulse-overall")).toHaveCount(3);
    await expect(page.getByTestId("pulse-not-read")).toHaveCount(0);
    await expect(page.getByTestId("error")).toHaveCount(0);
    expect(calls.batch).toBe(1);
    expect(calls.single).toBe(3);
  });

  test("when the one read fails and so does each survey's, the section says so and shows no figure", async ({
    page,
  }) => {
    await stub(page, 3);
    await page.route("**/api/proxy/pulse-surveys/results", (route) =>
      route.fulfill({ status: 500, json: { description: "boom" } }),
    );
    await page.route("**/api/proxy/pulse-surveys/*/results", (route) =>
      route.fulfill({ status: 500, json: { description: "boom" } }),
    );
    await page.goto("/wellbeing");
    await expect(page.getByTestId("pulse-error")).toHaveText(
      "The survey results could not be read.",
    );
    await expect(page.getByTestId("pulse-results")).toHaveCount(3);
    await expect(page.getByTestId("pulse-overall")).toHaveCount(0);
    for (const theme of ["light", "dark"] as const) {
      await useTheme(page, theme);
      await expect(page.getByTestId("pulse-error")).toBeVisible();
      await settled(page);
      expect(await axeOf(page), `axe (${theme})`).toEqual([]);
    }
  });
});

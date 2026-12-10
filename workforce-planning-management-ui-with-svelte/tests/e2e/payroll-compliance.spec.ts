// Payroll compliance (`/payroll-compliance`, WPM-R316): what a payroll compliance inspector sees. Finalised runs and each one's
// anonymous summary; a withheld count reads "Withheld", never 0, and no person appears. The API is stubbed per test.

import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import { stubSignedIn } from "./support";

const RUN = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
const RUNS = [
  {
    pid: RUN,
    organization_ref: "organization:11111111-2222-4333-8444-555555555555",
    period_start: "2026-09-01",
    period_end: "2026-09-30",
    status: "paid",
  },
];

const SUMMARY = {
  run_pid: RUN,
  organization_ref: RUNS[0]?.organization_ref,
  period_start: "2026-09-01",
  period_end: "2026-09-30",
  status: "paid",
  indicative: true,
  note: "Anonymous and indicative.",
  small_group_floor: 10,
  payslips: 42,
  minimum_wage: {
    outcomes: {
      counts: { below: null, near: null, ok: 30, none_by_law: 0, unknown: 12 },
      total: 42,
    },
    unknown_reasons: { counts: { no_birth_date: 12 }, total: 12 },
  },
  overtime: {
    outcomes: {
      counts: {
        derived: 32,
        exempt: 10,
        unknown: 0,
        no_limit_configured: 0,
        none_by_law: 0,
        not_derived: 0,
      },
      total: 42,
    },
    reasons: { counts: {}, total: 0 },
  },
};

test.describe("Payroll compliance", () => {
  test.beforeEach(async ({ page }) => {
    await stubSignedIn(page);
  });

  test("lists the finalised runs, each linking to its summary", async ({
    page,
  }) => {
    await page.route(
      "**/api/proxy/payroll-compliance/runs?limit=500",
      (route) => route.fulfill({ json: RUNS }),
    );
    await page.goto("/payroll-compliance");
    await expect(page).toHaveTitle("Payroll compliance — WPM");
    const table = page.getByTestId("compliance-runs");
    await expect(table).toContainText("1–30 Sept 2026");
    await expect(
      table.getByRole("link", { name: "1–30 Sept 2026" }),
    ).toHaveAttribute("href", `/en-001/payroll-compliance/${RUN}`);
  });

  test("a summary shows counts, writes a withheld count as Withheld, and names no one", async ({
    page,
  }) => {
    await page.route(`**/api/proxy/payroll-compliance/runs/${RUN}`, (route) =>
      route.fulfill({ json: SUMMARY }),
    );
    await page.goto(`/payroll-compliance/${RUN}`);
    await expect(page.getByTestId("compliance-payslips")).toHaveText("42");
    await expect(
      page.getByTestId("compliance-min-wage-outcomes-below"),
    ).toHaveText("Withheld");
    await expect(
      page.getByTestId("compliance-min-wage-outcomes-near"),
    ).toHaveText("Withheld");
    await expect(
      page.getByTestId("compliance-min-wage-outcomes-ok"),
    ).toHaveText("30");
    await expect(
      page.getByTestId("compliance-min-wage-outcomes-none_by_law"),
    ).toHaveText("0");
    await expect(
      page.getByTestId("compliance-overtime-outcomes-exempt"),
    ).toHaveText("10");
    // The note is the catalogue's, with the floor filled in.
    await expect(page.getByTestId("compliance-note")).toContainText(
      "smaller than 10",
    );
    // A table with nothing to count is not drawn.
    await expect(page.getByTestId("compliance-overtime-reasons")).toHaveCount(
      0,
    );
    const result = await new AxeBuilder({ page })
      .withTags(["wcag2a", "wcag2aa"])
      .analyze();
    expect(result.violations.map((v) => v.id)).toEqual([]);
  });

  test("a run that is not finalised, or a caller who may not see it, gets the catalogue's words", async ({
    page,
  }) => {
    await page.route(`**/api/proxy/payroll-compliance/runs/${RUN}`, (route) =>
      route.fulfill({ status: 403, json: { description: "inspectors only" } }),
    );
    await page.goto(`/payroll-compliance/${RUN}`);
    await expect(page.getByTestId("error")).toContainText(
      "You are not allowed to do this.",
    );
    await expect(page.getByTestId("error")).not.toContainText(
      "inspectors only",
    );
  });

  test("a German page writes the words in German", async ({ page }) => {
    await page.route(`**/api/proxy/payroll-compliance/runs/${RUN}`, (route) =>
      route.fulfill({ json: SUMMARY }),
    );
    await page.goto(`/de-001/payroll-compliance/${RUN}`);
    await expect(
      page.getByTestId("compliance-min-wage-outcomes-below"),
    ).toHaveText("Zurückgehalten");
  });
});

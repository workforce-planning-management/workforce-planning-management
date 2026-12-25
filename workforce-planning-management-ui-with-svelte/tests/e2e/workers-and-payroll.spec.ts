// Workers and payroll. The API is stubbed per test; an unstubbed /api/proxy call 404s loudly.

import { expect, test } from "@playwright/test";
import { WORKER, stubSignedIn } from "./support";

test.describe("Workers and payroll", () => {
  test.beforeEach(async ({ page }) => {
    await stubSignedIn(page);
  });

  test("worker list shows money for visible salaries and Hidden for masked", async ({
    page,
  }) => {
    await page.goto("/workers");
    const table = page.getByTestId("worker-table");
    await expect(table).toContainText("E-0001");
    await expect(table).toContainText("£36,000.00");
    await expect(table).toContainText("Hidden");
  });

  test("payroll run detail drives the lifecycle actions", async ({ page }) => {
    const run = {
      pid: "66666666-6666-4666-8666-666666666666",
      organization_ref: WORKER.organization_ref,
      period_start: "2026-07-01",
      period_end: "2026-07-31",
      status: "calculated",
    };
    await page.route(`**/api/proxy/payroll-runs/${run.pid}`, (route) =>
      route.fulfill({ json: run }),
    );
    await page.route(`**/api/proxy/payroll-runs/${run.pid}/payslips`, (route) =>
      route.fulfill({
        json: [
          {
            pid: "77777777-7777-4777-8777-777777777777",
            run_pid: run.pid,
            worker_pid: WORKER.pid,
            currency: "GBP",
            gross_minor: 300000,
            deductions: [{ label: "tax", amount_minor: 39050 }],
            net_minor: 260950,
            statutory_overtime_minor: 4500,
            employer_cost_minor: 12000,
            employer_costs: [
              { name: "pension", amount_minor: 9000 },
              { name: "injury", unresolved: true },
            ],
          },
        ],
      }),
    );
    await page.goto(`/payroll/${run.pid}`);
    await expect(page.getByTestId("run-status")).toHaveText("calculated");
    // The action names come from the catalogue, not from the service's tokens (WPM-T724).
    await expect(page.getByTestId("action-approve")).toHaveText("Approve");
    await expect(page.getByTestId("action-reopen")).toHaveText("Reopen");
    const payslips = page.getByTestId("payslips");
    await expect(payslips).toContainText("£3,000.00");
    await expect(payslips).toContainText("£2,609.50");
    await expect(payslips).toContainText(
      "Statutory overtime premium (in gross)",
    );
    await expect(payslips).toContainText("£45.00");
    await expect(payslips).toContainText("tax");
    await expect(payslips).toContainText("pension: £90.00");
    await expect(payslips).toContainText("injury: Rate not resolved");
    await expect(page.getByTestId("employer-total")).toContainText("£120.00");
  });

  test("a calculation names who it left off, and two deductions of one name both show (WPM-R321)", async ({
    page,
  }) => {
    const run = {
      pid: "66666666-6666-4666-8666-666666666668",
      organization_ref: WORKER.organization_ref,
      period_start: "2026-07-01",
      period_end: "2026-07-31",
      status: "draft",
    };
    await page.route(`**/api/proxy/payroll-runs/${run.pid}`, (route) =>
      route.fulfill({ json: run }),
    );
    await page.route(`**/api/proxy/payroll-runs/${run.pid}/payslips`, (route) =>
      route.fulfill({
        headers: { "payroll-revision": run.pid },
        json: [
          {
            pid: "77777777-7777-4777-8777-777777777778",
            run_pid: run.pid,
            worker_pid: WORKER.pid,
            currency: "GBP",
            gross_minor: 300000,
            deductions: [
              { label: "Dental", amount_minor: 1000 },
              { label: "Dental", amount_minor: 2500 },
            ],
            net_minor: 296500,
            statutory_overtime_minor: 0,
            employer_cost_minor: 0,
            employer_costs: [],
          },
        ],
      }),
    );
    await page.route(
      `**/api/proxy/payroll-runs/${run.pid}/calculate`,
      (route) => {
        run.status = "calculated";
        return route.fulfill({
          json: { committed: true, detail: "already committed" },
        });
      },
    );
    await page.route(
      `**/api/proxy/payroll-runs/${run.pid}/exceptions?**`,
      (route) => {
        const url = new URL(route.request().url());
        expect(url.searchParams.get("revision")).toBe(run.pid);
        return url.searchParams.has("cursor")
          ? route.fulfill({
              json: [
                {
                  worker_pid: WORKER.pid,
                  worker_number: "E-0001",
                  plan: "Dental abroad",
                  currency: "EUR",
                },
              ],
            })
          : route.fulfill({
              headers: { link: '</exceptions?cursor=next>; rel="next"' },
              json: [
                {
                  worker_pid: "44444444-4444-4444-8444-444444444444",
                  worker_number: "E-0044",
                  reason: "no_salary",
                },
              ],
            });
      },
    );
    await page.goto(`/payroll/${run.pid}`);
    await expect(page.getByTestId("left-off")).toHaveCount(0);
    await page.getByTestId("action-calculate").click();
    await expect(page.getByTestId("left-off")).toContainText(
      "E-0044: No salary recorded",
    );
    await page.reload();
    await expect(page.getByTestId("left-off")).toContainText("E-0044");
    await expect(page.getByTestId("action-approve")).toBeDisabled();
    await page.getByTestId("load-more-button").click();
    await expect(page.getByTestId("action-approve")).toBeEnabled();
    await expect(page.getByTestId("benefits-not-deducted")).toContainText(
      "E-0001: Dental abroad (EUR)",
    );
    await expect(page.getByTestId("payslips")).toContainText("Dental: £10.00");
    await expect(page.getByTestId("payslips")).toContainText("Dental: £25.00");
  });

  test("a withheld payslip reads Withheld, never 0.00, sorts last, and withholds the run's employer total", async ({
    page,
  }) => {
    const run = {
      pid: "66666666-6666-4666-8666-666666666667",
      organization_ref: WORKER.organization_ref,
      period_start: "2026-07-01",
      period_end: "2026-07-31",
      status: "approved",
    };
    const slip = (
      n: number,
      worker: string,
      over: Record<string, unknown>,
    ) => ({
      pid: `77777777-7777-4777-8777-77777777777${n}`,
      run_pid: run.pid,
      worker_pid: worker,
      currency: "GBP",
      ...over,
    });
    await page.route(`**/api/proxy/payroll-runs/${run.pid}`, (route) =>
      route.fulfill({ json: run }),
    );
    await page.route(`**/api/proxy/payroll-runs/${run.pid}/payslips`, (route) =>
      route.fulfill({
        json: [
          slip(1, WORKER.pid, {
            withheld: false,
            gross_minor: 300000,
            deductions: [{ label: "tax", amount_minor: 39050 }],
            net_minor: 260950,
            statutory_overtime_minor: 0,
            employer_cost_minor: 12000,
            employer_costs: [{ name: "pension", amount_minor: 12000 }],
          }),
          // The service's word on it (WPM-D260): withheld, and every amount and both lists of lines are null.
          slip(2, "44444444-4444-4444-8444-444444444444", {
            withheld: true,
            gross_minor: null,
            deductions: null,
            net_minor: null,
            statutory_overtime_minor: null,
            employer_cost_minor: null,
            employer_costs: null,
          }),
          // A service before the flag: a masked payslip arrives with every amount zeroed and no lines.
          slip(3, "55555555-5555-4555-8555-555555555550", {
            gross_minor: 0,
            deductions: [],
            net_minor: 0,
            statutory_overtime_minor: 0,
            employer_cost_minor: 0,
            employer_costs: [],
          }),
          // The same zeros with the flag saying they are real: a payslip that pays nothing is 0.00, not withheld.
          slip(4, "99999999-9999-4999-8999-999999999990", {
            withheld: false,
            gross_minor: 0,
            deductions: [],
            net_minor: 0,
            statutory_overtime_minor: 0,
            employer_cost_minor: 0,
            employer_costs: [],
          }),
        ],
      }),
    );
    await page.goto(`/payroll/${run.pid}`);
    await expect(page.getByTestId("action-pay")).toHaveText("Mark paid");
    const payslips = page.getByTestId("payslips");
    await expect(payslips).toContainText("£3,000.00");
    for (const worker of ["44444444", "55555555"]) {
      const masked = payslips.getByRole("row").filter({ hasText: worker });
      await expect(masked).toHaveCount(1);
      // Gross, the overtime premium, deductions, employer cost and net: five cells say so.
      await expect(masked.getByText("Withheld", { exact: true })).toHaveCount(
        5,
      );
      await expect(masked).not.toContainText("£0.00");
    }
    // A real zero on a payslip that is shown stays a zero.
    const shown = payslips.getByRole("row").filter({ hasText: "£3,000.00" });
    await expect(shown).toContainText("£0.00");
    await expect(shown).not.toContainText("Withheld");
    // Flagged as not withheld, a payslip of nothing reads 0.00 in gross, the premium and net.
    const nil = payslips.getByRole("row").filter({ hasText: "99999999" });
    await expect(nil.getByText("£0.00", { exact: true })).toHaveCount(3);
    await expect(nil).not.toContainText("Withheld");
    // The total would leave the withheld payslips out, so it is withheld too.
    await expect(page.getByTestId("employer-total")).toContainText("Withheld");
    await expect(page.getByTestId("employer-total")).not.toContainText("£");

    // A withheld amount is missing, not 0: it sorts after every amount, whichever way the column is sorted.
    const order = async () =>
      (await payslips.getByRole("row").allInnerTexts())
        .map(
          (text) => /\b(11111111|44444444|55555555|99999999)\b/.exec(text)?.[1],
        )
        .filter(Boolean);
    const sortGross = payslips
      .getByRole("columnheader", { name: /Gross/ })
      .getByRole("button");
    await sortGross.click();
    await expect
      .poll(order)
      .toEqual(["99999999", "11111111", "44444444", "55555555"]);
    await sortGross.click();
    await expect
      .poll(order)
      .toEqual(["11111111", "99999999", "44444444", "55555555"]);
    await page.screenshot({
      path: "test-results/payslip-withheld.png",
      fullPage: true,
    });

    await page.goto(`/de-001/payroll/${run.pid}`);
    await expect(
      page
        .getByTestId("payslips")
        .getByRole("row")
        .filter({ hasText: "44444444" })
        .getByText("Zurückgehalten", { exact: true }),
    ).toHaveCount(5);
  });

  test("the minimum-wage check runs only when asked and shows no age", async ({
    page,
  }) => {
    const run = {
      pid: "88888888-8888-4888-8888-888888888888",
      organization_ref: WORKER.organization_ref,
      period_start: "2026-07-01",
      period_end: "2026-07-31",
      status: "calculated",
    };
    let asked = 0;
    await page.route(`**/api/proxy/payroll-runs/${run.pid}`, (route) =>
      route.fulfill({ json: run }),
    );
    await page.route(`**/api/proxy/payroll-runs/${run.pid}/payslips`, (route) =>
      route.fulfill({ json: [] }),
    );
    await page.route(
      `**/api/proxy/payroll-runs/${run.pid}/minimum-wage-check`,
      (route) => {
        asked += 1;
        return route.fulfill({
          json: {
            run_pid: run.pid,
            period_start: run.period_start,
            period_end: run.period_end,
            indicative: true,
            note: "Indicative only. An ok is not a statement that an employer complies.",
            payslips: 2,
            counts: { below: 1, unknown: 1 },
            unknown_reasons: { no_date_of_birth: 1 },
            workers: [
              {
                worker_pid: WORKER.pid,
                outcome: "below",
                reason: null,
                band: "adult",
              },
              {
                worker_pid: "99999999-9999-4999-8999-999999999999",
                outcome: "unknown",
                reason: "no_date_of_birth",
                band: null,
              },
            ],
          },
        });
      },
    );
    await page.goto(`/payroll/${run.pid}`);
    await expect(page.getByTestId("min-wage-run")).toBeVisible();
    expect(asked, "an audited read is never made on page load").toBe(0);
    await page.getByTestId("min-wage-run").click();
    await expect(page.getByTestId("min-wage-note")).toContainText(
      "Indicative only",
    );
    await expect(page.getByTestId("min-wage-count-below")).toContainText(
      "Below: 1",
    );
    const rows = page.getByTestId("min-wage-rows");
    await expect(rows).toContainText("no date of birth");
    await expect(rows).not.toContainText(/\b\d{2} years\b/);
    expect(asked).toBe(1);
  });

  test("the overtime check runs only when asked, says not enough where it cannot tell, and changes no pay", async ({
    page,
  }) => {
    const run = {
      pid: "88888888-8888-4888-8888-888888888888",
      organization_ref: WORKER.organization_ref,
      period_start: "2026-07-01",
      period_end: "2026-07-31",
      status: "calculated",
    };
    let asked = 0;
    await page.route(`**/api/proxy/payroll-runs/${run.pid}`, (route) =>
      route.fulfill({ json: run }),
    );
    await page.route(`**/api/proxy/payroll-runs/${run.pid}/payslips`, (route) =>
      route.fulfill({ json: [] }),
    );
    await page.route(
      `**/api/proxy/payroll-runs/${run.pid}/overtime-check`,
      (route) => {
        asked += 1;
        return route.fulfill({
          json: {
            run_pid: run.pid,
            period_start: run.period_start,
            period_end: run.period_end,
            indicative: true,
            note: "Indicative only. Nothing here changes a payslip.",
            payslips: 3,
            counts: { derived: 1, exempt: 1, unknown: 1 },
            reasons: { status_not_recorded: 1 },
            workers: [
              {
                worker_pid: WORKER.pid,
                outcome: "derived",
                reason: null,
                overtime_minutes: 360,
                minutes_at: { "15000": 360 },
                premium_minor: 4500,
                currency: "GBP",
              },
              {
                worker_pid: "99999999-9999-4999-8999-999999999999",
                outcome: "exempt",
                reason: null,
                below_exempt_floor: null,
              },
              {
                worker_pid: "77777777-7777-4777-8777-777777777777",
                outcome: "unknown",
                reason: "status_not_recorded",
              },
            ],
          },
        });
      },
    );
    await page.goto(`/payroll/${run.pid}`);
    await expect(page.getByTestId("overtime-run")).toBeVisible();
    expect(asked, "an audited read is never made on page load").toBe(0);
    await page.getByTestId("overtime-run").click();
    await expect(page.getByTestId("overtime-note")).toContainText(
      "changes a payslip",
    );
    await expect(page.getByTestId("overtime-count-derived")).toContainText(
      "Derived: 1",
    );
    const rows = page.getByTestId("overtime-rows");
    await expect(rows).toContainText("Overtime status not recorded");
    await expect(rows).toContainText("No floor configured");
    await expect(rows).toContainText("360");
    expect(asked).toBe(1);
  });
});

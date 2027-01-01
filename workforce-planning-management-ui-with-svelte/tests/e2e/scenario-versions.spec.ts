// Scenario versions, levers, side-by-side comparison, and adoption on /planning (WPM-T566, WPM-R261, WPM-D212).
import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import { base, json, ORG } from "./fixtures";

const PLAN_PID = "11111111-1111-4111-8111-111111111111";
const COPY_PID = "22222222-2222-4222-8222-222222222222";
const V1_PID = "33333333-3333-4333-8333-333333333333";
const V2_PID = "44444444-4444-4444-8444-444444444444";

function stubPlanningBase(page: Parameters<typeof base>[0]) {
  return Promise.all([
    json(page, "**/api/proxy/role-profiles**", []),
    json(page, /\/api\/proxy\/workforce-plans(\?.*)?$/, [
      {
        pid: PLAN_PID,
        name: "FY27 Scenario",
        organization_ref: ORG,
        horizon_start: "2027-01-01",
        horizon_end: "2027-12-31",
        status: "draft",
        attrition_bp: 0,
        demand_lines: 1,
        target_headcount_total: 5,
        demand_line_items: [],
      },
    ]),
    json(page, `**/api/proxy/workforce-plans/${PLAN_PID}`, {
      pid: PLAN_PID,
      name: "FY27 Scenario",
      organization_ref: ORG,
      horizon_start: "2027-01-01",
      horizon_end: "2027-12-31",
      rationale: null,
      attrition_bp: 0,
      budget_minor: null,
      budget_currency: null,
      on_cost_bp: null,
      status: "draft",
      demand_lines: [],
      objectives: [],
    }),
    json(page, `**/api/proxy/workforce-plans/${PLAN_PID}/forecast`, {
      derivation: "Headcount now, less attrition, against planned.",
      as_of: "2026-12-30",
      plan: { pid: PLAN_PID, name: "FY27 Scenario", status: "draft" },
      assumptions: {
        attrition_bp: 0,
        attrition_source: "plan_assumption",
        hires_assumed: 0,
      },
      departments: [],
      programmes: [],
    }),
    json(page, `**/api/proxy/workforce-plans/${PLAN_PID}/alignment`, {
      derivation: "",
      planned_headcount: 0,
      aligned_share: null,
      objectives: 0,
      unresourced_objectives: [],
      unaligned_demand_lines: [],
      critical_roles_without_bench: {
        in_plan_departments: 0,
        all_departments: 0,
      },
    }),
    json(page, `**/api/proxy/workforce-plans/${PLAN_PID}/cost`, {
      derivation: "",
      currency: "GBP",
      salary_visible: true,
      assumptions: { on_cost_bp: 0 },
      groups: [],
      total_annual_cost_minor: 0,
      uncosted_groups: 0,
      affordability: null,
    }),
    json(page, `**/api/proxy/workforce-plans/${PLAN_PID}/tolerances`, {
      derivation: "a tolerance is the largest deviation the plan may have",
      as_of: "2026-12-30",
      overall: "not_set",
      breaches_without_escalation: 0,
      dimensions: [],
    }),
    json(page, `**/api/proxy/workforce-plans/${PLAN_PID}/escalations`, []),
  ]);
}

test("publishes versions, saves levers, compares two published versions side by side, copies, and adopts", async ({
  page,
}) => {
  await base(page);
  await stubPlanningBase(page);

  await json(page, `**/api/proxy/workforce-plans/${PLAN_PID}/versions`, [
    {
      pid: V1_PID,
      plan_pid: PLAN_PID,
      organization_ref: ORG,
      parent_plan_pid: null,
      parent_version_number: null,
      version_number: 1,
      state: "published",
      levers: {},
      forecast_snapshot: {
        total_target_headcount: 5,
        total_unmet_centi: 0,
        levers_applied: [],
      },
      published_by: "planner@example.org",
      published_on: "2026-12-28",
      published_at: "2026-12-28T10:00:00Z",
    },
    {
      pid: V2_PID,
      plan_pid: PLAN_PID,
      organization_ref: ORG,
      parent_plan_pid: null,
      parent_version_number: null,
      version_number: 2,
      state: "published",
      levers: {
        hiring_freezes: [{ scope: { scope: "all" }, from_month: "2027-01-01" }],
      },
      forecast_snapshot: {
        total_target_headcount: 5,
        total_unmet_centi: 200,
        levers_applied: ["hiring_freeze:all:from:2027-01-01:until:open"],
      },
      published_by: "planner@example.org",
      published_on: "2026-12-30",
      published_at: "2026-12-30T10:00:00Z",
    },
  ]);

  let copiedPayload: Record<string, unknown> | null = null;
  let leversPayload: Record<string, unknown> | null = null;
  let publishedCount = 0;
  let adoptedCount = 0;

  await page.route(`**/api/proxy/workforce-plans/${PLAN_PID}/copy`, (r) => {
    copiedPayload = r.request().postDataJSON();
    return r.fulfill({
      json: {
        pid: COPY_PID,
        name: "Stress Scenario",
        parent_plan_pid: PLAN_PID,
        parent_version_number: 2,
        version_pid: "55555555-5555-4555-8555-555555555555",
        version_number: 1,
        state: "draft",
      },
    });
  });
  await page.route(`**/api/proxy/workforce-plans/${PLAN_PID}/levers`, (r) => {
    leversPayload = r.request().postDataJSON();
    return r.fulfill({
      json: { pid: V2_PID, version_number: 3, state: "draft" },
    });
  });
  await page.route(
    `**/api/proxy/workforce-plans/${PLAN_PID}/versions/publish`,
    (r) => {
      publishedCount += 1;
      return r.fulfill({
        json: { pid: V2_PID, version_number: 3, state: "published" },
      });
    },
  );
  await page.route(`**/api/proxy/workforce-plans/${PLAN_PID}/adopt`, (r) => {
    adoptedCount += 1;
    return r.fulfill({
      json: { pid: PLAN_PID, status: "active", archived_plan_pids: [] },
    });
  });
  await json(page, "**/api/proxy/workforce-plans/versions/compare?*", {
    count: 2,
    versions: [
      {
        pid: V1_PID,
        plan_pid: PLAN_PID,
        plan_name: "FY27 Scenario",
        version_number: 1,
        parent_plan_pid: null,
        parent_version_number: null,
        published_by: "planner@example.org",
        published_on: "2026-12-28",
        levers: {},
        levers_applied: [],
        total_target_headcount: 5,
        headcount_delta_vs_first: 0,
        total_unmet_centi: 0,
        unmet_centi_delta_vs_first: 0,
      },
      {
        pid: V2_PID,
        plan_pid: PLAN_PID,
        plan_name: "FY27 Scenario",
        version_number: 2,
        parent_plan_pid: null,
        parent_version_number: null,
        published_by: "planner@example.org",
        published_on: "2026-12-30",
        levers: {
          hiring_freezes: [
            { scope: { scope: "all" }, from_month: "2027-01-01" },
          ],
        },
        levers_applied: ["hiring_freeze:all:from:2027-01-01:until:open"],
        total_target_headcount: 5,
        headcount_delta_vs_first: 0,
        total_unmet_centi: 200,
        unmet_centi_delta_vs_first: 200,
      },
    ],
  });

  await page.goto("/planning");
  await expect(page.getByTestId("scenario-versions-table")).toBeVisible();

  // Clicking compare with < 2 selected shows validation error.
  await page.getByTestId("scenario-compare-submit").click();
  await expect(page.getByTestId("scenario-compare-error")).toBeVisible();

  // Pick both published versions and compare side by side.
  await page.getByTestId("scenario-pick-0").check();
  await page.getByTestId("scenario-pick-1").check();
  await page.getByTestId("scenario-compare-submit").click();
  await expect(page.getByTestId("scenario-comparison")).toBeVisible();
  await expect(page.getByTestId("scenario-compare-row-1")).toContainText(
    "2.00",
  );
  await expect(page.getByTestId("scenario-compare-diff-1")).toContainText(
    "Only in this version: Hiring freeze",
  );

  // Save draft levers and publish a new version.
  await page.getByTestId("scenario-freeze-from").fill("2027-02");
  await page.getByTestId("scenario-lag-months").fill("3");
  await page.getByTestId("scenario-save-levers").click();
  await expect
    .poll(() => leversPayload)
    .toEqual({
      hiring_freezes: [{ scope: { scope: "all" }, from_month: "2027-02-01" }],
      recruitment_lags: [{ scope: { scope: "default" }, lag_months: 3 }],
    });

  page.once("dialog", (d) => d.accept());
  await page.getByTestId("scenario-publish-version").click();
  await expect.poll(() => publishedCount).toBe(1);

  // Copy plan into scenario.
  await page.getByTestId("scenario-copy-name").fill("Stress Scenario");
  await page.getByTestId("scenario-copy-submit").click();
  await expect.poll(() => copiedPayload).toEqual({ name: "Stress Scenario" });

  // Adopt draft scenario (confirm dialog).
  page.once("dialog", (d) => d.accept());
  await page.getByTestId("scenario-adopt").click();
  await expect.poll(() => adoptedCount).toBe(1);

  // WCAG 2 A/AA checks in light and dark themes.
  for (const theme of ["light", "dark"] as const) {
    await page.emulateMedia({ colorScheme: theme });
    await page.evaluate((t) => {
      localStorage.setItem("mxi.wpm.theme", t);
      document.documentElement.dataset.theme = t;
    }, theme);
    const axe = await new AxeBuilder({ page })
      .withTags(["wcag2a", "wcag2aa"])
      .analyze();
    expect(axe.violations, `scenario versions axe (${theme})`).toEqual([]);
  }
});

test("handles empty versions list and 500 read error cleanly", async ({
  page,
}) => {
  await base(page);
  await stubPlanningBase(page);
  await json(page, `**/api/proxy/workforce-plans/${PLAN_PID}/versions`, []);

  await page.goto("/planning");
  await expect(page.getByTestId("scenario-versions-none")).toBeVisible();

  await page.unroute(`**/api/proxy/workforce-plans/${PLAN_PID}/versions`);
  await page.route(`**/api/proxy/workforce-plans/${PLAN_PID}/versions`, (r) =>
    r.fulfill({ status: 500, json: { error: "failed" } }),
  );
  await page.reload();
  await expect(page.getByTestId("scenario-versions-error")).toBeVisible();
});

test("a version picked on the base plan is still picked on the scenario, and both can be compared", async ({
  page,
}) => {
  await base(page);
  await stubPlanningBase(page);
  const plan = (pid: string, name: string) => ({
    pid,
    name,
    organization_ref: ORG,
    horizon_start: "2027-01-01",
    horizon_end: "2027-12-31",
    status: "draft",
    attrition_bp: 0,
    demand_lines: 0,
    target_headcount_total: 0,
    demand_line_items: [],
    demand_lines_total: 0,
    objectives: [],
    rationale: null,
    budget_minor: null,
    budget_currency: null,
    on_cost_bp: null,
  });
  const version = (pid: string, planPid: string) => ({
    pid,
    plan_pid: planPid,
    organization_ref: ORG,
    parent_plan_pid: null,
    parent_version_number: null,
    version_number: 1,
    state: "published",
    levers: {},
    forecast_snapshot: { total_target_headcount: 5, total_unmet_centi: null },
    published_by: "planner@example.org",
    published_on: "2026-12-28",
    published_at: "2026-12-28T10:00:00Z",
  });
  await json(page, /\/api\/proxy\/workforce-plans(\?.*)?$/, [
    plan(PLAN_PID, "FY27 Base"),
    plan(COPY_PID, "FY27 Freeze"),
  ]);
  await json(page, `**/api/proxy/workforce-plans/${PLAN_PID}`, {
    ...plan(PLAN_PID, "FY27 Base"),
    demand_lines: [],
  });
  await json(page, `**/api/proxy/workforce-plans/${COPY_PID}`, {
    ...plan(COPY_PID, "FY27 Freeze"),
    demand_lines: [],
  });
  await json(page, `**/api/proxy/workforce-plans/${PLAN_PID}/versions`, [
    version(V1_PID, PLAN_PID),
  ]);
  await json(page, `**/api/proxy/workforce-plans/${COPY_PID}/versions`, [
    version(V2_PID, COPY_PID),
  ]);
  let asked = "";
  await page.route(
    "**/api/proxy/workforce-plans/versions/compare?*",
    (route) => {
      asked = new URL(route.request().url()).searchParams.get("versions") ?? "";
      return route.fulfill({ json: { count: 0, versions: [] } });
    },
  );

  await page.goto("/planning");
  await page.getByTestId("scenario-freeze-from").fill("2027-02");
  await page.getByTestId("scenario-pick-0").check();
  await expect(page.getByTestId("scenario-compare-submit")).toBeHidden();

  await page.getByRole("button", { name: "FY27 Freeze", exact: true }).click();
  // What was typed for one plan is not offered to the next.
  await expect(page.getByTestId("scenario-freeze-from")).toHaveValue("");
  await expect(page.getByTestId("scenario-picked")).toContainText("FY27 Base");
  await page.getByTestId("scenario-pick-0").check();
  await page.getByTestId("scenario-compare-submit").click();
  await expect.poll(() => asked).toBe(`${V1_PID},${V2_PID}`);
});

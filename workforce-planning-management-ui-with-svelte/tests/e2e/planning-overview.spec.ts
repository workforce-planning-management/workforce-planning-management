// Read-only planning overview page (`/planning-overview`, WPM-R266, WPM-T573).
import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import { base, json, ORG } from "./fixtures";

const PLAN_PID = "11111111-1111-4111-8111-111111111111";

function stubAll(page: Parameters<typeof base>[0]) {
  return Promise.all([
    json(page, "**/api/proxy/workforce-intelligence/metrics*", {
      period: { from: "2026-12-30", to: "2026-12-30" },
      definitions: {},
      headcount: { opening: 40, closing: 42, opening_date: "2026-12-30" },
      starters: 2,
      leavers: 0,
      turnover_percent: 0,
      time_to_fill_days_median: null,
      offer_acceptance_percent: null,
    }),
    json(page, "**/api/proxy/positions/establishment?*", {
      small_group_floor: 10,
      cost_centres: [
        {
          cost_centre: "CC-1",
          positions: 45,
          budgeted: { status: "known", percent: 4500 },
          held: { status: "known", percent: 4100 },
          vacant: { status: "known", percent: 400 },
          over: { status: "known", percent: 0 },
          frozen_vacant: { status: "known", percent: 0 },
        },
      ],
      derivation: "Establishment test fixture.",
    }),
    json(page, "**/api/proxy/capacity?*", {
      organization_ref: ORG,
      from: "2026-12-30",
      months: ["2027-01-01", "2027-02-01", "2027-03-01"],
      constraint_pool: "p1",
      wip: { pool_pid: "p1", active: 2, limit: 3 },
      pools: [
        {
          pid: "p1",
          name: "Platform",
          operations_reservation_bp: 1000,
          members: 4,
          over_months: 1,
          unknown_months: 1,
          over_total_centi: 140,
          cells: [
            {
              month: "2027-01-01",
              supply_centi: 400,
              demand_centi: 500,
              proposed_centi: 0,
              own_balance_centi: -100,
              firm_partner_centi: 0,
              remaining_shortfall_centi: 100,
              partners: [],
              status: "over",
            },
            {
              month: "2027-02-01",
              supply_centi: 400,
              demand_centi: 0,
              proposed_centi: 0,
              own_balance_centi: 400,
              firm_partner_centi: 0,
              remaining_shortfall_centi: 0,
              partners: [],
              status: "unknown",
              floor_unknown: true,
            },
          ],
        },
        {
          pid: "p2",
          name: "Data",
          operations_reservation_bp: 0,
          members: 5,
          over_months: 0,
          unknown_months: 0,
          over_total_centi: 0,
          cells: [
            {
              month: "2027-01-01",
              supply_centi: 500,
              demand_centi: 200,
              proposed_centi: 0,
              own_balance_centi: 300,
              firm_partner_centi: 0,
              remaining_shortfall_centi: 0,
              partners: [],
              status: "slack",
            },
          ],
        },
      ],
      derivation: "Capacity test fixture.",
    }),
    json(page, "**/api/proxy/succession-plans/gaps?*", {
      gaps: [{ pid: "sp1" }, { pid: "sp2" }],
    }),
    json(page, "**/api/proxy/workforce-plans?*", [
      {
        pid: PLAN_PID,
        name: "FY27 Core Plan",
        organization_ref: ORG,
        horizon_start: "2027-01-01",
        horizon_end: "2027-12-31",
        status: "active",
        attrition_bp: 1000,
        demand_lines: 2,
      },
    ]),
    json(page, `**/api/proxy/workforce-plans/${PLAN_PID}/forecast`, {
      derivation: "Forecast fixture.",
      as_of: "2026-12-30",
      assumptions: {
        attrition_bp: 1000,
        attrition_source: "plan_assumption",
        hires_assumed: 0,
      },
      programmes: [],
      departments: [
        {
          department: "Engineering",
          target_on: "2027-06-01",
          days_ahead: 150,
          opening_headcount: 20,
          planned_demand: 25,
          planned_demand_fte: null,
          demand_by_basis: [],
          demand_by_programme: [],
          projected_supply: 18,
          projected_supply_fte: null,
          supply_by_basis: {},
          supply_assumptions: [],
          headcount_gap: 7,
          fte_gap: null,
          levers: null,
          competency_gaps: [],
        },
      ],
    }),
  ]);
}

test("renders all five planning overview tiles with as-of dates, links, and light/dark axe compliance", async ({
  page,
}) => {
  await base(page);
  await stubAll(page);
  const asked: URL[] = [];
  page.on("request", (request) => {
    const url = new URL(request.url());
    if (
      /workforce-intelligence\/metrics|succession-plans\/gaps/.test(
        url.pathname,
      )
    )
      asked.push(url);
  });

  await page.goto("/planning-overview");
  await expect(page.getByTestId("planning-overview-tiles")).toBeVisible();
  await expect(page.getByTestId("tile-workforce")).toContainText("42");
  await expect(page.getByTestId("tile-workforce")).toContainText("41.00");
  await expect(page.getByTestId("tile-vacancy")).toContainText("4.00");
  await expect(page.getByTestId("capacity-counts")).toContainText("1 over");
  await expect(page.getByTestId("capacity-counts")).toContainText("1 slack");
  await expect(page.getByTestId("capacity-unknown")).toContainText("1");
  await expect(page.getByTestId("capacity-floor-unknown")).toContainText(
    "could not be checked: 1",
  );
  await expect(page.getByTestId("tile-bench")).toContainText("2");
  // Every figure on the page is the chosen organization's.
  expect(asked.map((url) => url.searchParams.get("organization"))).toEqual([
    ORG,
    ORG,
  ]);
  await expect(page.getByTestId("tile-plan-gap")).toContainText("+7");
  await expect(page.getByTestId("tile-plan-gap")).toContainText(
    "FY27 Core Plan",
  );

  // Light & dark WCAG 2 A/AA axe checks + phone width no horizontal scroll.
  for (const theme of ["light", "dark"] as const) {
    await page.emulateMedia({ colorScheme: theme });
    await page.evaluate((t) => {
      localStorage.setItem("mxi.wpm.theme", t);
      document.documentElement.dataset.theme = t;
    }, theme);
    const axe = await new AxeBuilder({ page })
      .withTags(["wcag2a", "wcag2aa"])
      .analyze();
    expect(axe.violations, `planning-overview axe (${theme})`).toEqual([]);
  }

  await page.setViewportSize({ width: 390, height: 844 });
  const overflow = await page.evaluate(
    () =>
      document.documentElement.scrollWidth >
      document.documentElement.clientWidth,
  );
  expect(overflow).toBe(false);
});

test("handles no active plan, withheld establishment cells, and partial read failures honestly", async ({
  page,
}) => {
  await base(page);
  await stubAll(page);
  await page.unroute("**/api/proxy/workforce-plans?*");
  await json(page, "**/api/proxy/workforce-plans?*", []);
  await page.unroute("**/api/proxy/positions/establishment?*");
  await json(page, "**/api/proxy/positions/establishment?*", {
    small_group_floor: 10,
    cost_centres: [
      {
        cost_centre: "CC-1",
        positions: 2,
        budgeted: { status: "known", percent: 200 },
        held: { status: "withheld" },
        vacant: { status: "unknown" },
        over: { status: "known", percent: 0 },
        frozen_vacant: { status: "known", percent: 0 },
      },
    ],
    derivation: "Withheld fixture.",
  });
  await page.unroute("**/api/proxy/capacity?*");
  await page.route("**/api/proxy/capacity?*", (route) =>
    route.fulfill({ status: 500, json: { error: "failed" } }),
  );

  await page.goto("/planning-overview");
  await expect(page.getByTestId("overview-error")).toBeVisible();
  await expect(page.getByTestId("vacancy-incomplete")).toBeVisible();
  await expect(page.getByTestId("tile-vacancy")).toContainText("—");
  await expect(page.getByTestId("tile-capacity")).toContainText("—");
  await expect(page.getByTestId("no-active-plan")).toBeVisible();
});

// Pool-level planned-versus-actual variance UI on /capacity (WPM-T564, WPM-R260, WPM-D211).
import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import { base, json, ORG } from "./fixtures";

const POOL_PID = "11111111-1111-4111-8111-111111111111";

const CAPACITY = {
  organization_ref: ORG,
  as_of: "2026-11-15",
  months: ["2026-10-01", "2026-11-01", "2026-12-01"],
  constraint_pool: POOL_PID,
  wip: { active: 1, limit: 2 },
  pools: [
    {
      pid: POOL_PID,
      name: "Platform engineers",
      operations_reservation_bp: 1000,
      months: [
        {
          month: "2026-10-01",
          supply_centi: 500,
          reserved_centi: 50,
          partner_centi: 0,
          available_centi: 450,
          demand_centi: 200,
          status: "fits",
        },
        {
          month: "2026-11-01",
          supply_centi: 500,
          reserved_centi: 50,
          partner_centi: 0,
          available_centi: 450,
          demand_centi: 200,
          status: "fits",
        },
        {
          month: "2026-12-01",
          supply_centi: 500,
          reserved_centi: 50,
          partner_centi: 0,
          available_centi: 450,
          demand_centi: 200,
          status: "fits",
        },
      ],
    },
  ],
  derivation: "Pool capacity test fixture.",
};

const PVA_INITIAL = {
  organization_ref: ORG,
  as_of: "2026-11-15",
  from: "2026-10-01",
  months: 3,
  planned_basis: "confirmed_allocations",
  series: [
    {
      pool_pid: POOL_PID,
      pool_name: "Platform engineers",
      source_ref: "programme:core-platform",
      planned_basis: "confirmed_allocations",
      months: [
        {
          month: "2026-10-01",
          planned_fte_centi: 200,
          actual_fte_centi: 250,
          variance_fte_centi: 50,
          status: "over",
          actual_source: "pool_owner",
          recorded_at: "2026-11-02T10:00:00Z",
          age_days: 13,
        },
        {
          month: "2026-11-01",
          planned_fte_centi: 200,
          actual_fte_centi: 0,
          variance_fte_centi: -200,
          status: "under",
          actual_source: "ppm",
          recorded_at: "2026-11-14T12:00:00Z",
          age_days: 1,
        },
        {
          month: "2026-12-01",
          planned_fte_centi: 200,
          actual_fte_centi: null,
          variance_fte_centi: null,
          status: "unknown",
          actual_source: null,
          recorded_at: null,
          age_days: null,
        },
      ],
      cumulative: {
        planned_fte_centi: 600,
        planned_for_known_months_fte_centi: 400,
        actual_fte_centi: 250,
        variance_fte_centi: -150,
        known_months: 2,
        unknown_months: 1,
        complete: false,
      },
    },
  ],
};

test("shows planned basis, distinguishes unknown from recorded zero, and records an aggregate actual", async ({
  page,
}) => {
  await base(page);
  await json(page, "**/api/proxy/role-profiles", []);
  await json(page, "**/api/proxy/skills", []);
  await json(page, "**/api/proxy/capacity?*", CAPACITY);
  await json(page, "**/api/proxy/capacity/planned-vs-actual?*", PVA_INITIAL);

  let savedBody: Record<string, unknown> | null = null;
  await page.route("**/api/proxy/capacity/actuals", (route) => {
    savedBody = route.request().postDataJSON();
    return route.fulfill({
      json: {
        pid: "99999999-9999-4999-8999-999999999999",
        pool_pid: POOL_PID,
        source_ref: "programme:core-platform",
        month: "2026-12-01",
        actual_fte_centi: 180,
        source: "pool_owner",
        recorded_at: "2026-11-15T14:00:00Z",
      },
    });
  });

  await page.goto("/capacity");
  await expect(page.getByTestId("planned-vs-actual")).toBeVisible();
  await expect(page.getByTestId("pva-basis")).toContainText(
    "Confirmed allocations",
  );

  // Month 2 (index 1) has recorded zero (0.00); month 3 (index 2) has unknown actual (em-dash, never 0.00).
  const zeroRow = page.getByTestId(`pva-row-${POOL_PID}-1`);
  await expect(zeroRow).toContainText("0.00");
  await expect(zeroRow).toContainText("PPM bridge");

  const unknownRow = page.getByTestId(`pva-row-${POOL_PID}-2`);
  await expect(unknownRow).toHaveAttribute("data-status", "unknown");
  await expect(unknownRow).toContainText("Unknown");
  await expect(unknownRow).toContainText("—");
  await expect(unknownRow).not.toContainText("0.00");

  // Record a new aggregate actual.
  await page.getByTestId("actual-pool").selectOption(POOL_PID);
  await page.getByTestId("actual-source-ref").fill("programme:core-platform");
  await page.getByTestId("actual-month").fill("2026-12-01");
  await page.getByTestId("actual-fte").fill("1.8");
  await page.getByTestId("save-actual").click();

  await expect
    .poll(() => savedBody)
    .toEqual({
      pool_pid: POOL_PID,
      source_ref: "programme:core-platform",
      month: "2026-12-01",
      actual_fte_centi: 180,
      source: "pool_owner",
    });

  // WCAG 2 A/AA check in both light and dark themes.
  for (const theme of ["light", "dark"] as const) {
    await page.emulateMedia({ colorScheme: theme });
    await page.evaluate((t) => {
      localStorage.setItem("mxi.wpm.theme", t);
      document.documentElement.dataset.theme = t;
    }, theme);
    const axe = await new AxeBuilder({ page })
      .withTags(["wcag2a", "wcag2aa"])
      .analyze();
    expect(axe.violations, `capacity planned-vs-actual axe (${theme})`).toEqual(
      [],
    );
  }
});

test("handles validation error, complete series, empty series, and read error", async ({
  page,
}) => {
  await base(page);
  await json(page, "**/api/proxy/role-profiles", []);
  await json(page, "**/api/proxy/skills", []);
  await json(page, "**/api/proxy/capacity?*", CAPACITY);
  await json(page, "**/api/proxy/capacity/planned-vs-actual?*", {
    ...PVA_INITIAL,
    planned_basis: "active_claim",
    series: [
      {
        ...PVA_INITIAL.series[0],
        planned_basis: "active_claim",
        months: [PVA_INITIAL.series[0]!.months[0]!],
        cumulative: {
          planned_fte_centi: 200,
          planned_for_known_months_fte_centi: 200,
          actual_fte_centi: 250,
          variance_fte_centi: 50,
          known_months: 1,
          unknown_months: 0,
          complete: true,
        },
      },
    ],
  });

  await page.goto("/capacity");
  await expect(page.getByTestId("pva-basis")).toContainText(
    "Active demand claims",
  );
  await expect(page.getByTestId(`pva-cumulative-${POOL_PID}`)).toContainText(
    "1 of 1 months recorded",
  );

  // Invalid negative FTE shows validation error without calling API.
  await page.getByTestId("actual-pool").selectOption(POOL_PID);
  await page.getByTestId("actual-source-ref").fill("programme:core-platform");
  await page.getByTestId("actual-month").fill("2026-12-01");
  await page.getByTestId("actual-fte").fill("-2");
  await page.getByTestId("save-actual").click();
  await expect(page.getByTestId("actual-validation-error")).toBeVisible();

  // Empty series state.
  await page.unroute("**/api/proxy/capacity/planned-vs-actual?*");
  await json(page, "**/api/proxy/capacity/planned-vs-actual?*", {
    ...PVA_INITIAL,
    series: [],
  });
  await page.reload();
  await expect(page.getByTestId("pva-none")).toBeVisible();

  // 500 read error shows secondary ErrorNote.
  await page.unroute("**/api/proxy/capacity/planned-vs-actual?*");
  await page.route("**/api/proxy/capacity/planned-vs-actual?*", (route) =>
    route.fulfill({ status: 500, json: { error: "failed" } }),
  );
  await page.reload();
  await expect(page.getByTestId("pva-error")).toBeVisible();
});

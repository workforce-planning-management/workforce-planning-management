// Critical-service floors, below-floor heatmap warnings, and service delivery model on /capacity (WPM-T561, WPM-R258).
import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import { base, json, ORG } from "./fixtures";

const POOL_PID = "11111111-1111-4111-8111-111111111111";
const FLOOR_PID = "22222222-2222-4222-8222-222222222222";
const DELIVERY_PID = "33333333-3333-4333-8333-333333333333";

const CAPACITY_WITH_FLOOR_WARNING = {
  organization_ref: ORG,
  from: "2027-01-01",
  months: ["2027-01-01", "2027-02-01"],
  constraint_pool: POOL_PID,
  wip: { pool_pid: POOL_PID, active: 1, limit: 2 },
  pools: [
    {
      pid: POOL_PID,
      name: "Urgent care pool",
      operations_reservation_bp: 2000,
      service_reservations: [
        { service_ref: "service:ed-triage", reservation_bp: 1500 },
      ],
      members: 2,
      over_months: 0,
      unknown_months: 0,
      below_floor_months: 1,
      demand_known: true,
      over_total_centi: 0,
      cells: [
        {
          month: "2027-01-01",
          supply_centi: 160,
          demand_centi: 70,
          proposed_centi: 0,
          own_balance_centi: 90,
          firm_partner_centi: 0,
          remaining_shortfall_centi: 0,
          status: "fits",
          below_floor: true,
          floor_unknown: false,
          service_floors: [
            {
              service_ref: "service:ed-triage",
              minimum_fte_centi: 120,
              other_demand_centi: 70,
              remaining_for_service_centi: 90,
              shortfall_centi: 30,
              standing: "below_floor",
            },
          ],
          partners: [],
        },
        {
          month: "2027-02-01",
          supply_centi: 160,
          demand_centi: 0,
          proposed_centi: 0,
          own_balance_centi: 160,
          firm_partner_centi: 0,
          remaining_shortfall_centi: 0,
          status: "fits",
          below_floor: false,
          floor_unknown: false,
          service_floors: [
            {
              service_ref: "service:ed-triage",
              minimum_fte_centi: 120,
              other_demand_centi: 0,
              remaining_for_service_centi: 160,
              shortfall_centi: 0,
              standing: "met",
            },
          ],
          partners: [],
        },
      ],
    },
  ],
  derivation: "Critical-service floor test fixture.",
};

test("shows below-floor warning in heatmap and manages critical-service floors and delivery mappings", async ({
  page,
}) => {
  await base(page);
  await json(page, "**/api/proxy/role-profiles", []);
  await json(page, "**/api/proxy/skills", []);
  await json(page, "**/api/proxy/capacity?*", CAPACITY_WITH_FLOOR_WARNING);
  await json(page, "**/api/proxy/capacity/planned-vs-actual?*", {
    organization_ref: ORG,
    as_of: "2026-12-30",
    from: "2027-01-01",
    months: 2,
    planned_basis: "active_claim",
    series: [],
  });
  await json(page, "**/api/proxy/service-floors?*", [
    {
      pid: FLOOR_PID,
      organization_ref: ORG,
      service_ref: "service:ed-triage",
      pool_pid: POOL_PID,
      pool_name: "Urgent care pool",
      critical: true,
      minimum_fte_centi: 120,
    },
  ]);
  await json(page, "**/api/proxy/service-delivery?*", [
    {
      pid: DELIVERY_PID,
      organization_ref: ORG,
      unit_ref: "urgent-care",
      service_ref: "service:ed-triage",
      pool_pid: POOL_PID,
      pool_name: "Urgent care pool",
    },
  ]);

  let savedFloor: Record<string, unknown> | null = null;
  let deletedFloor = false;
  let savedDelivery: Record<string, unknown> | null = null;
  let deletedDelivery = false;

  await page.route("**/api/proxy/service-floors", (route) => {
    savedFloor = route.request().postDataJSON();
    return route.fulfill({
      json: {
        pid: FLOOR_PID,
        organization_ref: ORG,
        ...savedFloor,
      },
    });
  });
  await page.route(`**/api/proxy/service-floors/${FLOOR_PID}`, (route) => {
    deletedFloor = route.request().method() === "DELETE";
    return route.fulfill({ json: { pid: FLOOR_PID } });
  });
  await page.route("**/api/proxy/service-delivery", (route) => {
    savedDelivery = route.request().postDataJSON();
    return route.fulfill({
      json: {
        pid: DELIVERY_PID,
        pool_name: "Urgent care pool",
        ...savedDelivery,
      },
    });
  });
  await page.route(`**/api/proxy/service-delivery/${DELIVERY_PID}`, (route) => {
    deletedDelivery = route.request().method() === "DELETE";
    return route.fulfill({ json: { pid: DELIVERY_PID } });
  });

  await page.goto("/capacity");

  // Heatmap flags the below-floor month with an accessible text badge and pool count.
  await expect(page.getByTestId("pool-below-floor-count")).toContainText("1");
  await expect(page.getByTestId("cell-below-floor")).toHaveCount(1);
  await expect(page.getByTestId("cell-below-floor")).toContainText(
    "Below floor",
  );

  // Panel lists existing floor & delivery model.
  await expect(page.getByTestId("service-floor-row-0")).toContainText(
    "service:ed-triage",
  );
  await expect(page.getByTestId("service-delivery-row-0")).toContainText(
    "urgent-care",
  );

  // Save a new floor and a new delivery mapping.
  await page.getByTestId("floor-service-ref").fill("service:maternity");
  await page.getByTestId("floor-pool").selectOption(POOL_PID);
  await page.getByTestId("floor-min-fte").fill("1.5");
  await page.getByTestId("save-floor").click();
  await expect
    .poll(() => savedFloor)
    .toEqual({
      service_ref: "service:maternity",
      pool_pid: POOL_PID,
      critical: true,
      minimum_fte_centi: 150,
    });

  await page.getByTestId("delivery-unit-ref").fill("maternity-unit");
  await page.getByTestId("delivery-service-ref").fill("service:maternity");
  await page.getByTestId("delivery-pool").selectOption(POOL_PID);
  await page.getByTestId("save-delivery").click();
  await expect
    .poll(() => savedDelivery)
    .toEqual({
      organization_ref: ORG,
      unit_ref: "maternity-unit",
      service_ref: "service:maternity",
      pool_pid: POOL_PID,
    });

  // Delete floor and delivery rows.
  await page.getByTestId("delete-floor-0").click();
  await expect.poll(() => deletedFloor).toBe(true);
  await page.getByTestId("delete-delivery-0").click();
  await expect.poll(() => deletedDelivery).toBe(true);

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
    expect(axe.violations, `service floors axe (${theme})`).toEqual([]);
  }
});

test("handles floor validation error, empty lists, and read error", async ({
  page,
}) => {
  await base(page);
  await json(page, "**/api/proxy/role-profiles", []);
  await json(page, "**/api/proxy/skills", []);
  await json(page, "**/api/proxy/capacity?*", CAPACITY_WITH_FLOOR_WARNING);
  await json(page, "**/api/proxy/capacity/planned-vs-actual?*", {
    organization_ref: ORG,
    as_of: "2026-12-30",
    from: "2027-01-01",
    months: 2,
    planned_basis: "active_claim",
    series: [],
  });
  await json(page, "**/api/proxy/service-floors?*", []);
  await json(page, "**/api/proxy/service-delivery?*", []);

  await page.goto("/capacity");
  await expect(page.getByTestId("service-floors-none")).toBeVisible();
  await expect(page.getByTestId("service-delivery-none")).toBeVisible();

  // Zero minimum FTE is refused client-side.
  await page.getByTestId("floor-service-ref").fill("service:ed-triage");
  await page.getByTestId("floor-pool").selectOption(POOL_PID);
  await page.getByTestId("floor-min-fte").fill("0");
  await page.getByTestId("save-floor").click();
  await expect(page.getByTestId("floor-validation-error")).toBeVisible();

  // 500 error shows panel ErrorNote.
  await page.unroute("**/api/proxy/service-floors?*");
  await page.route("**/api/proxy/service-floors?*", (route) =>
    route.fulfill({ status: 500, json: { error: "failed" } }),
  );
  await page.reload();
  await expect(page.getByTestId("service-floors-error")).toBeVisible();
});

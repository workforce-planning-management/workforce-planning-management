// Allocation signals (slack, critical-service conflicts, reallocation suggestions) and
// internal-first evidence panel on /capacity and /requisitions (WPM-T563, WPM-R259, WPM-D210).
import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import { base, json, ORG } from "./fixtures";

const OVER_POOL = "11111111-1111-4111-8111-111111111111";
const SLACK_POOL = "22222222-2222-4222-8222-222222222222";
const ROLE_PID = "33333333-3333-4333-8333-333333333333";

const CAPACITY = {
  organization_ref: ORG,
  from: "2027-01-01",
  months: ["2027-01-01"],
  constraint_pool: OVER_POOL,
  wip: { pool_pid: OVER_POOL, active: 2, limit: 2 },
  pools: [
    {
      pid: OVER_POOL,
      name: "Core Platform",
      operations_reservation_bp: 0,
      members: 1,
      over_months: 1,
      unknown_months: 0,
      below_floor_months: 1,
      demand_known: true,
      over_total_centi: 50,
      cells: [
        {
          month: "2027-01-01",
          supply_centi: 100,
          demand_centi: 150,
          proposed_centi: 0,
          own_balance_centi: -50,
          firm_partner_centi: 0,
          remaining_shortfall_centi: 50,
          status: "over",
          below_floor: true,
          partners: [],
        },
      ],
    },
    {
      pid: SLACK_POOL,
      name: "Data Services",
      operations_reservation_bp: 0,
      members: 2,
      over_months: 0,
      unknown_months: 0,
      below_floor_months: 0,
      demand_known: true,
      over_total_centi: 0,
      cells: [
        {
          month: "2027-01-01",
          supply_centi: 200,
          demand_centi: 50,
          proposed_centi: 0,
          own_balance_centi: 150,
          firm_partner_centi: 0,
          remaining_shortfall_centi: 0,
          status: "fits",
          below_floor: false,
          partners: [],
        },
      ],
    },
  ],
  derivation: "Signals test fixture.",
};

const SIGNALS = {
  organization_ref: ORG,
  from: "2027-01-01",
  months: ["2027-01-01"],
  slack_threshold_bp: 8000,
  pools: [
    {
      pool_pid: OVER_POOL,
      pool_name: "Core Platform",
      cells: [{ month: "2027-01-01", status: "no_slack", free_fte_centi: 0 }],
    },
    {
      pool_pid: SLACK_POOL,
      pool_name: "Data Services",
      cells: [{ month: "2027-01-01", status: "slack", free_fte_centi: 150 }],
    },
  ],
  critical_conflicts: [
    {
      pool_pid: OVER_POOL,
      pool_name: "Core Platform",
      month: "2027-01-01",
      service_ref: "service:core-auth",
      minimum_fte_centi: 50,
      claims: [
        {
          claim_pid: "c1",
          source_ref: "programme:alpha",
          fte_centi: 70,
        },
        {
          claim_pid: "c2",
          source_ref: "product:beta",
          fte_centi: 80,
        },
      ],
      combined_fte_centi: 150,
      standing: "below_floor",
      shortfall_centi: 100,
    },
  ],
  reallocation_suggestions: [
    {
      month: "2027-01-01",
      from_pool_pid: SLACK_POOL,
      from_pool_name: "Data Services",
      to_pool_pid: OVER_POOL,
      to_pool_name: "Core Platform",
      from_free_fte_centi: 150,
      qualified_member_count: 1,
      qualified_fte_centi: 100,
      to_shortfall_centi: 50,
      movable_fte_centi: 50,
      matched_skills: [{ skill_pid: "s1", min_proficiency: 3 }],
    },
  ],
  advisory:
    "Advisory signals with their evidence; never applied automatically.",
};

test("shows slack, critical conflicts, reallocation suggestions, and internal-first decision flow on /capacity", async ({
  page,
}) => {
  await base(page);
  await json(page, "**/api/proxy/role-profiles", [
    { pid: ROLE_PID, job_title: "Platform Lead" },
  ]);
  await json(page, "**/api/proxy/skills", []);
  await json(page, "**/api/proxy/capacity?*", CAPACITY);
  await json(page, "**/api/proxy/capacity/signals?*", SIGNALS);
  await json(page, "**/api/proxy/capacity/planned-vs-actual?*", {
    organization_ref: ORG,
    as_of: "2026-12-30",
    from: "2027-01-01",
    months: 1,
    planned_basis: "active_claim",
    series: [],
  });
  await json(page, "**/api/proxy/service-floors?*", []);
  await json(page, "**/api/proxy/service-delivery?*", []);
  await json(page, "**/api/proxy/capacity/internal-first/decisions?*", []);
  await json(page, "**/api/proxy/capacity/internal-first?*", {
    organization_ref: ORG,
    month: "2027-01-01",
    slack_threshold_bp: 8000,
    check: {
      kind: "partner_request",
      requested_fte_centi: 100,
      total_matching_slack_centi: 150,
      matching_pools: [
        {
          pool_pid: SLACK_POOL,
          pool_name: "Data Services",
          month: "2027-01-01",
          matching_fte_centi: 150,
        },
      ],
      reason_required: true,
    },
    advisory: "Internal-first evidence only.",
  });

  let recorded: Record<string, unknown> | null = null;
  await page.route(
    "**/api/proxy/capacity/internal-first/decisions",
    (route) => {
      if (route.request().method() === "POST") {
        recorded = route.request().postDataJSON();
        return route.fulfill({
          json: {
            pid: "44444444-4444-4444-8444-444444444444",
            organization_ref: ORG,
            request_kind: "partner_request",
            request_ref: "partner:acme",
            pool_pid: SLACK_POOL,
            role_profile_pid: null,
            month: "2027-01-01",
            requested_fte_centi: 100,
            matched_slack_centi: 150,
            decision: "proceed",
            reason: "Specialist hardware migration window",
            decided_at: "2026-12-30T15:00:00Z",
          },
        });
      }
      return route.continue();
    },
  );

  await page.goto("/capacity");

  await expect(page.getByTestId("signal-slack-row-0")).toContainText(
    "Data Services",
  );
  await expect(page.getByTestId("signal-conflict-row-0")).toContainText(
    "service:core-auth",
  );
  await expect(page.getByTestId("signal-conflict-row-0")).toContainText(
    "programme:alpha",
  );
  await expect(page.getByTestId("signal-suggestion-row-0")).toContainText(
    "0.50",
  );

  // Run internal-first check and record a decision with reason.
  await page.getByTestId("if-pool").selectOption(SLACK_POOL);
  await page.getByTestId("if-month").fill("2027-01");
  await page.getByTestId("if-fte").fill("1.0");
  await page.getByTestId("if-check-submit").click();

  await expect(page.getByTestId("if-check-result")).toContainText("1.50");
  await expect(page.getByTestId("if-match-0")).toContainText("Data Services");

  await page.getByTestId("if-request-ref").fill("partner:acme");
  await page
    .getByTestId("if-reason")
    .fill("Specialist hardware migration window");
  await page.getByTestId("if-decision-submit").click();

  await expect
    .poll(() => recorded)
    .toEqual({
      organization_ref: ORG,
      kind: "partner_request",
      request_ref: "partner:acme",
      pool_pid: SLACK_POOL,
      month: "2027-01-01",
      requested_fte_centi: 100,
      decision: "proceed",
      reason: "Specialist hardware migration window",
    });

  // WCAG 2 A/AA in light and dark themes.
  for (const theme of ["light", "dark"] as const) {
    await page.emulateMedia({ colorScheme: theme });
    await page.evaluate((t) => {
      localStorage.setItem("mxi.wpm.theme", t);
      document.documentElement.dataset.theme = t;
    }, theme);
    const axe = await new AxeBuilder({ page })
      .withTags(["wcag2a", "wcag2aa"])
      .analyze();
    expect(axe.violations, `allocation signals axe (${theme})`).toEqual([]);
  }
});

test("shows internal-first panel when creating a contractor requisition on /requisitions", async ({
  page,
}) => {
  await base(page);
  await json(page, "**/api/proxy/requisitions*", []);
  await json(page, "**/api/proxy/role-profiles", [
    { pid: ROLE_PID, job_title: "Platform Lead" },
  ]);
  await json(page, "**/api/proxy/capacity/internal-first/decisions?*", [
    {
      pid: "55555555-5555-4555-8555-555555555555",
      organization_ref: ORG,
      request_kind: "contractor_requisition",
      request_ref: null,
      pool_pid: null,
      role_profile_pid: ROLE_PID,
      month: "2027-01-01",
      requested_fte_centi: 100,
      matched_slack_centi: 0,
      decision: "use_internal",
      reason: null,
      decided_at: "2026-12-30T15:00:00Z",
    },
  ]);

  await page.goto("/requisitions");
  await expect(page.getByTestId("internal-first-panel")).toHaveCount(0);

  await page.getByTestId("req-basis").selectOption("contractor");
  await expect(page.getByTestId("internal-first-panel")).toBeVisible();
  await expect(page.getByTestId("if-decision-row-0")).toContainText(
    "Contractor requisition",
  );
});

test("handles empty signals, signals read error, internal-first validation, and history error", async ({
  page,
}) => {
  await base(page);
  await json(page, "**/api/proxy/role-profiles", [
    { pid: ROLE_PID, job_title: "Platform Lead" },
  ]);
  await json(page, "**/api/proxy/skills", []);
  await json(page, "**/api/proxy/capacity?*", CAPACITY);
  await json(page, "**/api/proxy/capacity/signals?*", {
    organization_ref: ORG,
    from: "2027-01-01",
    months: ["2027-01-01"],
    slack_threshold_bp: 8000,
    pools: [
      {
        pool_pid: OVER_POOL,
        pool_name: "Core Platform",
        cells: [
          { month: "2027-01-01", status: "unknown", free_fte_centi: null },
        ],
      },
    ],
    critical_conflicts: [],
    reallocation_suggestions: [],
    advisory: "Advisory only.",
  });
  await json(page, "**/api/proxy/capacity/planned-vs-actual?*", {
    organization_ref: ORG,
    as_of: "2026-12-30",
    from: "2027-01-01",
    months: 1,
    planned_basis: "active_claim",
    series: [],
  });
  await json(page, "**/api/proxy/service-floors?*", []);
  await json(page, "**/api/proxy/service-delivery?*", []);
  await json(page, "**/api/proxy/capacity/internal-first/decisions?*", []);
  await json(page, "**/api/proxy/capacity/internal-first?*", {
    organization_ref: ORG,
    month: "2027-01-01",
    slack_threshold_bp: 8000,
    check: {
      kind: "contractor_requisition",
      requested_fte_centi: 100,
      total_matching_slack_centi: 0,
      matching_pools: [],
      reason_required: false,
    },
    advisory: "Advisory only.",
  });

  await page.goto("/capacity");
  // The only pool-month is unknown: it is counted, and nothing says there is no slack (WPM-T883).
  await expect(page.getByTestId("signals-unknown")).toContainText("1");
  await expect(page.getByTestId("signals-no-slack")).toHaveCount(0);
  await expect(page.getByTestId("signals-no-conflicts")).toBeVisible();
  await expect(page.getByTestId("signals-no-suggestions")).toBeVisible();
  await expect(page.getByTestId("if-history-none")).toBeVisible();

  // Switch kind to contractor_requisition, trigger invalid FTE validation error, then run no-slack check.
  await page.getByTestId("if-kind").selectOption("contractor_requisition");
  await page.getByTestId("if-role").selectOption(ROLE_PID);
  await page.getByTestId("if-month").fill("2027-01");
  await page.getByTestId("if-fte").fill("0");
  await page.getByTestId("if-check-submit").click();
  await expect(page.getByTestId("if-validation-error")).toBeVisible();

  await page.getByTestId("if-fte").fill("1");
  await page.getByTestId("if-check-submit").click();
  await expect(page.getByTestId("if-check-result")).toContainText("0.00");

  // Reload with signals 500 and decisions 500 -> both show their ErrorNote.
  await page.unroute("**/api/proxy/capacity/signals?*");
  await page.route("**/api/proxy/capacity/signals?*", (r) =>
    r.fulfill({ status: 500, json: { error: "signals fail" } }),
  );
  await page.unroute("**/api/proxy/capacity/internal-first/decisions?*");
  await page.route("**/api/proxy/capacity/internal-first/decisions?*", (r) =>
    r.fulfill({ status: 500, json: { error: "decisions fail" } }),
  );
  await page.reload();
  await expect(page.getByTestId("signals-error")).toBeVisible();
  await expect(page.getByTestId("if-history-error")).toBeVisible();
});

// Targeted E2E branch coverage for metrics, pay-scales, capacity, and role profile detail (WPM-T803).
import { expect, test } from "@playwright/test";
import { base, json, ORG, stubRoles } from "./fixtures";

test("metrics page renders span of control, time to fill, insights list, and period apply", async ({
  page,
}) => {
  await base(page);
  await json(page, "**/api/proxy/workforce-intelligence/metrics*", {
    period: { from: "2026-01-01", to: "2026-06-30" },
    definitions: {
      headcount: "Active workers",
      starters: "Hires in period",
      leavers: "Leavers in period",
      turnover_rate: "Leavers over average headcount",
      span_of_control: "Direct reports per manager",
      time_to_fill: "Days from open to accepted",
    },
    headcount: { opening: 100, closing: 108, opening_date: "2026-01-01" },
    starters: 12,
    leavers: 4,
    turnover_rate: 0.038,
    span_of_control: { mean: 6.5, managers: 14, max: 11 },
    time_to_fill: { median_days: 28, mean_days: 31.5, requisitions: 9 },
  });
  await json(page, "**/api/proxy/workforce-intelligence/insights*", {
    insights: [
      {
        code: "headcount_shrinking",
        severity: "watch",
        params: { pct: 12, opening: 100, closing: 88 },
        observation: "Fallback obs",
        suggestion: "Fallback suggestion",
      },
      {
        code: "custom_untranslated_code",
        severity: "info",
        params: {},
        observation: "Server-provided observation",
        suggestion: "Server-provided suggestion",
      },
    ],
  });

  await page.goto("/metrics");
  await expect(page.getByTestId("metric-span")).toContainText("6.5");
  await expect(page.getByTestId("metric-timeToFill")).toContainText("28");
  await expect(page.getByTestId("insights-list")).toContainText("12%");
  await expect(page.getByTestId("insights-list")).toContainText(
    "Server-provided observation",
  );

  // Trigger apply button with date range.
  await page.getByTestId("metrics-from").fill("2026-01-01");
  await page.getByTestId("metrics-to").fill("2026-06-30");
  await page.getByTestId("metrics-apply").click();
  await expect(page.getByTestId("metrics-table")).toBeVisible();
});

test("pay-scales lookup renders closed band, all position kinds, and all progression kinds", async ({
  page,
}) => {
  await base(page);
  await json(page, "**/api/proxy/pay-scales", [
    {
      id: "national-2026-27",
      name: "National 2026-27",
      framework: "banded-pay",
      nation: "national",
      currency: "GBP",
      effective_from: "2026-04-01",
      uplift_tenths_percent: 33,
      source: "Pay Circular 2026",
      bands: ["1", "5"],
    },
  ]);
  await json(page, "**/api/proxy/pay-scales/national-2026-27", {
    id: "national-2026-27",
    name: "National 2026-27",
    framework: "banded-pay",
    nation: "national",
    currency: "GBP",
    effective_from: "2026-04-01",
    uplift_tenths_percent: 33,
    source: "Pay Circular 2026",
    minutes_per_week: 2250,
    bands: [
      {
        code: "1",
        closed: true,
        steps: [{ annual_minor: 2400000, years_to_next: null }],
      },
      {
        code: "5",
        closed: false,
        steps: [
          { annual_minor: 3000000, years_to_next: 2 },
          { annual_minor: 3500000, years_to_next: null },
        ],
      },
    ],
    allowances: [
      { code: "on_call", name: "On-call allowance", amount_minor: 15000 },
    ],
  });

  const responses = [
    {
      currency: "GBP",
      closed_to_new_entrants: true,
      position: { kind: "below_entry", shortfall_minor: 120000 },
      progression: { kind: "at_top" },
    },
    {
      currency: "GBP",
      closed_to_new_entrants: false,
      position: { kind: "between_steps", below_step: 1 },
      progression: { kind: "due", next_annual_minor: 3500000 },
    },
    {
      currency: "GBP",
      closed_to_new_entrants: false,
      position: { kind: "above_top", excess_minor: 250000 },
      progression: {
        kind: "not_yet",
        months_remaining: 8,
        next_annual_minor: 3500000,
      },
    },
  ];
  let idx = 0;
  await page.route("**/api/proxy/pay-scales/national-2026-27/position?*", (r) =>
    r.fulfill({ json: responses[idx++] }),
  );

  await page.goto("/pay-scales");
  await expect(page.getByTestId("pay-scale-table")).toBeVisible();

  await page.getByTestId("pay-salary").fill("22000");
  await page.getByTestId("pay-step").fill("1");
  await page.getByTestId("pay-months").fill("12");
  // Each answer is read in its own words (WPM-T886).
  const words = [
    [
      "Below the entry step by £1,200.",
      "On the top step: no further progression.",
    ],
    [
      "Between steps: above step 1, below the next.",
      "Eligible to move up now, to £35,000.",
    ],
    [
      "Above the top step by £2,500.",
      "Not yet eligible: 8 months to go, then £35,000.",
    ],
  ];
  for (const [position, progression] of words) {
    await page.getByTestId("pay-ask").click();
    await expect(page.getByTestId("pay-position")).toContainText(position);
    await expect(page.getByTestId("pay-progression")).toContainText(
      progression,
    );
  }
});

test("capacity page validates bad reservation/FTE, adds skill member, and shows unlimited WIP", async ({
  page,
}) => {
  const POOL = "11111111-1111-4111-8111-111111111111";
  const SKILL = "22222222-2222-4222-8222-222222222222";
  await base(page);
  await json(page, "**/api/proxy/role-profiles", []);
  await json(page, "**/api/proxy/skills", [{ pid: SKILL, name: "Rust" }]);
  await json(page, "**/api/proxy/capacity?*", {
    organization_ref: ORG,
    from: "2026-10-01",
    months: ["2026-10-01"],
    constraint_pool: POOL,
    wip: { pool_pid: POOL, active: 2, limit: null },
    pools: [
      {
        pid: POOL,
        name: "Systems",
        operations_reservation_bp: 500,
        members: 3,
        over_months: 0,
        unknown_months: 0,
        over_total_centi: 0,
        cells: [
          {
            month: "2026-10-01",
            supply_centi: 300,
            demand_centi: 100,
            proposed_centi: 0,
            own_balance_centi: 200,
            firm_partner_centi: 0,
            remaining_shortfall_centi: 0,
            partners: [],
            status: "fits",
          },
        ],
      },
    ],
    derivation: "Fixture",
  });
  await json(page, "**/api/proxy/capacity/planned-vs-actual?*", {
    organization_ref: ORG,
    as_of: "2026-10-01",
    from: "2026-10-01",
    months: 1,
    planned_basis: "active_claim",
    series: [],
  });
  let memberPayload: Record<string, unknown> | null = null;
  await page.route(`**/api/proxy/skill-pools/${POOL}/members`, (route) => {
    memberPayload = route.request().postDataJSON();
    return route.fulfill({ json: {} });
  });

  await page.goto("/capacity");
  await expect(page.getByTestId("constraint")).toContainText("Systems");

  // Add a skill-based pool member.
  await page.getByTestId("member-pool").selectOption(POOL);
  await page.locator('input[type="radio"][value="skill"]').check();
  await page
    .locator('[data-testid="manage-capacity"] select')
    .nth(1)
    .selectOption(SKILL);
  await page.getByTestId("add-member").click();
  await expect
    .poll(() => memberPayload)
    .toEqual({ skill_pid: SKILL, min_proficiency: 3 });

  // Bad reservation percentage and bad claim FTE trigger client-side validation error.
  await page.getByTestId("pool-name").fill("Bad Pool");
  await page.getByTestId("pool-reservation").fill("150");
  await page.getByTestId("create-pool").click();
  await expect(page.getByTestId("error")).toBeVisible();

  await page.getByTestId("claim-programme").fill("thing:p1");
  await page.getByTestId("claim-pool").selectOption(POOL);
  await page.getByTestId("claim-month").fill("2026-10");
  await page.getByTestId("claim-fte").fill("-1");
  await page.getByTestId("save-claim").click();
  await expect(page.getByTestId("error")).toBeVisible();
});

test("role profile detail renders framework attribution, wording, progression steps, and removes requirement", async ({
  page,
}) => {
  const R1 = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
  const S1 = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";
  await base(page);
  await stubRoles(page);
  await page.unroute(`**/api/proxy/role-profiles/${R1}`);
  await json(page, `**/api/proxy/role-profiles/${R1}`, {
    pid: R1,
    job_title: "Senior Support Agent",
    description: "Leads customer resolution.",
    source_ref: null,
    profession: "Operations",
    role_name: "Support",
    level_order: 2,
    framework: {
      name: "UK GDaD",
      licence: "OGL v3",
      attribution: "Crown copyright",
      scale_labels: "Awareness to Expert",
      note: "Mapped levels",
    },
    requirements: [
      {
        skill_pid: S1,
        skill: "Prompting",
        min_proficiency: 3,
        importance: "essential",
        note: "Framework guidance note.",
        native_description: "Writes clear prompts for complex workflows.",
      },
    ],
  });
  await page.unroute(`**/api/proxy/role-profiles/${R1}/progression`);
  await json(page, `**/api/proxy/role-profiles/${R1}/progression`, {
    profile: { pid: R1, job_title: "Senior Support Agent" },
    next: [
      {
        pid: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
        job_title: "Lead Support Agent",
        added: [{ skill: "Coaching", min_proficiency: 3 }],
        raised: [{ skill: "Prompting", from: 3, to: 4 }],
        unchanged: 1,
      },
    ],
  });
  let removed = false;
  await page.route(
    `**/api/proxy/role-profiles/${R1}/requirements/${S1}`,
    (route) => {
      if (route.request().method() === "DELETE") {
        removed = true;
        return route.fulfill({ json: {} });
      }
      return route.fallback();
    },
  );

  await page.goto("/roles");
  await expect(page.getByTestId("framework-attribution")).toContainText(
    "UK GDaD",
  );
  await expect(page.getByTestId("role-requirement-wording")).toContainText(
    "Writes clear prompts",
  );
  await expect(page.getByTestId("role-progression")).toContainText(
    "Lead Support Agent",
  );
  await page
    .getByTestId("role-requirements")
    .getByRole("button", { name: "Remove" })
    .click();
  await expect.poll(() => removed).toBe(true);
});

test("pay-gap edits a category, handles save/delete errors, and shows withheld and unknown indicators", async ({
  page,
}) => {
  const CAT = "11111111-1111-4111-8111-111111111111";
  await base(page);
  await json(page, "**/api/proxy/pay-categories?*", [
    {
      pid: CAT,
      organization_ref: ORG,
      name: "Engineering",
      basis: "Job evaluation 2026",
      job_titles: ["Engineer", "Senior Engineer"],
    },
  ]);
  await json(page, "**/api/proxy/pay-transparency/gap-report?*", {
    organization_ref: ORG,
    currency: "GBP",
    basis: { pay: "Annual base salary", variable: "All known workers" },
    derivation: "Pay gap test fixture.",
    reporting: null,
    report: {
      floor: 10,
      mean_gap: { status: "withheld" },
      mean_variable_gap: { status: "unknown", value: "no_workers" },
      median_gap: {
        status: "shown",
        value: { female_minor: 4000000, male_minor: 4200000, gap_bp: 476 },
      },
      median_variable_gap: { status: "withheld" },
      receiving_variable: { status: "withheld" },
      quartiles: [
        { status: "withheld" },
        { status: "unknown", value: "no_workers" },
        { status: "shown", value: { female_bp: 5000, male_bp: 5000 } },
        { status: "shown", value: { female_bp: 4000, male_bp: 6000 } },
      ],
      categories: [],
      exclusions: {
        no_sex_declared: { status: "under_floor" },
        sex_not_female_or_male: { status: "exactly", value: 0 },
        no_pay_recorded: { status: "exactly", value: 12 },
        variable_unknown: { status: "exactly", value: 40 },
        uncategorised: { status: "under_floor" },
      },
    },
  });
  await page.route(
    "**/api/proxy/pay-transparency/joint-assessment?*",
    (route) => route.fulfill({ status: 403, json: {} }),
  );

  let updated = false;
  await page.route(`**/api/proxy/pay-categories/${CAT}`, (route) => {
    if (route.request().method() === "PUT") {
      if (!updated) {
        updated = true;
        return route.fulfill({ json: {} });
      }
      return route.fulfill({ status: 422, json: { error: "bad" } });
    }
    return route.fulfill({ status: 500, json: { error: "cannot delete" } });
  });

  await page.goto("/pay-gap");
  await expect(page.getByTestId("pay-gap-indicators")).toBeVisible();
  await expect(page.getByTestId("by-category-none")).toBeVisible();

  // Edit and save category.
  await page.getByTestId("category-edit").click();
  await page.getByTestId("category-name").fill("Platform Engineering");
  await page.getByTestId("category-save").click();
  await expect.poll(() => updated).toBe(true);

  // Edit again -> trigger 422 save error, then cancel edit form.
  await page.getByTestId("category-edit").click();
  await page.getByTestId("category-save").click();
  await expect(page.getByTestId("category-error")).toBeVisible();
  await page.getByTestId("category-form").getByRole("button").nth(1).click();

  // Accept confirm dialog on delete -> trigger 500 delete error.
  page.once("dialog", (d) => void d.accept());
  await page.getByTestId("category-delete").click();
  await expect(page.getByTestId("category-error")).toBeVisible();
});

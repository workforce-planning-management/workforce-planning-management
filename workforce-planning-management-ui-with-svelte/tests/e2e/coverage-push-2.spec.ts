// Targeted E2E branch coverage for oversight, bargaining, change, allocations, and ESCO role seeding (WPM-T803).
import { expect, test } from "@playwright/test";
import { base, json, ORG, stubRoles } from "./fixtures";

const ORG2 = "organization:22222222-2222-4222-8222-222222222222";

test("oversight page covers derivations error, derived origin select, pack toggle & read failure, load error, and 403 write", async ({
  page,
}) => {
  await base(page);
  await page.route("**/api/proxy/oversight/derivations", (r) =>
    r.fulfill({ status: 500, json: { error: "derivations down" } }),
  );
  await json(page, "**/api/proxy/oversight/status?*", {
    organization_ref: ORG,
    as_of_month: "2026-10-01",
    basis: "Test basis.",
    current: null,
    criteria: [
      {
        criterion_pid: "c1",
        criterion: "Financial balance",
        measures: [],
      },
    ],
  });
  await json(page, "**/api/proxy/oversight/packs?*", {
    packs: [
      {
        pid: "pack1",
        as_of: "2026-10-02",
        month: "2026-10-01",
        withdrawn: null,
      },
    ],
  });
  let packCalls = 0;
  await page.route("**/api/proxy/oversight/packs/pack1", (r) => {
    packCalls += 1;
    if (packCalls === 1) {
      return r.fulfill({ status: 500, json: { error: "pack fail" } });
    }
    return r.fulfill({
      json: {
        pid: "pack1",
        as_of: "2026-10-02",
        month: "2026-10-01",
        withdrawn: null,
        pack: {
          oversight: {
            current: null,
            as_of_month: "2026-10-01",
            criteria: [],
          },
          capacity: { months: [], pools: [] },
          key_person: { single_points_of_failure: 0, skills: [] },
          governance: { senior_hours_per_month: 0, all_hours_per_month: 0 },
        },
      },
    });
  });
  await page.route("**/api/proxy/oversight/packs", (r) =>
    r.fulfill({ status: 403, json: { error: "forbidden" } }),
  );

  await page.goto("/oversight");
  await expect(page.getByTestId("no-position")).toBeVisible();

  // Switch measure origin to derived -> renders derivations select and derivations-error.
  await page.getByTestId("meas-origin").selectOption("derived");
  await expect(page.getByTestId("derivations-error")).toBeVisible();

  // First click on pack fails with 500 -> shows error; second click opens; third closes.
  const openBtn = page.getByTestId("pack").getByRole("button").first();
  await openBtn.click();
  await expect(page.getByTestId("error")).toBeVisible();
  await openBtn.click();
  await expect(page.getByTestId("pack-detail")).toBeVisible();
  await openBtn.click();
  await expect(page.getByTestId("pack-detail")).toHaveCount(0);

  // Freeze pack returns 403 -> notAllowed branch.
  await page.getByTestId("freeze").click();
  await expect(page.getByTestId("not-allowed")).toBeVisible();

  // Reload with oversight/status 500 -> load error branch.
  await page.unroute("**/api/proxy/oversight/status?*");
  await page.route("**/api/proxy/oversight/status?*", (r) =>
    r.fulfill({ status: 500, json: { error: "down" } }),
  );
  await page.reload();
  await expect(page.getByTestId("error")).toBeVisible();
});

test("bargaining page covers multi-org switch, empty states, under-floor pack, and error paths", async ({
  page,
}) => {
  await base(page);
  await page.unroute("**/api/proxy/me/organizations/scope");
  await json(page, "**/api/proxy/me/organizations/scope", [ORG, ORG2]);

  await page.route("**/api/proxy/recognised-bodies?*", (route) => {
    const url = route.request().url();
    if (url.includes(encodeURIComponent(ORG2))) {
      return route.fulfill({ json: { bodies: [] } });
    }
    return route.fulfill({
      json: {
        bodies: [
          {
            pid: "b1",
            name: "Staff Side",
            kind: "union",
            basis: "statutory",
            recognised_on: "2020-01-01",
            contact_role: "Lead rep",
            units: 1,
          },
        ],
      },
    });
  });

  let unitCalls = 0;
  await page.route("**/api/proxy/recognised-bodies/b1/units", (route) => {
    if (route.request().method() === "POST") {
      return route.fulfill({ status: 422, json: { error: "bad unit" } });
    }
    unitCalls += 1;
    if (unitCalls === 1) {
      return route.fulfill({ status: 500, json: { error: "units fail" } });
    }
    if (unitCalls === 2) {
      return route.fulfill({ json: { floor: 10, units: [] } });
    }
    return route.fulfill({
      json: {
        floor: 10,
        units: [
          {
            pid: "u1",
            name: "Small Team",
            department: "Ops",
            location: "Cardiff",
            employment_type: "permanent",
            job_title: "Nurse",
            coverage: { kind: "none" },
          },
        ],
      },
    });
  });
  await page.route(
    "**/api/proxy/recognised-bodies/b1/facility-time",
    (route) => {
      if (route.request().method() === "POST") {
        return route.fulfill({ status: 422, json: { error: "bad period" } });
      }
      return route.fulfill({ json: { periods: [], total_minutes: 0 } });
    },
  );
  let packCalls = 0;
  await page.route("**/api/proxy/bargaining-units/u1/information-pack", (r) => {
    packCalls += 1;
    if (packCalls === 1) {
      return r.fulfill({ status: 500, json: { error: "pack err" } });
    }
    return r.fulfill({
      json: {
        floor: 10,
        pack: {
          as_of: "2026-10-01",
          headcount: null,
          by_department: [],
          by_employment_type: [],
          by_pay_band: [],
          contingent: [],
          starters_last_year: { kind: "withheld" },
          leavers_last_year: { kind: "withheld" },
        },
        vacancies: { kind: "unknown" },
      },
    });
  });
  await page.route("**/api/proxy/recognised-bodies", (route) => {
    if (route.request().method() === "POST") {
      return route.fulfill({ status: 422, json: { error: "bad body" } });
    }
    return route.fallback();
  });

  await page.goto("/bargaining");
  await expect(page.getByTestId("bg-bodies")).toBeVisible();

  // 1st click: units read error.
  await page.getByTestId("bg-show-units").click();
  await expect(page.getByTestId("unit-error")).toBeVisible();

  // 2nd click: empty units state.
  await page.getByTestId("bg-show-units").click();
  await expect(page.getByTestId("bg-no-units")).toBeVisible();

  // 3rd click: unit with coverage "none", then pack error, then pack under floor.
  await page.getByTestId("bg-show-units").click();
  await expect(page.getByTestId("bg-units")).toBeVisible();
  await page.getByTestId("bg-pack").click();
  await expect(page.getByTestId("unit-error")).toBeVisible();
  await page.getByTestId("bg-pack").click();
  await expect(page.getByTestId("bg-pack-nothing")).toBeVisible();

  // Facility time write error + add unit write error + add body write error.
  await page.getByTestId("bg-fstart").fill("2026-01-01");
  await page.getByTestId("bg-fend").fill("2026-03-31");
  await page.getByTestId("bg-fminutes").fill("60");
  await page.getByTestId("bg-fadd").click();
  await expect(page.getByTestId("unit-error")).toBeVisible();

  await page.getByTestId("bg-unit-name").fill("Bad Unit");
  await page.getByTestId("bg-unit-add").click();
  await expect(page.getByTestId("unit-error")).toBeVisible();

  await page.getByTestId("bg-name").fill("Bad Body");
  await page.getByTestId("bg-date").fill("2026-01-01");
  await page.getByTestId("bg-role").fill("Chair");
  await page.getByTestId("bg-add").click();
  await expect(page.getByTestId("error")).toBeVisible();

  // Switch to second org -> empty bodies state.
  await page.getByTestId("bg-organization").selectOption(ORG2);
  await expect(page.getByTestId("bg-none")).toBeVisible();
});

test("change page covers empty roles/skills, declining skills, status transition, and error branches", async ({
  page,
}) => {
  await base(page);
  await json(page, "**/api/proxy/role-profiles", []);
  await json(page, "**/api/proxy/skills", []);
  await json(page, "**/api/proxy/change-initiatives", [
    {
      pid: "ch1",
      name: "AI Triage",
      kind: "ai_assistance",
      status: "draft",
      roles_affected: 0,
      skills_shifting: 0,
    },
  ]);
  await json(page, "**/api/proxy/change-initiatives/ch1", {
    pid: "ch1",
    name: "AI Triage",
    kind: "ai_assistance",
    status: "draft",
    role_impacts: [],
    skill_shifts: [],
  });
  await json(page, "**/api/proxy/change-initiatives/ch1/readiness", {
    affected_workers: 5,
    reskill_plan_coverage: {
      numerator: 2,
      denominator: 5,
      percent: 40,
    },
    bar: 3,
    roles: [],
    rising_skills: [],
    declining_skills: ["Manual filing"],
    derivation: "Fixture readiness",
  });
  await page.route("**/api/proxy/change-initiatives/ch1/status", (r) =>
    r.fulfill({ status: 422, json: { error: "cannot transition" } }),
  );

  await page.goto("/change");
  await expect(page.getByTestId("change-roles")).toBeVisible();
  await expect(page.getByTestId("change-skills")).toBeVisible();
  await expect(page.getByText("Manual filing")).toBeVisible();

  // Click status transition button -> exercises run() catch branch.
  await page.getByRole("button", { name: "Mark active" }).click();
  await expect(page.getByTestId("error")).toBeVisible();

  // Reload with empty initiatives list + failed role profiles read.
  await page.unroute("**/api/proxy/role-profiles");
  await page.route("**/api/proxy/role-profiles", (r) =>
    r.fulfill({ status: 500, json: { error: "roles down" } }),
  );
  await page.unroute("**/api/proxy/change-initiatives");
  await json(page, "**/api/proxy/change-initiatives", []);
  await page.reload();
  await expect(page.getByTestId("error")).toBeVisible();
});

test("allocations page covers all four signals, multi-org empty state, assignment error, and write error", async ({
  page,
}) => {
  await base(page);
  await page.unroute("**/api/proxy/me/organizations/scope");
  await json(page, "**/api/proxy/me/organizations/scope", [ORG, ORG2]);

  await page.route("**/api/proxy/allocations?*", (route) => {
    if (route.request().url().includes(encodeURIComponent(ORG2))) {
      return route.fulfill({ json: [] });
    }
    return route.fulfill({
      json: [
        {
          worker_pid: "w1",
          display_name: "Alex Taylor",
          allocations: [],
          months: [
            {
              month: "2027-01-01",
              standing: "known",
              contracted_centi: 100,
              allocated_centi: 120,
              available_centi: 100,
              tentative_centi: 0,
              signals: [
                { kind: "over_allocated", by_centi: 20 },
                { kind: "leave_clash", short_centi: 30 },
                { kind: "available", free_centi: 40 },
                { kind: "assignment_over_allocated", by_centi: 10 },
              ],
            },
            {
              month: "2027-02-01",
              standing: "unknown",
              contracted_centi: 100,
              allocated_centi: 0,
              available_centi: 0,
              tentative_centi: 0,
              signals: [],
            },
          ],
        },
      ],
    });
  });

  let assignCalls = 0;
  await page.route("**/api/proxy/workers/w1/assignments", (r) => {
    assignCalls += 1;
    if (assignCalls === 1) {
      return r.fulfill({ status: 500, json: { error: "assignments err" } });
    }
    return r.fulfill({
      json: {
        assignments: [
          {
            pid: "as1",
            job_title: "Nurse",
            fte_percent: 100,
            current: true,
          },
        ],
      },
    });
  });
  await page.route("**/api/proxy/workers/w1/allocations", (r) =>
    r.fulfill({ status: 422, json: { error: "overlap" } }),
  );

  await page.goto("/allocations");
  await expect(page.getByTestId("allocations-grid")).toBeVisible();

  // Select person -> 1st assignment fetch fails; reselect -> succeeds, then submit confirmed allocation -> write error.
  await page.getByTestId("allocation-person").selectOption("w1");
  await expect(page.getByTestId("allocations-page-error")).toBeVisible();
  await page.getByTestId("allocation-person").selectOption("");
  await page.getByTestId("allocation-person").selectOption("w1");
  await page.getByTestId("allocation-source").fill("programme:alpha");
  await page.getByTestId("allocation-from").fill("2027-01");
  await page.getByTestId("allocation-to").fill("2027-02");
  await page.getByTestId("allocation-confirmed").check();
  await page.getByTestId("allocation-add").click();
  await expect(page.getByTestId("allocations-page-error")).toBeVisible();

  // Switch org -> empty state.
  await page.getByTestId("allocations-organization").selectOption(ORG2);
  await expect(page.getByTestId("allocations-empty")).toBeVisible();
});

test("ESCO role seeding covers search error, occupation read error, custom title seed, and seed error", async ({
  page,
}) => {
  await base(page);
  await stubRoles(page);
  await page.unroute("**/api/proxy/capability-frameworks");
  await json(page, "**/api/proxy/capability-frameworks", [
    {
      slug: "esco",
      name: "ESCO",
      source_url: null,
      licence: null,
      attribution: null,
      scale_max: 5,
      scale_labels: null,
      imported_on: "2026-10-01",
      note: null,
      profiles: 0,
      roles: 0,
    },
  ]);

  let searchCalls = 0;
  await page.route("**/api/proxy/esco/occupations?*", (r) => {
    searchCalls += 1;
    if (searchCalls === 1) {
      return r.fulfill({ status: 500, json: { error: "esco down" } });
    }
    return r.fulfill({
      json: [
        {
          uri: "http://data.europa.eu/esco/occupation/1",
          label: "Clinical Analyst",
          isco_code: "2269",
          essential_skills: 1,
          optional_skills: 1,
        },
      ],
    });
  });

  let occCalls = 0;
  await page.route("**/api/proxy/esco/occupation?*", (r) => {
    occCalls += 1;
    if (occCalls === 1) {
      return r.fulfill({ status: 500, json: { error: "occ fail" } });
    }
    return r.fulfill({
      json: {
        uri: "http://data.europa.eu/esco/occupation/1",
        label: "Clinical Analyst",
        isco_code: "2269",
        description: "Analyses clinical pathways.",
        skills: [
          {
            uri: "s1",
            label: "Data quality",
            relation: "essential",
            catalogue_skill_pid: "sk1",
          },
        ],
      },
    });
  });

  let seedCalls = 0;
  await page.route("**/api/proxy/role-profiles/from-esco", (r) => {
    seedCalls += 1;
    if (seedCalls === 1) {
      return r.fulfill({ status: 422, json: { error: "seed fail" } });
    }
    return r.fulfill({ json: { pid: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa" } });
  });

  await page.goto("/roles");
  await page.getByTestId("esco-query").fill("clinical");
  await page.getByTestId("esco-search").click();
  await expect(page.getByTestId("error")).toBeVisible();

  await page.getByTestId("esco-search").click();
  await expect(page.getByTestId("esco-hits")).toBeVisible();

  // First pick fails; second opens form.
  await page.getByTestId("esco-hits").getByRole("button").first().click();
  await expect(page.getByTestId("error")).toBeVisible();
  await page.getByTestId("esco-hits").getByRole("button").first().click();
  await expect(page.getByTestId("esco-create")).toBeVisible();

  // First seed fails; second succeeds with custom title.
  await page.getByTestId("esco-create").click();
  await expect(page.getByTestId("error")).toBeVisible();
  await page
    .locator('input[placeholder="Clinical Analyst"]')
    .fill("Lead Clinical Analyst");
  await page.getByTestId("esco-create").click();
  await expect(page.getByTestId("esco-create")).toHaveCount(0);
});

test("decision-gates covers multi-org switch, empty bodies, check error, and create error", async ({
  page,
}) => {
  await base(page);
  await page.unroute("**/api/proxy/me/organizations/scope");
  await json(page, "**/api/proxy/me/organizations/scope", [ORG, ORG2]);

  await page.route("**/api/proxy/decision-gates?*", (r) => {
    if (r.request().url().includes(encodeURIComponent(ORG2))) {
      return r.fulfill({ json: { changes: ["other"], gates: [] } });
    }
    return r.fulfill({
      json: {
        changes: ["other"],
        gates: [
          {
            pid: "g1",
            change_kind: "other",
            body_pid: "b1",
            note: "Review with rep",
          },
        ],
      },
    });
  });
  await page.route("**/api/proxy/recognised-bodies?*", (r) => {
    if (r.request().url().includes(encodeURIComponent(ORG2))) {
      return r.fulfill({ json: { bodies: [] } });
    }
    return r.fulfill({ json: { bodies: [{ pid: "b1", name: "Union A" }] } });
  });
  await page.route("**/api/proxy/decision-gates/check?*", (r) =>
    r.fulfill({ status: 500, json: { error: "check fail" } }),
  );
  await page.route("**/api/proxy/decision-gates", (r) => {
    if (r.request().method() === "POST") {
      return r.fulfill({ status: 422, json: { error: "bad gate" } });
    }
    return r.fallback();
  });

  await page.goto("/decision-gates");
  await expect(page.getByTestId("dg-gates")).toBeVisible();

  await page.getByTestId("dg-check").click();
  await expect(page.getByTestId("error")).toBeVisible();

  await page.getByTestId("dg-note").fill("Duplicate gate");
  await page.getByTestId("dg-add").click();
  await expect(page.getByTestId("error")).toBeVisible();

  await page.getByTestId("dg-organization").selectOption(ORG2);
  await expect(page.getByTestId("dg-need-body")).toBeVisible();
});

test("pay-range covers withheld/unknown penetration, unknown cell, empty grouping, and no-org", async ({
  page,
}) => {
  await base(page);
  await json(page, "**/api/proxy/reports/pay-range?*", {
    currency: "GBP",
    basis: "Snapshot",
    derivation: "Band midpoints.",
    report: {
      floor: 10,
      excluded: {
        no_pay: { kind: "under_floor" },
        no_band: { kind: "exactly", workers: 0 },
      },
      overall: { kind: "unknown", reason: "no_pay" },
      groupings: [
        {
          by: "band",
          groups: [
            {
              key: "Band 5",
              figure: {
                kind: "shown",
                value: {
                  workers: 12,
                  compa_mean_bp: 10100,
                  penetration: { kind: "withheld" },
                },
              },
              outlier: { kind: "above", delta_bp: 1200 },
            },
            {
              key: "Band 6",
              figure: {
                kind: "shown",
                value: {
                  workers: 11,
                  compa_mean_bp: 9500,
                  penetration: { kind: "unknown", reason: "no_width" },
                },
              },
              outlier: { kind: "below", delta_bp: 800 },
            },
            {
              key: "Band 7",
              figure: { kind: "unknown", reason: "no_pay" },
              outlier: { kind: "unknown" },
            },
          ],
        },
        {
          by: "department",
          groups: [],
        },
      ],
    },
  });

  await page.goto("/pay-range");
  await expect(page.getByTestId("pay-range-overall")).toContainText(
    "No pay and band to compare",
  );
  await expect(
    page.getByTestId("pay-range-no-groups-department"),
  ).toBeVisible();

  // Withheld and unknown are words, never a figure (WPM-T886).
  const cells = (band: string) =>
    page.getByTestId("pay-range-row").filter({ hasText: band }).locator("td");
  await expect(cells("Band 5").nth(3)).toHaveText("Withheld");
  await expect(cells("Band 6").nth(3)).toHaveText(
    "The band has one rate, so no range",
  );
  await expect(cells("Band 7").nth(1)).toHaveText("No pay and band to compare");

  await page.unroute("**/api/proxy/me/organizations/scope");
  await json(page, "**/api/proxy/me/organizations/scope", []);
  await page.reload();
  await expect(page.getByTestId("no-organization")).toBeVisible();
});

test("me/payslips covers print, closed query, and query submission error", async ({
  page,
}) => {
  await base(page);
  await page.addInitScript(() => {
    window.print = () => {};
  });
  await json(page, "**/api/proxy/me/payslips*", {
    year_to_date: null,
    payslips: [
      {
        pid: "slip1",
        period_start: "2026-10-01",
        period_end: "2026-10-31",
        currency: "GBP",
        gross_minor: 300000,
        statutory_overtime_minor: 15000,
        deductions: [{ label: "Tax", amount_minor: 50000 }],
        net_minor: 265000,
        query: {
          open: false,
          raised_on: "2026-11-01",
          closed_on: "2026-11-03",
        },
      },
    ],
  });
  await page.route("**/api/proxy/payslips/slip1/query", (r) =>
    r.fulfill({ status: 422, json: { error: "already closed" } }),
  );

  await page.goto("/me/payslips");
  await expect(page.getByTestId("payslip-query")).toBeVisible();
  await page.getByTestId("payslip-print").click();
  await page.getByTestId("payslip-query-open").click();
  await page
    .getByTestId("payslip-query-comment")
    .fill("Checking overtime line");
  await page.getByTestId("payslip-query-send").click();
  await expect(page.getByTestId("error")).toBeVisible();
});

test("me/goals covers no-manager notice and team report-gaps/propose toggles", async ({
  page,
}) => {
  await base(page);
  await json(page, "**/api/proxy/workers/*/goals*", {
    worker_pid: "11111111-1111-4111-8111-111111111111",
    has_manager: false,
    goals: [
      {
        goal: {
          pid: "g1",
          worker_pid: "11111111-1111-4111-8111-111111111111",
          title: "Complete safety module",
          description: "Mandatory",
          period_start: "2026-01-01",
          period_end: "2026-12-31",
          skill_pid: null,
          plan_item_pid: null,
          aligns_to: null,
          status: "proposed",
          proposed_by: "worker",
        },
        measures: [],
        check_ins: [],
      },
    ],
  });
  await json(page, "**/api/proxy/me/team-goals", {
    team: [
      {
        worker_pid: "w-rep",
        display_name: "Sam Patel",
        goals: [],
      },
    ],
  });
  await json(page, "**/api/proxy/me/course-requests*", []);
  await json(page, "**/api/proxy/me/team-course-requests*", { waiting: [] });
  await json(page, "**/api/proxy/workers/w-rep/skill-gaps*", {
    worker_pid: "w-rep",
    gaps: [],
  });
  await json(page, "**/api/proxy/workers/w-rep/goals", { pid: "g2" });

  await page.goto("/me/goals");
  await expect(page.getByTestId("goals-no-manager")).toBeVisible();

  const gaps = page.getByTestId("report-gaps");
  await gaps.locator("summary").first().click();
  await expect(gaps).toHaveAttribute("open", "");
  await gaps.locator("summary").first().click();

  const propose = page.getByTestId("report-propose");
  await propose.locator("summary").first().click();
  await expect(propose).toHaveAttribute("open", "");
  await propose.locator("summary").first().click();
});

test("separation panel covers all separation reason words and save error", async ({
  page,
}) => {
  await base(page);
  await json(page, "**/api/proxy/movements/mov1", {
    pid: "mov1",
    kind: "leaver",
    status: "open",
    worker_pid: "w1",
    worker_name: "Alex Taylor",
    department: "engineering",
    job_title: "Engineer",
    organization_ref: ORG,
    effective_on: "2026-12-31",
    reason: "redundancy",
    notes: null,
    completed_at: null,
    progress: { closed: 0, total: 0, overdue: 0 },
    items: [],
  });
  await json(page, "**/api/proxy/movements/mov1/handover", {
    last_day: "2026-12-31",
    remaining: 0,
    counts: {},
    items: [],
  });
  await json(page, "**/api/proxy/movements/mov1/handover/actions", []);

  for (const [reason_code, word] of [
    ["resignation", "Resignation"],
    ["redundancy", "Redundancy"],
    ["retirement", "Retirement"],
    ["end_of_contract", "End of contract"],
    ["dismissal", "Dismissal"],
    ["other", "Other"],
  ]) {
    await page.unroute("**/api/proxy/movements/mov1/separation-record");
    await page.route(
      "**/api/proxy/movements/mov1/separation-record",
      (route) => {
        if (route.request().method() === "PUT") {
          return route.fulfill({
            status: 422,
            json: { error: "bad pay date" },
          });
        }
        return route.fulfill({
          json: {
            movement_pid: "mov1",
            worker_pid: "w1",
            last_day: "2026-12-31",
            reason_code,
            final_pay_on: null,
            pay_summary_ref: null,
            missing: ["final_pay_on", "pay_summary_ref"],
          },
        });
      },
    );
    await page.goto("/movements/mov1");
    await expect(page.getByTestId("separation-reason")).toHaveText(
      `Reason: ${word}`,
    );
  }
  await page.getByTestId("separation-save").click();
  await expect(page.getByTestId("separation-error")).toBeVisible();
});

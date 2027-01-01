// Contingent workforce (WPM-T143): the HR aggregate view at /contingent, and the engagement panel on a
// worker. The API is stubbed per test; an unstubbed /api/proxy call 404s loudly. Screenshots go to
// test-results/ (light and dark, desktop and phone) and should be looked at.

import { checkPhonePanel, signIn, useTheme } from "./support";
import { expect, test, type Page } from "@playwright/test";

async function stubSession(page: Page) {
  await signIn(page);
  await page.route("**/api/proxy/**", (route) =>
    route.fulfill({ status: 404, body: "unstubbed: " + route.request().url() }),
  );
  await page.route("**/api/proxy/me/organizations", (route) =>
    route.fulfill({ json: [] }),
  );
  await page.route("**/api/proxy/me/organizations/scope", (route) =>
    route.fulfill({ json: [] }),
  );
}

const WORKER = {
  pid: "11111111-1111-4111-8111-111111111111",
  person_ref: "person:22222222-2222-4222-8222-222222222222",
  upstream_worker_ref: null,
  organization_ref: "organization:33333333-3333-4333-8333-333333333333",
  worker_number: "C-0042",
  display_name: "Test Worker 042",
  status: "active",
  employment_type: "contractor",
  fte_percent: 100,
  department: "engineering",
  job_title: "Engineer",
  location: null,
  manager_pid: null,
  salary_minor: null,
  salary_currency: null,
  hired_on: "2026-01-05",
  terminated_on: null,
  engagement_ends_on: "2026-12-31",
};

const VIEW = {
  small_group_floor: 10,
  headcount: 120,
  fte: 111.5,
  contractor_percent_of_fte: 8.3,
  fixed_term_percent_of_fte: 12.5,
  departments_shown: false,
  by_department: [],
  funding_ends: [
    { month: "already_ended", people: 0, fte: 0 },
    { month: "2026-10", people: null, fte: null },
    { month: "2026-11", people: 14, fte: 12.5 },
  ],
  trend: {
    status: "insufficient_history",
    points: [],
    dates_left_out_without_split: 2,
    dates_left_out_below_floor: 0,
  },
  engagements: {
    ending_within_30_calendar_days: 12,
    ending_31_to_60_calendar_days: null,
    ending_61_to_90_calendar_days: 0,
    past_end_with_no_decision: null,
    extended_more_than: { times: 2, people: 0 },
    contractors_engaged_longer_than: { calendar_months: 24, people: 11 },
    note: "",
  },
  derivation: "",
};

const ROLLUP = {
  small_group_floor: 10,
  withheld_programmes: 2,
  programmes: [
    {
      programme: "thing:aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
      months: [
        {
          month: "2026-10",
          funded_fte: 14,
          contractor_percent_of_fte: 21.4,
          fixed_term_percent_of_fte: 14.3,
          engagements_ending: null,
          funding_ending: 0,
        },
        {
          month: "2026-11",
          funded_fte: null,
          contractor_percent_of_fte: null,
          fixed_term_percent_of_fte: null,
          engagements_ending: 10,
          funding_ending: 10,
        },
      ],
    },
  ],
  derivation: "",
};

// One worker for this file: it loads the worker page (about forty stubbed requests) several times, and
// running those beside the rest of the suite starved the dashboard specs of time.
test.describe.configure({ mode: "serial" });

test.describe("contingent workforce", () => {
  test.beforeEach(async ({ page }) => {
    await stubSession(page);
  });

  async function stubView(page: Page) {
    await page.route(
      "**/api/proxy/workforce-intelligence/contingent",
      (route) => route.fulfill({ json: VIEW }),
    );
    await page.route(
      "**/api/proxy/workforce-intelligence/programmes",
      (route) => route.fulfill({ json: ROLLUP }),
    );
  }

  test("shows the shares, withholds small counts rather than showing 0, and names no one until asked", async ({
    page,
  }) => {
    await stubView(page);
    const asked: string[] = [];
    await page.route("**/api/proxy/engagements/contingent-list**", (route) => {
      asked.push(new URL(route.request().url()).searchParams.get("list") ?? "");
      return route.fulfill({
        json: {
          list: "ending_within_30",
          people: [
            {
              worker_pid: WORKER.pid,
              worker_number: "C-0042",
              department: "engineering",
              employment_type: "contractor",
              hired_on: "2026-01-05",
              engagement_ends_on: "2026-10-20",
              extensions: 0,
              decision_recorded: false,
            },
          ],
        },
      });
    });
    await page.goto("/contingent");
    await expect(page.locator("h1")).toHaveText("Contingent workforce");
    await expect(page.getByTestId("share-contractor")).toHaveText("8.3%");
    await expect(page.getByTestId("share-fixed-term")).toHaveText("12.5%");
    // A count of 1–9 is withheld — shown as such, never as 0 — and a real zero is shown as 0.
    await expect(page.getByTestId("figure-ending_within_30-count")).toHaveText(
      "12",
    );
    await expect(page.getByTestId("figure-ending_31_to_60-count")).toHaveText(
      "withheld",
    );
    await expect(page.getByTestId("figure-ending_61_to_90-count")).toHaveText(
      "0",
    );
    await expect(
      page.getByTestId("figure-past_end_undecided-count"),
    ).toHaveText("withheld");
    // Departments are withheld, and the trend says it has too little history.
    await expect(page.getByTestId("departments-withheld")).toBeVisible();
    await expect(page.getByTestId("trend-insufficient")).toBeVisible();
    // Nobody is named until a person asks, and the ask is for one list.
    await expect(page.getByTestId("contingent-who")).toHaveCount(0);
    await page.getByTestId("show-ending_within_30").click();
    await expect(page.getByTestId("contingent-who-table")).toContainText(
      "C-0042",
    );
    await expect(page.getByTestId("contingent-who-table")).not.toContainText(
      "Test Worker",
    );
    expect(asked).toEqual(["ending_within_30"]);
    await page.getByTestId("show-ending_within_30").click();
    await expect(page.getByTestId("contingent-who")).toHaveCount(0);
    // Programmes: a small month is withheld, and smaller programmes are counted, not shown.
    await expect(page.getByTestId("programmes-withheld")).toContainText("2");
    const programme = page.getByTestId("contingent-programmes");
    await expect(programme).toContainText("withheld");
    await expect(programme).toContainText("14.00");
    await expect(programme).toContainText("Oct 2026");
    await expect(page.getByTestId("contingent-funding")).toContainText(
      "Nov 2026",
    );
  });

  test("withholding all small programmes is different from having none (WPM-R83)", async ({
    page,
  }) => {
    await stubView(page);
    await page.route(
      "**/api/proxy/workforce-intelligence/programmes",
      (route) => route.fulfill({ json: { ...ROLLUP, programmes: [] } }),
    );
    await page.goto("/en-001/contingent");
    await expect(page.getByTestId("programmes-withheld")).toContainText(
      "2 smaller programmes",
    );
    await expect(page.getByTestId("programmes-none")).toHaveCount(0);
  });

  test("a failed programme report leaves funding visible and retries only that report (WPM-R86)", async ({
    page,
  }) => {
    let funding = 0;
    let programmes = 0;
    await page.route(
      "**/api/proxy/workforce-intelligence/contingent",
      (route) => {
        funding++;
        return route.fulfill({ json: VIEW });
      },
    );
    await page.route(
      "**/api/proxy/workforce-intelligence/programmes",
      (route) =>
        route.fulfill(
          ++programmes === 1 ? { status: 503, json: {} } : { json: ROLLUP },
        ),
    );
    await page.goto("/en-001/contingent");
    await expect(page.getByTestId("contingent-funding")).toContainText("12.50");
    await expect(page.getByTestId("programmes-none")).toHaveCount(0);
    await page.getByTestId("programmes-retry").click();
    await expect(page.getByTestId("contingent-programmes")).toContainText(
      "14.00",
    );
    expect([funding, programmes]).toEqual([1, 2]);
  });

  test("late answers cannot replace a reopened audited list or another list (WPM-R86)", async ({
    page,
  }) => {
    await stubView(page);
    let release!: () => void;
    const pending = new Promise<void>((resolve) => {
      release = resolve;
    });
    let reads = 0;
    await page.route(
      "**/api/proxy/engagements/contingent-list**",
      async (route) => {
        const generation = ++reads;
        if (generation === 1) await pending;
        return route.fulfill({
          json: {
            people: [
              {
                worker_pid: WORKER.pid,
                worker_number: generation === 1 ? "C-OLD" : "C-NEW",
                department: "Ward",
                employment_type: "contractor",
                engagement_ends_on: null,
              },
            ],
          },
        });
      },
    );
    await page.goto("/en-001/contingent");
    const show = page.getByTestId("show-ending_within_30");
    await show.click();
    await expect.poll(() => reads).toBe(1);
    await show.click();
    await show.click();
    const list = page.getByTestId("contingent-who-table");
    await expect(list).toContainText("C-NEW");
    const old = page.waitForResponse(
      "**/api/proxy/engagements/contingent-list**",
    );
    release();
    await (await old).finished();
    await page.getByTestId("show-conversions").click();
    await expect(
      page.getByTestId("contingent-conversions").getByRole("alert"),
    ).toBeVisible();
    await expect(list).toContainText("C-NEW");
    await expect(list).not.toContainText("C-OLD");
    expect(reads).toBe(2);
  });

  test("the programme report survives a failed or retried workforce read (WPM-R86)", async ({
    page,
  }) => {
    let reads = 0;
    let programmes = 0;
    await page.route(
      "**/api/proxy/workforce-intelligence/contingent",
      (route) =>
        route.fulfill(
          ++reads === 1 ? { status: 503, json: {} } : { json: VIEW },
        ),
    );
    await page.route(
      "**/api/proxy/workforce-intelligence/programmes",
      (route) => {
        programmes++;
        return route.fulfill({ json: ROLLUP });
      },
    );
    await page.goto("/en-001/contingent");
    await expect(page.getByTestId("contingent-programmes")).toContainText(
      "14.00",
    );
    await expect(page.getByTestId("error")).toBeVisible();
    await expect(page.getByTestId("contingent-share")).toHaveCount(0);
    await page.getByTestId("contingent-retry").click();
    await expect(page.getByTestId("contingent-share")).toBeVisible();
    expect([reads, programmes]).toEqual([2, 1]);
  });

  test("a failed or hidden conversion list never claims there are no plans (WPM-R86)", async ({
    page,
  }) => {
    await stubView(page);
    let reads = 0;
    await page.route("**/api/proxy/conversion-plans?limit=500", (route) => {
      reads++;
      if (reads === 1) return route.fulfill({ status: 503, json: {} });
      return route.fulfill({
        json:
          reads === 2
            ? [{ ...WORKER, worker_pid: WORKER.pid, flags: [], plan: null }]
            : [],
      });
    });
    await page.goto("/en-001/contingent");
    const show = page.getByTestId("show-conversions");
    const none = page.getByTestId("conversions-none");
    await show.click();
    await expect(page.getByTestId("conversions-retry")).toBeVisible();
    await expect(none).toHaveCount(0);
    await page.getByTestId("conversions-retry").click();
    await expect(page.getByTestId("conversion-table")).toContainText(
      WORKER.worker_number,
    );
    await show.click();
    await expect(page.getByTestId("contingent-conversions")).not.toContainText(
      WORKER.worker_number,
    );
    await show.click();
    await expect(none).toBeVisible();
    expect(reads).toBe(3);
  });

  test("a late refusal from a closed list cannot hide a different result (WPM-R86)", async ({
    page,
  }) => {
    await stubView(page);
    let finish!: () => void;
    const held = new Promise<void>((resolve) => {
      finish = resolve;
    });
    let asked = false;
    await page.route(
      "**/api/proxy/engagements/contingent-list**",
      async (route) => {
        if (route.request().url().includes("ending_within_30")) {
          asked = true;
          await held;
          return route.fulfill({ status: 503, json: {} });
        }
        return route.fulfill({ json: { people: [] } });
      },
    );
    await page.goto("/en-001/contingent");
    await page.getByTestId("show-ending_within_30").click();
    await expect.poll(() => asked).toBe(true);
    await page.getByTestId("show-ending_61_to_90").click();
    const result = page.getByTestId("contingent-who");
    await expect(result).toContainText("Nobody.");
    const old = page.waitForResponse(
      "**/api/proxy/engagements/contingent-list**",
    );
    finish();
    await (await old).finished();
    await page.getByTestId("show-conversions").click();
    await expect(page.getByTestId("conversions-retry")).toBeVisible();
    await expect(result).toContainText("Nobody.");
    await expect(result.getByRole("alert")).toHaveCount(0);
  });

  test("a failed list needs an explicit retry before it can say nobody (WPM-R86)", async ({
    page,
  }) => {
    await stubView(page);
    let reads = 0;
    await page.route("**/api/proxy/engagements/contingent-list**", (route) =>
      route.fulfill(
        ++reads === 1 ? { status: 503, json: {} } : { json: { people: [] } },
      ),
    );
    await page.goto("/en-001/contingent");
    await page.getByTestId("show-ending_61_to_90").click();
    const list = page.getByTestId("contingent-who");
    await expect(list.getByRole("alert")).toBeVisible();
    await expect(list).not.toContainText("Nobody.");
    expect(reads).toBe(1);
    await page.getByTestId("people-retry").click();
    await expect(list).toContainText("Nobody.");
    expect(reads).toBe(2);
  });

  test("a trend is drawn from the points when there is enough history", async ({
    page,
  }) => {
    await page.route(
      "**/api/proxy/workforce-intelligence/contingent",
      (route) =>
        route.fulfill({
          json: {
            ...VIEW,
            departments_shown: true,
            by_department: [
              {
                department: "engineering",
                headcount: 60,
                contractor_percent_of_fte: 10,
                fixed_term_percent_of_fte: 5,
              },
            ],
            trend: {
              status: "ok",
              points: [
                {
                  as_of: "2026-01-01",
                  contractor_percent_of_fte: 7.5,
                  fixed_term_percent_of_fte: 12,
                },
                {
                  as_of: "2026-03-01",
                  contractor_percent_of_fte: 8,
                  fixed_term_percent_of_fte: 12.2,
                },
                {
                  as_of: "2026-05-01",
                  contractor_percent_of_fte: 8.3,
                  fixed_term_percent_of_fte: 12.5,
                },
              ],
              dates_left_out_without_split: 0,
              dates_left_out_below_floor: 0,
            },
          },
        }),
    );
    await page.route(
      "**/api/proxy/workforce-intelligence/programmes",
      (route) =>
        route.fulfill({
          json: { ...ROLLUP, withheld_programmes: 0, programmes: [] },
        }),
    );
    await page.goto("/contingent");
    await expect(page.getByTestId("trend-table")).toContainText("1 May 2026");
    await expect(page.getByTestId("contingent-departments")).toContainText(
      "engineering",
    );
    await expect(page.getByTestId("programmes-none")).toBeVisible();
    await expect(page.getByTestId("programmes-withheld")).toHaveCount(0);
  });

  test("anyone but HR is told it is not theirs to see", async ({ page }) => {
    await page.route(
      "**/api/proxy/workforce-intelligence/contingent",
      (route) => route.fulfill({ status: 403, json: { code: "forbidden" } }),
    );
    await page.route(
      "**/api/proxy/workforce-intelligence/programmes",
      (route) => route.fulfill({ status: 403, json: { code: "forbidden" } }),
    );
    await page.goto("/contingent");
    await expect(page.getByTestId("contingent-forbidden")).toBeVisible();
    await expect(page.getByTestId("contingent-share")).toHaveCount(0);
  });

  test("the page is translated and keeps the locale in its links", async ({
    page,
  }) => {
    await stubView(page);
    await page.goto("/de-001/contingent");
    await expect(page.locator("h1")).toHaveText("Externe Beschäftigte");
    await expect(page.getByTestId("figure-ending_31_to_60-count")).toHaveText(
      "zurückgehalten",
    );
  });

  async function stubWorker(page: Page, extra: (p: Page) => Promise<void>) {
    // The worker page itself reads these lists; every other panel on it is left unstubbed (404) and
    // shows its own state, so this spec depends only on the panel under test.
    for (const list of [
      "onboarding",
      "leave-entitlements",
      "leave-requests",
      "payslips",
      "reviews",
      "training-enrollments",
      "appraisals",
      "appraisal-requests",
      "notifications",
      "ergonomic-assessments",
      "adjustment-requests",
    ]) {
      await page.route(`**/api/proxy/workers/${WORKER.pid}/${list}`, (route) =>
        route.fulfill({ json: [] }),
      );
    }
    await page.route(
      `**/api/proxy/workers/${WORKER.pid}/wellbeing-prompts`,
      (route) => route.fulfill({ json: { prompts: [] } }),
    );
    await page.route("**/api/proxy/pulse-surveys", (route) =>
      route.fulfill({ json: [] }),
    );
    await page.route(`**/api/proxy/workers/${WORKER.pid}`, (route) =>
      route.fulfill({ json: WORKER }),
    );
    await extra(page);
  }

  test("a contractor's engagement shows the end, the funding mismatch and a masked rate", async ({
    page,
  }, info) => {
    await stubWorker(page, async (p) => {
      await p.route(`**/api/proxy/workers/${WORKER.pid}/engagement`, (route) =>
        route.fulfill({
          json: {
            employment_type: "contractor",
            hired_on: "2026-01-05",
            engagement_ends_on: "2026-12-31",
            standing: "ending_soon",
            window_calendar_days: 90,
            extension_count: 1,
            extensions: [
              {
                pid: "e1",
                previous_end: "2026-06-30",
                new_end: "2026-12-31",
                reason: "project slipped",
                decided_by: null,
              },
            ],
            decision: null,
            decisions: [],
          },
        }),
      );
      await p.route(`**/api/proxy/workers/${WORKER.pid}/funding`, (route) =>
        route.fulfill({
          json: {
            funding: {
              kind: "time_limited",
              programme_ref: "thing:aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
              ends_on: "2026-09-30",
            },
            contract_ends_on: "2026-12-31",
            alignment: "contract_outlasts_funding",
            needs_attention: true,
          },
        }),
      );
      await p.route(
        `**/api/proxy/workers/${WORKER.pid}/contractor-details`,
        (route) =>
          route.fulfill({
            json: {
              contractor_details: {
                supplier_ref:
                  "organization:44444444-4444-4444-8444-444444444444",
                route: "statement_of_work",
                rate_minor: null,
                rate_currency: null,
                rate_basis: "day",
                rate_recorded: true,
                rate_masked: true,
              },
            },
          }),
      );
    });
    await page.goto(`/workers/${WORKER.pid}`);
    const panel = page.getByTestId("engagement");
    await expect(panel).toBeVisible();
    await expect(page.getByTestId("engagement-basis")).toHaveText("contractor");
    await expect(page.getByTestId("engagement-ends")).toHaveText("31 Dec 2026");
    await expect(page.getByTestId("engagement-standing")).toContainText(
      "ending soon",
    );
    await expect(page.getByTestId("engagement-extensions")).toContainText(
      "project slipped",
    );
    // The funding ends before the contract: flagged with an icon and words, not colour alone.
    await expect(page.getByTestId("engagement-alignment")).toContainText(
      "the contract outlasts its funding",
    );
    await expect(page.getByTestId("engagement-alignment")).toContainText("⚠");
    // The rate is masked: a state, never a zero.
    await expect(page.getByTestId("engagement-rate")).toHaveText(
      "Hidden from you",
    );
    await expect(panel).not.toContainText("0.00");
    await panel.screenshot({
      path: `test-results/engagement-${info.project.name}-light.png`,
    });
  });

  test("a permanent worker with nothing to watch has no engagement panel, and so does anyone refused", async ({
    page,
  }) => {
    await stubWorker(page, async (p) => {
      await p.route(`**/api/proxy/workers/${WORKER.pid}/engagement`, (route) =>
        route.fulfill({
          json: {
            employment_type: "permanent",
            hired_on: "2020-01-05",
            engagement_ends_on: null,
            standing: "open_ended",
            window_calendar_days: 90,
            extension_count: 0,
            extensions: [],
            decision: null,
            decisions: [],
          },
        }),
      );
      await p.route(`**/api/proxy/workers/${WORKER.pid}/funding`, (route) =>
        route.fulfill({ status: 403, json: { code: "forbidden" } }),
      );
    });
    await page.goto(`/workers/${WORKER.pid}`);
    await expect(page.getByTestId("facts")).toBeVisible();
    await expect(page.getByTestId("engagement")).toHaveCount(0);
  });

  test("an engagement the caller may not see renders nothing and no error", async ({
    page,
  }) => {
    await stubWorker(page, async (p) => {
      await p.route(`**/api/proxy/workers/${WORKER.pid}/engagement`, (route) =>
        route.fulfill({ status: 403, json: { code: "forbidden" } }),
      );
    });
    await page.goto(`/workers/${WORKER.pid}`);
    await expect(page.getByTestId("facts")).toBeVisible();
    await expect(page.getByTestId("engagement")).toHaveCount(0);
    await expect(page.getByTestId("engagement-error")).toHaveCount(0);
  });
});

for (const [scheme, size, label] of [
  ["light", { width: 1280, height: 900 }, "desktop"],
  ["dark", { width: 1280, height: 900 }, "desktop"],
  ["light", { width: 390, height: 844 }, "phone"],
  ["dark", { width: 390, height: 844 }, "phone"],
] as const) {
  test.describe(`${scheme} ${label}`, () => {
    test.use({ colorScheme: scheme, viewport: size });

    test("the view and the engagement panel fit without the page scrolling sideways", async ({
      page,
    }) => {
      await stubSession(page);
      await page.route(
        "**/api/proxy/workforce-intelligence/contingent",
        (route) => route.fulfill({ json: VIEW }),
      );
      await page.route(
        "**/api/proxy/workforce-intelligence/programmes",
        (route) => route.fulfill({ json: ROLLUP }),
      );
      await page.route("**/api/proxy/engagements/contingent-list**", (route) =>
        route.fulfill({
          json: {
            list: "ending_within_30",
            people: [
              {
                worker_pid: WORKER.pid,
                worker_number: "C-0042",
                department: "engineering",
                employment_type: "contractor",
                hired_on: "2026-01-05",
                engagement_ends_on: "2026-10-20",
                extensions: 0,
                decision_recorded: false,
              },
            ],
          },
        }),
      );
      await page.goto("/contingent");
      await expect(page.getByTestId("contingent-share")).toBeVisible();
      await page.getByTestId("show-ending_within_30").click();
      await expect(page.getByTestId("contingent-who-table")).toBeVisible();
      const overflow = await page.evaluate(
        () =>
          document.documentElement.scrollWidth -
          document.documentElement.clientWidth,
      );
      expect(overflow).toBeLessThanOrEqual(0);
      await page.screenshot({
        path: `test-results/contingent-${scheme}-${label}.png`,
        fullPage: true,
      });
    });
  });
}

test.describe("planning by basis and programme", () => {
  const PLAN = "99999999-9999-4999-8999-999999999999";
  const PROGRAMME = "thing:bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";
  const LINE = {
    pid: "88888888-8888-4888-8888-888888888888",
    department: "engineering",
    role_profile_pid: null,
    job_title: null,
    target_on: "2027-06-30",
    target_headcount: 3,
    target_fte: 2.5,
    basis: "fixed_term",
    expected_ends_on: "2027-12-31",
    programme_ref: PROGRAMME,
    note: null,
    objective_pids: [],
  };

  test("a demand line carries basis, FTE and programme and the forecast explains conversion (WPM-R63)", async ({
    page,
  }) => {
    await stubSession(page);
    const plan = {
      pid: PLAN,
      name: "Basis plan",
      organization_ref: "organization:33333333-3333-4333-8333-333333333333",
      horizon_start: "2026-01-01",
      horizon_end: "2028-12-31",
      rationale: null,
      attrition_bp: 0,
      budget_minor: null,
      budget_currency: null,
      on_cost_bp: null,
      status: "draft",
      demand_lines: [LINE],
      objectives: [],
    };
    await page.route("**/api/proxy/role-profiles", (route) =>
      route.fulfill({ json: [] }),
    );
    await page.route(/\/api\/proxy\/workforce-plans(\?.*)?$/, (route) =>
      route.fulfill({
        json: [{ ...plan, demand_lines: 1 }],
      }),
    );
    await page.route(`**/api/proxy/workforce-plans/${PLAN}`, (route) =>
      route.fulfill({ json: plan }),
    );
    await page.route(
      `**/api/proxy/workforce-plans/${PLAN}/alignment`,
      (route) =>
        route.fulfill({
          json: {
            aligned_share: null,
            unresourced_objectives: [],
            unaligned_demand_lines: [],
            objectives: 0,
            critical_roles_without_bench: {
              in_plan_departments: 0,
              all_departments: 0,
            },
          },
        }),
    );
    await page.route(
      `**/api/proxy/workforce-plans/${PLAN}/tolerances`,
      (route) =>
        route.fulfill({
          json: {
            derivation: "",
            as_of: "2026-10-20",
            overall: "not_set",
            breaches_without_escalation: 0,
            dimensions: [],
          },
        }),
    );
    await page.route(
      `**/api/proxy/workforce-plans/${PLAN}/escalations`,
      (route) => route.fulfill({ json: [] }),
    );
    await page.route(`**/api/proxy/workforce-plans/${PLAN}/cost`, (route) =>
      route.fulfill({
        json: {
          derivation: "",
          currency: "GBP",
          salary_visible: false,
          assumptions: { attrition_bp: 0, on_cost_bp: 0 },
          groups: [],
          uncosted_groups: 0,
        },
      }),
    );
    await page.route(`**/api/proxy/workforce-plans/${PLAN}/forecast`, (route) =>
      route.fulfill({
        json: {
          derivation: "",
          as_of: "2026-10-11",
          assumptions: {
            attrition_bp: 0,
            attrition_source: "plan_assumption",
            hires_assumed: 0,
          },
          programmes: [
            {
              target_on: "2027-06-30",
              programme_ref: PROGRAMME,
              headcount: 3,
              fte: 2.5,
            },
            {
              target_on: "2027-06-30",
              programme_ref: null,
              headcount: 1,
              fte: null,
            },
          ],
          departments: [
            {
              department: "engineering",
              target_on: "2027-06-30",
              days_ahead: 262,
              opening_headcount: 3,
              planned_demand: 4,
              planned_demand_fte: null,
              demand_by_basis: [
                { basis: "permanent", headcount: 1, fte: null },
                { basis: "fixed_term", headcount: 3, fte: 2.5 },
              ],
              demand_by_programme: [],
              projected_supply: 2,
              projected_supply_fte: 2,
              supply_by_basis: {
                permanent: {
                  headcount: 1,
                  fte: 1,
                  no_end_date_counted_as_continuing: 0,
                  leaving_before_the_date: 0,
                },
                fixed_term: {
                  headcount: 0,
                  fte: 0,
                  no_end_date_counted_as_continuing: 0,
                  leaving_before_the_date: 1,
                },
                contractor: {
                  headcount: 1,
                  fte: 1,
                  no_end_date_counted_as_continuing: 0,
                  leaving_before_the_date: 0,
                },
                intern: {
                  headcount: 0,
                  fte: 0,
                  no_end_date_counted_as_continuing: 0,
                  leaving_before_the_date: 0,
                },
              },
              supply_assumptions: [
                "No hires are assumed.",
                "Fixed-term engagements leave the day after their end date.",
              ],
              headcount_gap: 2,
              fte_gap: null,
              levers: [
                "hire",
                "convert_contingent",
                "fixed_term_hire",
                "engage_contractor",
              ],
              contract_fte_now: {
                contractor: { headcount: 1, fte: 1 },
                fixed_term: { headcount: 1, fte: 0.75 },
              },
              conversions: {
                agreed: { headcount: 1, fte: 1 },
                hoped: { headcount: 2, fte: null },
              },
              competency_gaps: [],
            },
          ],
        },
      }),
    );
    const sent: Array<Record<string, unknown>> = [];
    await page.route(
      `**/api/proxy/workforce-plans/${PLAN}/demand-lines`,
      (route) => {
        sent.push(route.request().postDataJSON());
        return route.fulfill({ json: { pid: LINE.pid } });
      },
    );
    const fundingReads: string[] = [];
    page.on("request", (req) => {
      if (req.url().includes("/api/proxy/workforce-intelligence/contingent"))
        fundingReads.push(req.url());
    });
    await page.goto("/planning");
    // The forecast: by basis (planned → projected), the shortfall levers in words, and demand by programme.
    await expect(page.getByTestId("forecast-basis")).toContainText(
      "fixed term: 3 → 0",
    );
    await expect(page.getByTestId("plan-forecast")).toContainText(
      "fixed-term hire",
    );
    await expect(page.getByTestId("plan-forecast")).toContainText(
      "engage a contractor",
    );
    await expect(page.getByTestId("plan-forecast")).toContainText(
      "convert contingent to permanent",
    );
    // The contract FTE held now differs from supply at the target date.
    const evidence = page.getByTestId("forecast-contract");
    await expect(evidence).toContainText("Contractors: 1 FTE");
    await expect(evidence).toContainText("Fixed-term: 0.75 FTE");
    await expect(
      evidence.getByRole("link", { name: "Funding ending, by month" }),
    ).toHaveAttribute("href", "/en-001/contingent");
    await evidence.screenshot({ path: "test-results/contract-evidence.png" });
    expect(fundingReads).toEqual([]);
    // Conversion plans (WPM-T164): agreed and hoped apart, and a hoped FTE that is unknown is not shown as 0.
    await expect(page.getByTestId("conversions-agreed")).toContainText(
      "agreed: 1 (1 FTE)",
    );
    await expect(page.getByTestId("conversions-hoped")).toHaveText(
      /hoped: 2\s*$/,
    );
    await expect(page.getByTestId("forecast-conversions")).toContainText(
      "Neither changes the projected supply",
    );
    await expect(page.getByTestId("plan-forecast-programmes")).toContainText(
      PROGRAMME,
    );
    await expect(page.getByTestId("plan-forecast-programmes")).toContainText(
      "No programme",
    );
    // The unknown FTE is a dash, not a zero.
    await expect(page.getByTestId("forecast-fte-gap")).toHaveCount(0);
    // Adding a line sends the basis, the FTE in percent, the end and the programme; a permanent line sends no end.
    await page.getByTestId("line-department").fill("operations");
    await page.getByTestId("line-target").fill("2027-03-31");
    await page.getByTestId("line-fte").fill("1.5");
    await page.getByTestId("line-basis").selectOption("contractor");
    await page.getByTestId("line-ends").fill("2027-09-30");
    await page.getByTestId("line-programme").fill(PROGRAMME);
    await page.getByTestId("line-add").click();
    await expect.poll(() => sent.length).toBe(1);
    expect(sent[0]).toMatchObject({
      department: "operations",
      basis: "contractor",
      target_fte_percent: 150,
      expected_ends_on: "2027-09-30",
      programme_ref: PROGRAMME,
    });
    await page.getByTestId("line-basis").selectOption("permanent");
    await expect(page.getByTestId("line-ends")).toHaveCount(0);
    // the page reloads after the first add and can redraw the form over a fill: clear until it holds
    await expect(async () => {
      await page.getByTestId("line-fte").fill("");
      await page.getByTestId("line-programme").fill("");
      await expect(page.getByTestId("line-fte")).toHaveValue("", {
        timeout: 500,
      });
      await expect(page.getByTestId("line-programme")).toHaveValue("", {
        timeout: 500,
      });
    }).toPass();
    await page.getByTestId("line-add").click();
    await expect.poll(() => sent.length).toBe(2);
    expect(sent[1]).toMatchObject({ basis: "permanent" });
    expect(sent[1]).not.toHaveProperty("expected_ends_on");
    expect(sent[1]).not.toHaveProperty("target_fte_percent");
    expect(sent[1]).not.toHaveProperty("programme_ref");
    await page.goto("/de-001/planning");
    await expect(evidence).toContainText("0,75");
    await expect(evidence.getByRole("link")).toHaveAttribute(
      "href",
      "/de-001/contingent",
    );
    expect(fundingReads).toEqual([]);
  });
});

test.describe("requisitions by basis and programme", () => {
  const ORG = "organization:33333333-3333-4333-8333-333333333333";
  const PROGRAMME = "thing:cccccccc-cccc-4ccc-8ccc-cccccccccccc";

  test("a fixed-term requisition needs a duration, and the board shows basis, duration and programme", async ({
    page,
  }) => {
    await stubSession(page);
    await page.route("**/api/proxy/me/organizations", (route) =>
      route.fulfill({ json: [] }),
    );
    await page.route("**/api/proxy/me/organizations/scope", (route) =>
      route.fulfill({ json: [ORG] }),
    );
    const made: Array<Record<string, unknown>> = [];
    await page.route(/\/api\/proxy\/requisitions(\?limit=500)?$/, (route) => {
      if (route.request().method() === "POST") {
        const body = route.request().postDataJSON();
        made.push(body);
        return route.fulfill({ json: { pid: "r-new" } });
      }
      return route.fulfill({
        json: made.map((b, i) => ({
          pid: `r${i}`,
          organization_ref: ORG,
          department: b.department,
          job_title: b.job_title,
          headcount: b.headcount,
          salary_min_minor: null,
          salary_max_minor: null,
          salary_currency: null,
          status: "draft",
          opened_on: null,
          basis: b.basis,
          expected_duration_months: b.expected_duration_months ?? null,
          programme_ref: b.programme_ref ?? null,
        })),
      });
    });
    await page.goto("/requisitions");
    await page.getByTestId("req-department").fill("research");
    await page.getByTestId("req-title").fill("Research Fellow");
    // A permanent post has no duration field; an ending one has, and it is required.
    await expect(page.getByTestId("req-months")).toHaveCount(0);
    await page.getByTestId("req-basis").selectOption("fixed_term");
    await expect(page.getByTestId("req-months")).toBeVisible();
    await page.getByTestId("req-create").click();
    // The browser's own validation stopped the submit: the field is invalid, so nothing was sent.
    await expect
      .poll(() =>
        page
          .getByTestId("req-months")
          .evaluate((el) => !(el as HTMLInputElement).validity.valid),
      )
      .toBe(true);
    expect(
      made,
      "the browser refuses a fixed-term post with no duration",
    ).toHaveLength(0);
    await page.getByTestId("req-months").fill("18");
    await page.getByTestId("req-programme").fill(PROGRAMME);
    await page.getByTestId("req-create").click();
    await expect.poll(() => made.length).toBe(1);
    expect(made[0]).toMatchObject({
      organization_ref: ORG,
      department: "research",
      job_title: "Research Fellow",
      basis: "fixed_term",
      expected_duration_months: 18,
      programme_ref: PROGRAMME,
    });
    // The board reloads and the card says what it is.
    await expect(page.getByTestId("requisition-board")).toContainText(
      "Research Fellow",
    );
    await expect(page.getByTestId("requisition-board")).toContainText(
      "fixed term (18 months)",
    );
    await expect(page.getByTestId("requisition-board")).toContainText(
      PROGRAMME,
    );
    // A permanent post sends no duration.
    await page.getByTestId("req-department").fill("ops");
    await page.getByTestId("req-title").fill("Scheduler");
    // Even after a duration was typed and the basis changed back: it is not sent.
    await page.getByTestId("req-basis").selectOption("fixed_term");
    await page.getByTestId("req-months").fill("12");
    await page.getByTestId("req-basis").selectOption("permanent");
    await page.getByTestId("req-create").click();
    await expect.poll(() => made.length).toBe(2);
    expect(made[1]).toMatchObject({ basis: "permanent" });
    expect(made[1]).not.toHaveProperty("expected_duration_months");
    expect(made[1]).not.toHaveProperty("programme_ref");
  });
});

test.describe("conversion plans (WPM-T164)", () => {
  const PLAN = (over: Record<string, unknown> = {}) => ({
    pid: "cccccccc-0000-4000-8000-000000000001",
    worker_pid: WORKER.pid,
    intent: "convert",
    target_on: "2026-12-01",
    department: null,
    role_profile_ref: null,
    post_funding_kind: "core",
    post_funding_ends_on: null,
    reason: "Funded from April",
    proposed_by: "user:manager",
    approved_by: null,
    status: "proposed",
    review_on: null,
    settled_on: null,
    flags: [],
    ...over,
  });

  test.beforeEach(async ({ page }) => {
    await stubSession(page);
  });

  async function stubWorkerPage(page: Page) {
    for (const list of [
      "onboarding",
      "leave-entitlements",
      "leave-requests",
      "payslips",
      "reviews",
      "training-enrollments",
      "appraisals",
      "appraisal-requests",
      "notifications",
      "ergonomic-assessments",
      "adjustment-requests",
    ]) {
      await page.route(`**/api/proxy/workers/${WORKER.pid}/${list}`, (route) =>
        route.fulfill({ json: [] }),
      );
    }
    await page.route(
      `**/api/proxy/workers/${WORKER.pid}/wellbeing-prompts`,
      (route) => route.fulfill({ json: { prompts: [] } }),
    );
    await page.route("**/api/proxy/pulse-surveys", (route) =>
      route.fulfill({ json: [] }),
    );
    await page.route(`**/api/proxy/workers/${WORKER.pid}`, (route) =>
      route.fulfill({ json: WORKER }),
    );
  }

  test("a completed conversion refreshes the contract and department and stops offering a new plan (WPM-R98)", async ({
    page,
  }) => {
    await stubWorkerPage(page);
    let done = false;
    const worker = `**/api/proxy/workers/${WORKER.pid}`;
    const current = () =>
      done
        ? {
            ...WORKER,
            employment_type: "permanent",
            engagement_ends_on: null,
            department: "Design",
          }
        : WORKER;
    await page.route(worker, (route) => route.fulfill({ json: current() }));
    await page.route(worker + "/engagement", (route) =>
      route.fulfill({ json: { ...current(), extensions: [] } }),
    );
    await page.route(worker + "/conversion-plans", (route) =>
      route.fulfill({
        json: [
          PLAN({
            status: done ? "done" : "approved",
            department: "Design",
            settled_on: done ? "2026-11-30" : null,
          }),
        ],
      }),
    );
    await page.route("**/api/proxy/conversion-plans/*/done", (route) => {
      done = true;
      return route.fulfill({
        json: PLAN({ status: "done", department: "Design" }),
      });
    });
    await page.goto(`/en-001/workers/${WORKER.pid}`);
    await expect(page.getByTestId("engagement-ends")).toContainText("2026");
    page.once("dialog", (d) => d.accept());
    await page.getByTestId("conversion-done").click();
    await expect(page.getByTestId("conversion-history")).toContainText(
      "convert to permanent",
    );
    await expect(page.getByTestId("conversion-form")).toHaveCount(0);
    await expect(page.getByTestId("engagement-ends")).toHaveCount(0);
    await expect(page.getByTestId("facts")).toContainText("Design");
  });

  test("one proposal at a time and a failed refresh retries only the read (WPM-R326)", async ({
    page,
  }) => {
    await stubWorkerPage(page);
    const writes: unknown[] = [];
    let finish!: () => void;
    const pending = new Promise<void>((resolve) => {
      finish = resolve;
    });
    let fail = true;
    await page.route(
      `**/api/proxy/workers/${WORKER.pid}/conversion-plans`,
      async (route) => {
        if (route.request().method() === "POST") {
          writes.push(route.request().postDataJSON());
          await pending;
          return route.fulfill({ json: PLAN() });
        }
        if (writes.length && fail)
          return route.fulfill({ status: 503, json: {} });
        return route.fulfill({ json: writes.length ? [PLAN()] : [] });
      },
    );
    await page.goto(`/en-001/workers/${WORKER.pid}`);
    const target = page.getByTestId("conversion-target-input");
    await target.fill("2026-12-01");
    const propose = page.getByTestId("conversion-propose");
    await propose.click();
    await expect.poll(() => writes.length).toBe(1);
    const waiting = await propose.isDisabled();
    finish();
    await expect(page.getByTestId("conversion-error")).toBeVisible();
    expect(waiting).toBe(true);
    await expect(page.getByTestId("conversion-form")).toHaveCount(0);
    fail = false;
    await page.getByTestId("conversion-retry").click();
    await expect(page.getByTestId("conversion-status")).toHaveText("proposed");
    expect(writes).toHaveLength(1);
  });

  test("an undecided plan cannot be approved and abandonment asks without repeating the reason (WPM-R98)", async ({
    page,
  }) => {
    await stubWorkerPage(page);
    let changes = 0;
    await page.route(
      `**/api/proxy/workers/${WORKER.pid}/conversion-plans`,
      (route) =>
        route.fulfill({
          json: [
            PLAN({
              intent: "undecided",
              status: changes ? "abandoned" : "proposed",
              settled_on: changes ? "2026-11-21" : null,
              review_on: "2026-10-15",
              flags: ["review_due"],
              post_funding_kind: "external",
              post_funding_ends_on: "2027-04-30",
            }),
          ],
        }),
    );
    await page.route("**/api/proxy/conversion-plans/*/abandon", (route) => {
      changes++;
      return route.fulfill({ json: {} });
    });
    await page.goto(`/en-001/workers/${WORKER.pid}`);
    const panel = page.getByTestId("conversion");
    await expect(panel).toContainText("15 Oct 2026");
    await expect(panel).toContainText("30 Apr 2027");
    await expect(panel).toContainText("Review due");
    await expect(page.getByTestId("conversion-approve")).toHaveCount(0);
    const prompts: string[] = [];
    page.on("dialog", (dialog) => {
      prompts.push(dialog.message());
      return prompts.length === 1 ? dialog.dismiss() : dialog.accept();
    });
    const abandon = page.getByTestId("conversion-abandon");
    await abandon.click();
    expect(prompts[0]).toContain("C-0042 · undecided · 1 Dec 2026");
    expect(prompts[0]).not.toContain("Funded from April");
    expect(changes).toBe(0);
    await abandon.click();
    await expect(page.getByTestId("conversion-history")).toContainText(
      "21 Nov 2026",
    );
    expect(changes).toBe(1);
  });

  for (const theme of ["light", "dark"] as const)
    test(`the funding proposal fits a phone and keeps its fields after refusal in ${theme} (WPM-R98, WPM-R247)`, async ({
      page,
    }) => {
      await stubWorkerPage(page);
      const writes: unknown[] = [];
      await page.route(
        `**/api/proxy/workers/${WORKER.pid}/conversion-plans`,
        (route) => {
          if (route.request().method() === "GET")
            return route.fulfill({ json: [] });
          writes.push(route.request().postDataJSON());
          return route.fulfill({ status: 422, json: {} });
        },
      );
      await page.setViewportSize({ width: 390, height: 844 });
      await page.goto(`/en-001/workers/${WORKER.pid}`);
      await useTheme(page, theme);
      const form = page.getByTestId("conversion-form");
      await page.getByTestId("conversion-target-input").fill("2026-12-01");
      const funding = page.getByTestId("conversion-funding-input");
      await funding.selectOption("time_limited");
      const end = form.getByLabel("funding ends");
      await end.fill("2027-06-01");
      await form.getByLabel("Review on").fill("2026-11-01");
      await form.getByLabel(/Reason \(optional/).fill("Budget confirmed");
      const propose = page.getByTestId("conversion-propose");
      await propose.click();
      await expect(page.getByTestId("conversion-action-error")).toBeVisible();
      await expect(end).toHaveValue("2027-06-01");
      await expect(form.getByLabel(/Reason \(optional/)).toHaveValue(
        "Budget confirmed",
      );
      await checkPhonePanel(page, "conversion", theme);
      await funding.selectOption("core");
      await expect(end).toHaveCount(0);
      await propose.click();
      await expect.poll(() => writes.length).toBe(2);
      expect(writes[0]).toMatchObject({
        post_funding_kind: "time_limited",
        post_funding_ends_on: "2027-06-01",
        review_on: "2026-11-01",
        reason: "Budget confirmed",
      });
      expect(writes[1]).not.toHaveProperty("post_funding_ends_on");
    });

  test("a failed worker refresh after conversion retries without converting twice (WPM-R98)", async ({
    page,
  }) => {
    await stubWorkerPage(page);
    let writes = 0;
    let failed = true;
    const worker = `**/api/proxy/workers/${WORKER.pid}`;
    await page.route(worker, (route) => {
      if (!writes) return route.fulfill({ json: WORKER });
      if (failed) return route.fulfill({ status: 503, json: {} });
      return route.fulfill({
        json: {
          ...WORKER,
          employment_type: "permanent",
          engagement_ends_on: null,
          department: "Design",
        },
      });
    });
    await page.route(worker + "/conversion-plans", (route) =>
      route.fulfill({ json: [PLAN({ status: writes ? "done" : "approved" })] }),
    );
    await page.route("**/api/proxy/conversion-plans/*/done", (route) => {
      writes++;
      return route.fulfill({ json: PLAN({ status: "done" }) });
    });
    await page.goto(`/en-001/workers/${WORKER.pid}`);
    page.once("dialog", (dialog) => dialog.accept());
    await page.getByTestId("conversion-done").click();
    await expect(page.getByTestId("worker-retry")).toBeVisible();
    await expect(page.getByTestId("facts")).toHaveCount(0);
    await expect(page.getByTestId("conversion-done")).toHaveCount(0);
    failed = false;
    await page.getByTestId("worker-retry").click();
    await expect(page.getByTestId("facts")).toContainText("Design");
    await expect(page.getByTestId("conversion-history")).toBeVisible();
    expect(writes).toBe(1);
  });

  test("HR proposes a plan, approves it, and carries it out; the buttons follow its status", async ({
    page,
  }) => {
    await stubWorkerPage(page);
    let plans: ReturnType<typeof PLAN>[] = [];
    const sent: unknown[] = [];
    const moves: string[] = [];
    await page.route(`**/api/proxy/workers/${WORKER.pid}/engagement`, (route) =>
      route.fulfill({
        json: {
          ...WORKER,
          extensions: [],
          decision: moves.includes("approve") ? "convert" : null,
        },
      }),
    );
    await page.route(
      `**/api/proxy/workers/${WORKER.pid}/conversion-plans`,
      (route) => {
        if (route.request().method() === "POST") {
          sent.push(route.request().postDataJSON());
          plans = [PLAN()];
          return route.fulfill({ json: plans[0] });
        }
        return route.fulfill({ json: plans });
      },
    );
    await page.route("**/api/proxy/conversion-plans/*/*", (route) => {
      const verb = route.request().url().split("/").pop()!;
      moves.push(verb);
      plans = [
        PLAN({
          status: verb === "approve" ? "approved" : "done",
          approved_by: "user:hr",
          settled_on: verb === "done" ? "2026-10-18" : null,
        }),
      ];
      return route.fulfill({ json: plans[0] });
    });
    await page.goto(`/workers/${WORKER.pid}`);
    const panel = page.getByTestId("conversion");
    await expect(panel).toBeVisible();
    await expect(page.getByTestId("conversion-none")).toBeVisible();
    await expect(page.getByTestId("conversion-approve")).toHaveCount(0);
    await panel.screenshot({ path: "test-results/conversion-panel-empty.png" });

    await page.getByTestId("conversion-target-input").fill("2026-12-01");
    await page.getByTestId("conversion-funding-input").selectOption("core");
    await page.getByTestId("conversion-propose").click();
    await expect(page.getByTestId("conversion-status")).toHaveText("proposed");
    expect(sent).toEqual([
      { intent: "convert", target_on: "2026-12-01", post_funding_kind: "core" },
    ]);
    // One plan is open at a time: no form while it is.
    await expect(page.getByTestId("conversion-form")).toHaveCount(0);
    await expect(page.getByTestId("conversion-done")).toHaveCount(0);

    page.once("dialog", (dialog) => dialog.dismiss());
    await page.getByTestId("conversion-approve").click();
    expect(moves).toEqual([]);
    page.once("dialog", (dialog) => dialog.accept());
    await page.getByTestId("conversion-approve").click();
    await expect(page.getByTestId("conversion-status")).toHaveText("approved");
    await expect(page.getByTestId("engagement-decision")).toHaveText(
      "convert to permanent",
    );
    await expect(page.getByTestId("conversion-approve")).toHaveCount(0);
    await panel.screenshot({
      path: "test-results/conversion-panel-approved.png",
    });

    page.once("dialog", (dialog) => void dialog.dismiss());
    await page.getByTestId("conversion-done").click();
    await expect(page.getByTestId("conversion-status")).toHaveText("approved");
    expect(moves).toEqual(["approve"]);
    page.once("dialog", (dialog) => void dialog.accept());
    await page.getByTestId("conversion-done").click();
    // A done plan is history; the form is back only for a worker still on a contract (this stub's worker is).
    await expect(page.getByTestId("conversion-history")).toContainText(
      "convert to permanent",
    );
    await expect(page.getByTestId("conversion-open")).toHaveCount(0);
    expect(moves).toEqual(["approve", "done"]);
  });

  test("the refusal is said in the catalogue's words, and a caller who may not read plans sees no panel", async ({
    page,
  }) => {
    await stubWorkerPage(page);
    await page.route(
      `**/api/proxy/workers/${WORKER.pid}/conversion-plans`,
      (route) => {
        if (route.request().method() === "POST") {
          return route.fulfill({
            status: 422,
            json: {
              description:
                "the worker already has an open plan; approve, carry out or abandon it first",
            },
          });
        }
        return route.fulfill({ json: [] });
      },
    );
    await page.goto(`/workers/${WORKER.pid}`);
    await page.getByTestId("conversion-target-input").fill("2026-12-01");
    await page.getByTestId("conversion-propose").click();
    // The catalogue's words, not the service's.
    await expect(page.getByTestId("conversion-action-error")).toContainText(
      "That was not accepted",
    );
    await expect(page.getByTestId("conversion-action-error")).not.toContainText(
      "already has an open plan",
    );

    await page.unroute(`**/api/proxy/workers/${WORKER.pid}/conversion-plans`);
    await page.route(
      `**/api/proxy/workers/${WORKER.pid}/conversion-plans`,
      (route) =>
        route.fulfill({ status: 403, json: { description: "forbidden" } }),
    );
    await page.goto(`/workers/${WORKER.pid}`);
    await expect(
      page
        .getByTestId("engagement-basis")
        .or(page.getByRole("heading", { level: 1 })),
    ).toBeVisible();
    await expect(page.getByTestId("conversion")).toHaveCount(0);
    await expect(page.getByTestId("conversion-error")).toHaveCount(0);
  });

  test("a caller who may not read plans can still propose one, and never sees the plan back", async ({
    page,
  }) => {
    await stubWorkerPage(page);
    const sent: unknown[] = [];
    await page.route(
      `**/api/proxy/workers/${WORKER.pid}/conversion-plans`,
      (route) => {
        if (route.request().method() === "POST") {
          sent.push(route.request().postDataJSON());
          return route.fulfill({ json: PLAN() });
        }
        return route.fulfill({
          status: 403,
          json: { description: "forbidden" },
        });
      },
    );
    await page.goto(`/workers/${WORKER.pid}`);
    const panel = page.getByTestId("conversion-propose-only");
    await expect(panel).toBeVisible();
    await expect(page.getByTestId("conversion")).toHaveCount(0);
    await expect(page.getByTestId("conversion-error")).toHaveCount(0);
    await page.getByTestId("conversion-intent-input").selectOption("extend");
    await page.getByTestId("conversion-target-input").fill("2027-01-31");
    await page.getByTestId("conversion-propose").click();
    await expect(page.getByTestId("conversion-sent")).toBeVisible();
    expect(sent).toEqual([{ intent: "extend", target_on: "2027-01-31" }]);
    // Nothing of the plan is shown: this caller cannot read it.
    await expect(panel).not.toContainText("Funded from April");
    await panel.screenshot({
      path: "test-results/conversion-propose-only.png",
    });
    // A refusal from the service (not the line manager) is shown as it is.
    await page.unroute(`**/api/proxy/workers/${WORKER.pid}/conversion-plans`);
    await page.route(
      `**/api/proxy/workers/${WORKER.pid}/conversion-plans`,
      (route) =>
        route.request().method() === "POST"
          ? route.fulfill({
              status: 403,
              json: {
                description: "only the worker's line manager or HR decides",
              },
            })
          : route.fulfill({ status: 403, json: { description: "forbidden" } }),
    );
    await page.getByTestId("conversion-target-input").fill("2027-01-31");
    await page.getByTestId("conversion-propose").click();
    await expect(page.getByTestId("conversion-action-error")).toContainText(
      "You are not allowed to do this.",
    );
    await expect(page.getByTestId("conversion-sent")).toHaveCount(0);
  });

  test("the worker themselves is offered no way to propose their own plan", async ({
    page,
  }) => {
    await stubWorkerPage(page);
    await page.route("**/api/proxy/me/organizations", (route) =>
      route.fulfill({
        json: [{ worker_pid: WORKER.pid }],
      }),
    );
    await page.route("**/api/proxy/me/organizations/scope", (route) =>
      route.fulfill({ json: [] }),
    );
    await page.route(
      `**/api/proxy/workers/${WORKER.pid}/conversion-plans`,
      (route) =>
        route.fulfill({ status: 403, json: { description: "forbidden" } }),
    );
    await page.goto(`/workers/${WORKER.pid}`);
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
    await expect(page.getByTestId("conversion-propose-only")).toHaveCount(0);
    await expect(page.getByTestId("conversion-form")).toHaveCount(0);
  });

  test("the contingent page lists open plans and what is past its end, only when asked", async ({
    page,
  }) => {
    await page.route(
      "**/api/proxy/workforce-intelligence/contingent",
      (route) => route.fulfill({ json: VIEW }),
    );
    await page.route(
      "**/api/proxy/workforce-intelligence/programmes",
      (route) => route.fulfill({ json: ROLLUP }),
    );
    let asked = 0;
    await page.route("**/api/proxy/conversion-plans?limit=500", (route) => {
      asked += 1;
      return route.fulfill({
        json: [
          {
            worker_pid: WORKER.pid,
            worker_number: "C-0042",
            department: "engineering",
            employment_type: "contractor",
            engagement_ends_on: "2026-10-01",
            plan: null,
            flags: ["past_end_without_approved_plan"],
          },
          {
            worker_pid: "11111111-1111-4111-8111-111111111112",
            worker_number: "C-0043",
            department: "design",
            employment_type: "fixed_term",
            engagement_ends_on: "2026-12-31",
            plan: PLAN({ worker_pid: "11111111-1111-4111-8111-111111111112" }),
            flags: [],
          },
        ],
      });
    });
    await page.goto("/contingent");
    await expect(page.getByTestId("contingent-conversions")).toBeVisible();
    expect(asked).toBe(0);
    await page.getByTestId("show-conversions").click();
    const table = page.getByTestId("conversion-table");
    await expect(table).toContainText("C-0042");
    await expect(table).toContainText("Past its end with no approved plan");
    await expect(table).toContainText("convert to permanent · proposed");
    // The reason is not in the list.
    await expect(table).not.toContainText("Funded from April");
    expect(asked).toBe(1);
    await page.getByTestId("show-conversions").click();
    await expect(table).toHaveCount(0);
  });
});

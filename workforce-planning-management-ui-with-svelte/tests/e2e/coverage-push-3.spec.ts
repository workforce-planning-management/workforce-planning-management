// Targeted E2E branch coverage for GoalCard, rota, Aspirations, consultations, and cpd (WPM-T803).
import { expect, test } from "@playwright/test";
import { base, json, ORG, stubWorkerPage } from "./fixtures";
import { MASKED_WORKER, stubSignedIn, WORKER } from "./support";

const ORG2 = "organization:22222222-2222-4222-8222-222222222222";
const ME = "33333333-3333-4333-8333-333333333333";

test("GoalCard covers check-ins list with note, check-in reset, and moveGoal success/error paths", async ({
  page,
}) => {
  await stubSignedIn(page);
  await json(page, "**/api/proxy/me/organizations", [
    { organization_ref: ORG, role: "employee", worker_pid: ME },
  ]);
  const goalView = {
    revision: "r1",
    goal: {
      pid: "g1",
      worker_pid: ME,
      title: "Deliver clinical rostering",
      description: "Improve shift fairness",
      period_start: "2026-01-01",
      period_end: "2026-12-31",
      status: "agreed",
      proposed_by: "worker",
      agreed_on: "2026-01-10",
      aligns_to: "FY26 Plan",
    },
    measures: [
      {
        pid: "m1",
        name: "Wards live",
        kind: "number",
        unit: "wards",
        start_value: 0,
        target_value: 5,
        current_value: 2,
        done: null,
      },
    ],
    check_ins: [
      {
        pid: "ci1",
        checked_on: "2026-03-01",
        status: "on_track",
        note: "Two wards onboarded cleanly",
      },
    ],
  };
  await json(page, `**/api/proxy/workers/${ME}/goals`, {
    worker_pid: ME,
    has_manager: true,
    goals: [goalView],
  });
  await json(page, "**/api/proxy/me/team-goals", { team: [] });
  await json(page, "**/api/proxy/me/team-course-requests", { waiting: [] });
  await json(page, "**/api/proxy/me/course-requests*", {
    has_manager: true,
    requests: [],
  });
  await json(page, "**/api/proxy/skills", []);
  await json(page, "**/api/proxy/development-plans*", []);

  let checkInCalls = 0;
  await page.route("**/api/proxy/me/goals/g1/check-ins", (r) => {
    checkInCalls += 1;
    return r.fulfill({ json: { pid: "ci2" } });
  });
  let moveCalls = 0;
  await page.route("**/api/proxy/me/goals/g1/status", (r) => {
    moveCalls += 1;
    if (moveCalls === 1) {
      return r.fulfill({ status: 500, json: { error: "move failed" } });
    }
    return r.fulfill({ json: { pid: "g1", status: "in_progress" } });
  });

  await page.goto("/en-001/me/goals");
  await expect(page.getByTestId("goal-check-in")).toContainText(
    "Two wards onboarded cleanly",
  );

  // Submit check-in -> resets note/measure/value fields cleanly.
  await page.getByTestId("checkin-note").fill("Third ward started");
  await page.getByTestId("checkin-measure").selectOption("m1");
  await page.getByTestId("checkin-value").fill("3");
  await page.getByTestId("checkin-add").click();
  await expect.poll(() => checkInCalls).toBe(1);
  await expect(page.getByTestId("checkin-note")).toHaveValue("");

  // Move goal -> first fails with 500 (goal-error), second succeeds.
  await page.getByTestId("goal-move-to").selectOption("in_progress");
  await page.getByTestId("goal-move").click();
  await expect(page.getByTestId("goal-error")).toBeVisible();

  await page.getByTestId("goal-move").click();
  await expect.poll(() => moveCalls).toBe(2);
});

test("rota page covers empty state, no on-call today, create rota, swap error, retire, and read error", async ({
  page,
}) => {
  await base(page);
  await page.unroute("**/api/proxy/workers?*");
  await json(page, "**/api/proxy/workers?*", [WORKER, MASKED_WORKER]);

  const rotaPid = "aaaaaaaa-0000-4000-8000-00000000a002";
  let rotas: Array<Record<string, unknown>> = [];
  let failView = false;
  await page.route("**/api/proxy/rotas", (r) => {
    if (r.request().method() === "POST") {
      rotas = [
        {
          pid: rotaPid,
          organization_ref: ORG,
          name: "Night Cover",
          description: null,
          period_days: 7,
          starts_on: "2026-11-01",
          members: 1,
        },
      ];
      return r.fulfill({ json: { pid: rotaPid } });
    }
    return r.fulfill({ json: rotas });
  });
  let retired = 0;
  await page.route(`**/api/proxy/rotas/${rotaPid}`, (r) => {
    if (r.request().method() === "DELETE") {
      retired += 1;
      rotas = [];
      return r.fulfill({ json: { pid: rotaPid } });
    }
    if (failView) {
      return r.fulfill({ status: 500, json: { error: "rota read failed" } });
    }
    return r.fulfill({
      json: {
        pid: rotaPid,
        organization_ref: ORG,
        name: "Night Cover",
        description: null,
        period_days: 7,
        starts_on: "2026-11-01",
        members: [
          {
            position: 1,
            worker_pid: WORKER.pid,
            name: WORKER.display_name,
            job_title: "Engineer",
          },
        ],
        overrides: [],
        window: { from: "2026-11-01", to: "2026-11-28" },
        runs: [],
        load: [],
        on_call_today: null,
      },
    });
  });
  await json(page, `**/api/proxy/rotas/${rotaPid}/swap-requests`, []);
  await page.route(`**/api/proxy/rotas/${rotaPid}/swaps`, (r) =>
    r.fulfill({ status: 500, json: { error: "swap failed" } }),
  );

  await page.goto("/en-001/rota");
  await expect(page.getByTestId("rota-none")).toBeVisible();

  // Open create details, pick a member, submit rota creation.
  await page.locator("details summary").click();
  await page.getByTestId("rota-name").fill("Night Cover");
  await page
    .locator('form[data-testid="rota-create"] input[type="date"]')
    .fill("2026-11-01");
  await page
    .locator('form[data-testid="rota-create"] input[type="checkbox"]')
    .first()
    .check();
  await page.getByTestId("rota-save").click();

  await expect(page.getByTestId("on-call-now")).toBeVisible();

  // Trigger swap error -> run() catch error banner.
  await page.getByTestId("swap-worker").selectOption(WORKER.pid);
  const swapDates = page.locator(
    'form[data-testid="swap-form"] input[type="date"]',
  );
  await swapDates.nth(0).fill("2026-11-02");
  await swapDates.nth(1).fill("2026-11-03");
  await page.getByTestId("swap-add").click();
  await expect(page.getByTestId("error")).toBeVisible();

  // Retire rota via confirm dialog.
  page.once("dialog", (d) => d.accept());
  await page.getByRole("button", { name: /retire/i }).click();
  await expect.poll(() => retired).toBe(1);

  // Trigger readView error on reload.
  rotas = [
    {
      pid: rotaPid,
      organization_ref: ORG,
      name: "Night Cover",
      description: null,
      period_days: 7,
      starts_on: "2026-11-01",
      members: 1,
    },
  ];
  failView = true;
  await page.reload();
  await expect(page.getByTestId("error")).toBeVisible();
});

test("Aspirations covers non-person view, all progress variants, delete, and role framework switch", async ({
  page,
}) => {
  await base(page);
  await stubWorkerPage(page);
  await page.unroute(`**/api/proxy/workers/${WORKER.pid}/aspirations`);
  await json(page, `**/api/proxy/workers/${WORKER.pid}/aspirations`, {
    viewer_is_the_person: false,
    aspirations: [
      {
        pid: "a1",
        kind: "skill",
        skill: "Rust",
        target_level: 4,
        horizon: "within_1y",
        status: "active",
        visibility: "manager",
        note: "Pair regularly",
        on_behalf: true,
        progress: { achieved: true, current_level: 4, gap: 0 },
      },
      {
        pid: "a2",
        kind: "skill",
        skill: "SQL",
        target_level: 3,
        horizon: "within_1y",
        status: "active",
        visibility: "manager",
        note: null,
        on_behalf: false,
        progress: { achieved: false, current_level: null, gap: 3 },
      },
      {
        pid: "a3",
        kind: "role",
        role_label: "Lead Engineer",
        framework: "uk-gdad-pcf",
        horizon: "within_2y",
        status: "active",
        visibility: "manager",
        note: null,
        on_behalf: false,
        progress: { met: 2, requirements: 4 },
      },
      {
        pid: "a4",
        kind: "role",
        role_label: "Systems Architect",
        framework: "esco",
        horizon: "within_2y",
        status: "active",
        visibility: "manager",
        note: null,
        on_behalf: false,
        progress: { have: 3, essential_skills: 5 },
      },
    ],
  });
  await json(page, "**/api/proxy/skills", [{ pid: "s1", name: "Rust" }]);
  await json(page, "**/api/proxy/role-profiles*", [
    {
      pid: "rp1",
      job_title: "Principal Engineer",
      profession: "Engineering",
      role_name: "Software",
      level_order: 5,
    },
  ]);
  await json(page, "**/api/proxy/esco/occupations?*", [
    { uri: "http://data.europa.eu/esco/occupation/1", label: "Nurse" },
  ]);
  let deleted = 0;
  await page.route("**/aspirations/a1", (r) => {
    if (r.request().method() === "DELETE") {
      deleted += 1;
      return r.fulfill({ json: { ok: true } });
    }
    return r.fulfill({ status: 500, json: { error: "save failed" } });
  });

  await page.goto(`/en-001/workers/${WORKER.pid}`);
  const section = page.getByTestId("aspirations");
  await expect(section).toBeVisible();
  await expect(section).toContainText("Systems Architect");
  await expect(section).toContainText("Lead Engineer");
  const row = (what: string) => section.locator("tbody tr", { hasText: what });
  await expect(row("Rust")).toContainText("reached");
  await expect(row("SQL")).toContainText("not declared yet");
  await expect(row("Lead Engineer")).toContainText("2 of 4 requirements met");
  await expect(row("Systems Architect")).toContainText(
    "3 of 5 essential skills",
  );

  // Delete aspiration.
  await section.locator("tbody tr").first().getByRole("button").click();
  await expect.poll(() => deleted).toBe(1);

  // Switch form kind to role and switch framework to esco.
  const selects = section.locator("form select");
  await selects.nth(0).selectOption("role");
  const levels = section.getByRole("combobox", { name: "Role level" });
  await expect(levels.locator("option")).toHaveText([
    "Choose a role level…",
    "Principal Engineer",
  ]);
  await selects.nth(1).selectOption("esco");
  await expect(levels).toHaveCount(0);
  await section
    .getByRole("textbox", { name: "Search occupations" })
    .fill("Nur");
  await section.getByRole("button", { name: "Search", exact: true }).click();
  await expect(section.getByRole("button", { name: "Nurse" })).toBeVisible();
});

test("consultations page covers multi-org switch, empty bodies notice, and open/timeline/begin errors", async ({
  page,
}) => {
  await base(page);
  await page.unroute("**/api/proxy/me/organizations/scope");
  await json(page, "**/api/proxy/me/organizations/scope", [ORG, ORG2]);

  const body1 = {
    pid: "b1",
    organization_ref: ORG,
    name: "Care Union",
    kind: "union",
    basis: "other",
    recognised_on: "2020-03-01",
    contact_role: "HR lead",
    units: 1,
  };
  const cons1 = {
    pid: "c1",
    organization_ref: ORG,
    body_pid: "b1",
    plan_pid: null,
    establishment: "Leeds site",
    profile: "great_britain",
    establishment_size: 200,
    dismissals: 25,
    earliest_termination_on: "2027-03-01",
    topics: ["redundancy"],
    document_ref: null,
    started_on: null,
    ended_on: null,
    outcome: "open",
    agreement_pid: null,
  };

  await page.route("**/api/proxy/recognised-bodies?*", (r) => {
    const url = r.request().url();
    if (url.includes(encodeURIComponent(ORG2))) {
      return r.fulfill({ json: { bodies: [] } });
    }
    return r.fulfill({ json: { bodies: [body1] } });
  });
  await page.route("**/api/proxy/consultations?*", (r) => {
    const url = r.request().url();
    if (url.includes(encodeURIComponent(ORG2))) {
      return r.fulfill({ json: { consultations: [] } });
    }
    return r.fulfill({ json: { consultations: [cons1] } });
  });
  await page.route("**/api/proxy/consultations", (r) =>
    r.fulfill({ status: 500, json: { error: "open failed" } }),
  );
  await page.route("**/api/proxy/consultations/c1/timeline", (r) =>
    r.fulfill({ status: 500, json: { error: "timeline failed" } }),
  );
  await page.route("**/api/proxy/consultations/c1/begin", (r) =>
    r.fulfill({ status: 500, json: { error: "begin failed" } }),
  );

  await page.goto("/en-001/consultations");
  await expect(page.getByTestId("cs-row")).toBeVisible();

  // Timeline failure -> row-error; begin form failure -> row-error.
  await page.getByTestId("cs-timeline").click();
  await expect(page.getByTestId("row-error")).toBeVisible();
  await page.getByTestId("cs-began").fill("2027-01-15");
  await page.getByTestId("cs-begin").click();
  await expect(page.getByTestId("row-error")).toBeVisible();

  // Open consultation failure -> top error banner.
  await page.getByTestId("cs-establishment").fill("York site");
  await page.getByTestId("cs-size").fill("100");
  await page.getByTestId("cs-dismissals").fill("25");
  await page.getByTestId("cs-termination").fill("2027-06-01");
  await page.getByTestId("cs-open").click();
  await expect(page.getByTestId("error")).toBeVisible();

  // Switch org to ORG2 -> shows cs-need-body.
  await page.getByTestId("cs-organization").selectOption(ORG2);
  await expect(page.getByTestId("cs-need-body")).toBeVisible();
});

test("cpd page covers invalid numbers, write errors, and worker load failure", async ({
  page,
}) => {
  await base(page);
  await json(page, "**/api/proxy/skills", [{ pid: "s1", name: "Ethics" }]);
  await json(page, "**/api/proxy/cpd/overview", {
    derivation: "",
    headcount: 1,
    requirements: [],
    registrations: { expiring: 0, expired: 0 },
  });
  await json(page, "**/api/proxy/cpd-requirements", [
    {
      pid: "r1",
      name: "Annual CPD",
      unit: "hours",
      required: 30,
      period_start: "2026-01-01",
      period_end: "2026-12-31",
      job_title: null,
    },
  ]);
  await page.route("**/api/proxy/cpd-requirements/r1", (r) =>
    r.fulfill({ status: 500, json: { error: "req write failed" } }),
  );
  await page.route("**/api/proxy/cpd-requirements", (r) => {
    if (r.request().method() === "POST") {
      return r.fulfill({ status: 500, json: { error: "create failed" } });
    }
    return r.fulfill({
      json: [
        {
          pid: "r1",
          name: "Annual CPD",
          unit: "hours",
          required: 30,
          period_start: "2026-01-01",
          period_end: "2026-12-31",
          job_title: null,
        },
      ],
    });
  });
  await page.route(`**/api/proxy/workers/${WORKER.pid}/cpd-progress`, (r) =>
    r.fulfill({ status: 500, json: { error: "progress down" } }),
  );
  await json(page, `**/api/proxy/workers/${WORKER.pid}/cpd-entries`, []);

  await page.goto("/en-001/cpd");
  const row = page.getByTestId("cpd-requirement-r1");
  await expect(row).toBeVisible();

  // Trigger invalid required amount -> amountOf error branch.
  await row.getByTestId("cpd-correct").click();
  await row.getByTestId("cpd-edit-required").fill("0");
  await row.getByRole("button", { name: /save/i }).click();
  await expect(page.getByTestId("error")).toBeVisible();

  // Trigger saveEdit 500 error branch, then cancel edit and trigger withdraw 500 error branch.
  await row.getByTestId("cpd-edit-required").fill("35");
  await row.getByRole("button", { name: /save/i }).click();
  await expect(page.getByTestId("error")).toBeVisible();
  await row.getByRole("button", { name: /cancel/i }).click();

  await row.getByTestId("cpd-withdraw").click();
  await row.getByTestId("cpd-withdraw-confirm").click();
  await expect(page.getByTestId("error")).toBeVisible();
});

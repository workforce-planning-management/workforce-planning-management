// Tolerances on a workforce plan (WPM-R140): red, amber, green shown as a colour, a shape and a word, with
// an unknown shown as unknown. The API is stubbed per test; an unstubbed /api/proxy call 404s loudly.

import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";
import { settled, useTheme } from "./support";

const PLAN = "11111111-1111-4111-8111-111111111111";

async function signIn(page: Page) {
  await page.context().addCookies([
    {
      name: "__Host-mxi_session",
      value: "tolerance-spec-session",
      domain: "localhost",
      path: "/",
      httpOnly: true,
      secure: true,
      sameSite: "Lax",
    },
  ]);
}

const dimension = (
  name: string,
  unit: string,
  over: Record<string, unknown>,
) => ({
  dimension: name,
  unit,
  set: true,
  limit: 100,
  amber_percent: 75,
  deviation: 0,
  rag: "green",
  basis: `basis of ${name}`,
  reason: null,
  escalation: null,
  ...over,
});

const TOLERANCES = {
  derivation: "a tolerance is the largest deviation the plan may have",
  as_of: "2026-10-20",
  overall: "red",
  breaches_without_escalation: 1,
  dimensions: [
    dimension("time", "calendar_days", {
      deviation: 112,
      limit: 120,
      rag: "amber",
    }),
    dimension("cost", "basis_points", {
      deviation: 10000,
      limit: 20000,
      rag: "green",
    }),
    dimension("resources", "basis_points", {
      deviation: 4000,
      limit: 3000,
      rag: "red",
    }),
    dimension("risk", "roles", {
      set: true,
      limit: 0,
      deviation: null,
      rag: "unknown",
      reason:
        "there is no succession plan in the plan's departments to look at",
    }),
  ],
};

async function stub(page: Page) {
  await page.route("**/api/proxy/**", (route) =>
    route.fulfill({ status: 404, body: "unstubbed: " + route.request().url() }),
  );
  const json = (pattern: string | RegExp, body: unknown) =>
    page.route(pattern, (route) => route.fulfill({ json: body }));
  await json("**/api/proxy/me/organizations", []);
  await json("**/api/proxy/me/organizations/scope", []);
  await json("**/api/proxy/role-profiles**", []);
  await json(/\/api\/proxy\/workforce-plans(\?.*)?$/, [
    {
      pid: PLAN,
      name: "FY27",
      organization_ref: "organization:33333333-3333-4333-8333-333333333333",
      horizon_start: "2026-01-01",
      horizon_end: "2027-12-31",
      status: "active",
      attrition_bp: 1000,
      demand_lines: 0,
    },
  ]);
  await json(/\/api\/proxy\/workforce-plans\/[^/]+\/versions$/, []);
  await json(`**/api/proxy/workforce-plans/${PLAN}`, {
    pid: PLAN,
    name: "FY27",
    organization_ref: "organization:33333333-3333-4333-8333-333333333333",
    horizon_start: "2026-01-01",
    horizon_end: "2027-12-31",
    rationale: null,
    attrition_bp: 1000,
    budget_minor: 10000000,
    budget_currency: "GBP",
    on_cost_bp: 0,
    status: "active",
    demand_lines: [],
    objectives: [],
  });
  await json(`**/api/proxy/workforce-plans/${PLAN}/forecast`, {
    derivation: "",
    as_of: "2026-10-20",
    plan: { pid: PLAN, name: "FY27", status: "active" },
    assumptions: {
      attrition_bp: 1000,
      attrition_source: "plan_assumption",
      hires_assumed: 0,
    },
    departments: [],
    programmes: [],
  });
  await json(`**/api/proxy/workforce-plans/${PLAN}/alignment`, {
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
  });
  await json(`**/api/proxy/workforce-plans/${PLAN}/escalations`, []);
  await json(`**/api/proxy/workforce-plans/${PLAN}/cost`, {
    derivation: "",
    currency: "GBP",
    salary_visible: true,
    assumptions: { on_cost_bp: 0 },
    groups: [],
    total_annual_cost_minor: 0,
    uncosted_groups: 0,
    affordability: null,
  });
}

test.describe("tolerances", () => {
  test("a cost with groups left out says over budget, and never within it", async ({
    page,
  }) => {
    await signIn(page);
    await stub(page);
    await page.route(
      `**/api/proxy/workforce-plans/${PLAN}/tolerances`,
      (route) => route.fulfill({ json: TOLERANCES }),
    );
    let within: boolean | null = null;
    await page.route(`**/api/proxy/workforce-plans/${PLAN}/cost`, (route) =>
      route.fulfill({
        json: {
          derivation: "",
          currency: "GBP",
          salary_visible: true,
          assumptions: { on_cost_bp: 0 },
          groups: [],
          total_annual_cost_minor: 100_000,
          uncosted_groups: 1,
          affordability: {
            budget_minor: 200_000,
            remaining_minor: null,
            within_budget: within,
          },
        },
      }),
    );
    await page.goto("/en-001/planning");
    const total = page.getByTestId("plan-cost-total");
    await expect(total).toContainText("2,000");
    await expect(total).not.toContainText("within budget");
    await expect(total).not.toContainText("over budget");
    within = false;
    await page.reload();
    await expect(total).toContainText("over budget");
    await expect(total).not.toContainText("remaining");
  });

  test("each dimension shows a colour, a shape and a word, and an unknown is not green", async ({
    page,
  }) => {
    await signIn(page);
    await stub(page);
    await page.route(
      `**/api/proxy/workforce-plans/${PLAN}/tolerances`,
      (route) => route.fulfill({ json: TOLERANCES }),
    );
    await page.goto("/en-001/planning");

    const table = page.getByTestId("plan-tolerances");
    await expect(table).toBeVisible();
    for (const [name, rag, word] of [
      ["time", "amber", "Amber"],
      ["cost", "green", "Green"],
      ["resources", "red", "Red"],
      ["risk", "unknown", "Unknown"],
    ]) {
      const chip = page.getByTestId(`tolerance-${name}`).locator(".chip.rag");
      await expect(chip).toHaveAttribute("data-rag", rag);
      await expect(chip).toContainText(word);
      await expect(chip.locator(".shape")).toHaveAttribute(
        "aria-hidden",
        "true",
      );
    }
    // look at it: light and dark, in test-results/
    await table.screenshot({ path: "test-results/tolerance-light.png" });
    await page.emulateMedia({ colorScheme: "dark" });
    await table.screenshot({ path: "test-results/tolerance-dark.png" });
    await page.emulateMedia({ colorScheme: "light" });
    // the overall chip is next to the heading
    await expect(
      page.getByRole("heading", { name: /Tolerances/ }).locator(".chip.rag"),
    ).toHaveAttribute("data-rag", "red");
    // a deviation that cannot be worked out is shown as unknown, never as a number
    await expect(page.getByTestId("tolerance-risk")).toContainText("Unknown");
    await expect(page.getByTestId("tolerance-time")).toContainText("112");
  });

  test("setting a tolerance sends the limit and the amber share for that dimension", async ({
    page,
  }) => {
    await signIn(page);
    await stub(page);
    const sent: Array<{ method: string; url: string; body: string | null }> =
      [];
    await page.route(
      `**/api/proxy/workforce-plans/${PLAN}/tolerances**`,
      (route) => {
        const request = route.request();
        if (request.method() !== "GET") {
          sent.push({
            method: request.method(),
            url: new URL(request.url()).pathname,
            body: request.postData(),
          });
          return route.fulfill({ json: {} });
        }
        return route.fulfill({ json: TOLERANCES });
      },
    );
    await page.goto("/en-001/planning");
    const row = page.getByTestId("tolerance-time");
    await row.getByLabel(/Tolerance \(largest deviation allowed\)/).fill("30");
    await row.getByLabel(/Amber from/).fill("50");
    await row.getByRole("button", { name: "Set tolerance" }).click();
    await expect.poll(() => sent.length).toBe(1);
    expect(sent[0]?.method).toBe("PUT");
    expect(sent[0]?.url).toMatch(/\/tolerances\/time$/);
    expect(JSON.parse(sent[0]?.body ?? "{}")).toEqual({
      limit: 30,
      amber_percent: 50,
    });
    await row.getByRole("button", { name: "Remove" }).click();
    await expect.poll(() => sent.length).toBe(2);
    expect(sent[1]?.method).toBe("DELETE");
  });

  test("a blank amber share is not sent, and a dimension with no tolerance shows no number", async ({
    page,
  }) => {
    await signIn(page);
    await stub(page);
    const sent: unknown[] = [];
    const unset = {
      ...TOLERANCES,
      dimensions: TOLERANCES.dimensions.map((d) =>
        d.dimension === "cost"
          ? {
              ...d,
              set: false,
              limit: null,
              amber_percent: null,
              rag: "not_set",
            }
          : d,
      ),
    };
    await page.route(
      `**/api/proxy/workforce-plans/${PLAN}/tolerances**`,
      (route) => {
        const request = route.request();
        if (request.method() !== "GET") {
          sent.push(request.postDataJSON());
          return route.fulfill({ json: {} });
        }
        return route.fulfill({ json: unset });
      },
    );
    await page.goto("/en-001/planning");
    const row = page.getByTestId("tolerance-cost");
    const limit = row.getByLabel(/Tolerance \(largest deviation allowed\)/);
    const amber = row.getByLabel(/Amber from/);
    // Nothing is saved for this dimension: neither field invents a number (WPM-T723).
    await expect(limit).toHaveValue("");
    await expect(amber).toHaveValue("");
    // With no limit there is nothing to save.
    await row.getByRole("button", { name: "Set tolerance" }).click();
    await limit.fill("250");
    await row.getByRole("button", { name: "Set tolerance" }).click();
    await expect.poll(() => sent.length).toBe(1);
    // The amber share is left out, so the service applies its default: it is not 0, and not null.
    expect(sent[0]).toEqual({ limit: 250 });

    // The plan is read again after a save, which puts the saved values back in the rows: wait for that.
    await expect(limit).toHaveValue("");

    // Clearing a saved amber share sends the limit alone as well.
    const time = page.getByTestId("tolerance-time");
    await expect(time.getByLabel(/Amber from/)).toHaveValue("75");
    await time.getByLabel(/Amber from/).fill("");
    await time.getByRole("button", { name: "Set tolerance" }).click();
    await expect.poll(() => sent.length).toBe(2);
    expect(sent[1]).toEqual({ limit: 120 });
  });

  test("a refused escalation keeps its note, and a saved row leaves another row's text alone", async ({
    page,
  }) => {
    await signIn(page);
    await stub(page);
    let limit = 120;
    await page.route(
      `**/api/proxy/workforce-plans/${PLAN}/tolerances**`,
      (route) => {
        const request = route.request();
        if (request.method() !== "GET") {
          limit = request.postDataJSON().limit;
          return route.fulfill({ json: {} });
        }
        return route.fulfill({
          json: {
            ...TOLERANCES,
            dimensions: TOLERANCES.dimensions.map((d) =>
              d.dimension === "time" ? { ...d, limit } : d,
            ),
          },
        });
      },
    );
    await page.route(
      `**/api/proxy/workforce-plans/${PLAN}/escalations`,
      (route) =>
        route.request().method() === "GET"
          ? route.fulfill({ json: [] })
          : route.fulfill({ status: 503, json: { detail: "down" } }),
    );
    await page.goto("/en-001/planning");
    const cell = page.getByTestId("escalation-resources");
    await cell.getByRole("button", { name: "Escalate" }).click();
    const note = cell.getByRole("textbox");
    await note.fill("Two people short since May");
    await cell.getByRole("button", { name: "Escalate" }).last().click();
    await expect(page.getByTestId("error")).toBeVisible();
    await expect(note).toHaveValue("Two people short since May");

    const cost = page
      .getByTestId("tolerance-cost")
      .getByLabel(/Tolerance \(largest deviation allowed\)/);
    await cost.fill("777");
    const time = page.getByTestId("tolerance-time");
    const timeLimit = time.getByLabel(
      /Tolerance \(largest deviation allowed\)/,
    );
    await timeLimit.fill("030");
    await time.getByRole("button", { name: "Set tolerance" }).click();
    // The saved row shows what the service holds; the other row and the note keep what was typed.
    await expect(timeLimit).toHaveValue("30");
    await expect(page.getByTestId("error")).toHaveCount(0);
    await expect(cost).toHaveValue("777");
    await expect(note).toHaveValue("Two people short since May");
  });

  test("a red breach can be escalated and its confirmed decision is kept (WPM-R141)", async ({
    page,
  }) => {
    await signIn(page);
    await stub(page);
    // the plan's tolerances change as the escalation does: first unanswered, then open at level 1
    let open: Record<string, unknown> | null = null;
    const history: Record<string, unknown>[] = [];
    const view = () => ({
      ...TOLERANCES,
      breaches_without_escalation: open ? 0 : 1,
      dimensions: TOLERANCES.dimensions.map((d) =>
        d.dimension === "resources" ? { ...d, escalation: open } : d,
      ),
    });
    const sent: Array<{ method: string; path: string; body: string | null }> =
      [];
    await page.route(
      `**/api/proxy/workforce-plans/${PLAN}/tolerances`,
      (route) => route.fulfill({ json: view() }),
    );
    await page.route(
      `**/api/proxy/workforce-plans/${PLAN}/escalations`,
      (route) => {
        const request = route.request();
        if (request.method() === "GET") return route.fulfill({ json: history });
        sent.push({
          method: "POST",
          path: new URL(request.url()).pathname,
          body: request.postData(),
        });
        open = {
          pid: "e1",
          plan_pid: PLAN,
          plan_name: null,
          dimension: "resources",
          status: "open",
          level: "plan_owner",
          level_number: 1,
          raised_by: null,
          raised_on: "2026-10-20",
          level_raised_on: null,
          days_open: 3,
          note: null,
          at_raise: { rag: "red", deviation: 4000, limit: 3000 },
          decision: null,
          decided_by: null,
          decided_on: null,
          decision_note: null,
          at_decision: null,
        };
        return route.fulfill({ json: open });
      },
    );
    await page.route("**/api/proxy/escalations/e1/**", (route) => {
      const request = route.request();
      sent.push({
        method: request.method(),
        path: new URL(request.url()).pathname,
        body: request.postData(),
      });
      if (request.url().endsWith("/decide")) {
        history.push({
          ...open,
          status: "decided",
          decided_on: "2026-10-24",
          decision: request.postDataJSON().decision,
          decision_note: request.postDataJSON().note,
        });
        open = null;
      }
      return route.fulfill({ json: {} });
    });
    await page.goto("/en-001/planning");

    // the breach is flagged, and only a red or amber dimension offers to escalate
    await expect(page.getByTestId("breaches-without-escalation")).toContainText(
      "1 red with no escalation",
    );
    await expect(
      page.getByTestId("escalation-cost").getByRole("button"),
    ).toHaveCount(0); // green
    await expect(
      page.getByTestId("escalation-risk").getByRole("button"),
    ).toHaveCount(0); // unknown
    const cell = page.getByTestId("escalation-resources");
    await cell.getByRole("button", { name: "Escalate" }).click();
    await cell
      .getByLabel(/Note \(no personal details\)/)
      .fill("the gap is wider than agreed");
    await cell.getByRole("button", { name: "Escalate" }).last().click();
    await expect.poll(() => sent.length).toBe(1);
    expect(sent[0]?.path).toMatch(/\/escalations$/);
    expect(JSON.parse(sent[0]?.body ?? "{}")).toEqual({
      dimension: "resources",
      note: "the gap is wider than agreed",
    });

    // now it is open at level 1: the banner goes, the level and the days open show, and it can go up or be decided
    await expect(page.getByTestId("breaches-without-escalation")).toHaveCount(
      0,
    );
    await expect(cell).toContainText("Level 1: Plan owner");
    await expect(cell).toContainText("3 calendar days open");
    const prompts: string[] = [];
    page.on("dialog", (dialog) => {
      prompts.push(dialog.message());
      return prompts.length % 2 ? dialog.dismiss() : dialog.accept();
    });
    const raise = cell.getByRole("button", { name: "Raise level" });
    await raise.click();
    expect(prompts[0]).toContain("FY27 · Resources");
    expect(sent).toHaveLength(1);
    await raise.click();
    await expect.poll(() => sent.length).toBe(2);
    expect(sent[1]?.path).toMatch(/\/escalations\/e1\/raise-level$/);

    await cell.getByRole("button", { name: "Decide" }).click();
    await page
      .getByTestId("plan-tolerances")
      .screenshot({ path: "test-results/escalation-open.png" });
    const submit = cell.getByRole("button", { name: "Decide" }).last();
    await expect(submit).toBeDisabled(); // a reason is required
    await cell.getByLabel("Decision").selectOption("change_plan");
    await cell.getByLabel(/Why \(required/).fill("bring forward the intake");
    await submit.click();
    expect(prompts[2]).toContain("FY27 · Resources · Change the plan");
    expect(prompts[2]).not.toContain("bring forward");
    expect(sent).toHaveLength(2);
    await expect(cell.getByLabel(/Why/)).toHaveValue(
      "bring forward the intake",
    );
    await submit.click();
    await expect.poll(() => sent.length).toBe(3);
    expect(sent[2]?.path).toMatch(/\/escalations\/e1\/decide$/);
    expect(JSON.parse(sent[2]?.body ?? "{}")).toEqual({
      decision: "change_plan",
      note: "bring forward the intake",
    });
    await expect(page.getByTestId("escalation-history")).toContainText(
      "Change the plan — bring forward the intake",
    );
    await expect(cell.getByRole("button", { name: "Decide" })).toHaveCount(0);
  });
});

test.describe("a plan's budget (WPM-T373, WPM-T376)", () => {
  test("names its own currency, and is read in the page's number format with that currency's minor unit", async ({
    page,
  }) => {
    await signIn(page);
    await stub(page);
    const created: unknown[] = [];
    await page.route("**/api/proxy/workforce-plans", (route) => {
      if (route.request().method() !== "POST") return route.fallback();
      created.push(route.request().postDataJSON());
      return route.fulfill({ json: { pid: PLAN } });
    });
    await page.goto("/de-001/planning");
    await expect(page.getByTestId("plan-currency")).toHaveValue("");
    await page.getByTestId("plan-name").fill("FY28");
    await page
      .getByTestId("plan-org")
      .fill("organization:33333333-3333-4333-8333-333333333333");
    await page.getByTestId("plan-start").fill("2027-01-01");
    await page.getByTestId("plan-end").fill("2027-12-31");
    // A budget with no currency is refused before anything is sent: none is assumed.
    await page.getByTestId("plan-budget").fill("1.234,567");
    await page.getByTestId("plan-create").click();
    await expect(page.getByTestId("error")).toContainText("Währung");
    expect(created).toHaveLength(0);
    // Kuwaiti dinar has three decimals: 1.234,567 KWD is 1,234,567 fils.
    await page.getByTestId("plan-currency").fill("kwd");
    await page.getByTestId("plan-create").click();
    await expect.poll(() => created.length).toBe(1);
    expect(created[0]).toMatchObject({
      name: "FY28",
      budget_minor: 1_234_567,
      budget_currency: "KWD",
    });
  });

  test("no budget sends no currency", async ({ page }) => {
    await signIn(page);
    await stub(page);
    const created: Array<Record<string, unknown>> = [];
    await page.route("**/api/proxy/workforce-plans", (route) => {
      if (route.request().method() !== "POST") return route.fallback();
      created.push(route.request().postDataJSON());
      return route.fulfill({ json: { pid: PLAN } });
    });
    await page.goto("/en-001/planning");
    await page.getByTestId("plan-name").fill("FY28");
    await page
      .getByTestId("plan-org")
      .fill("organization:33333333-3333-4333-8333-333333333333");
    await page.getByTestId("plan-start").fill("2027-01-01");
    await page.getByTestId("plan-end").fill("2027-12-31");
    await page.getByTestId("plan-create").click();
    await expect.poll(() => created.length).toBe(1);
    expect(created[0]).not.toHaveProperty("budget_minor");
    expect(created[0]).not.toHaveProperty("budget_currency");
  });

  test("keeps the largest exact budget and refuses the next minor unit before sending", async ({
    page,
  }) => {
    await signIn(page);
    await stub(page);
    const created: Array<Record<string, unknown>> = [];
    await page.route("**/api/proxy/workforce-plans", (route) => {
      if (route.request().method() !== "POST") return route.fallback();
      created.push(route.request().postDataJSON());
      return route.fulfill({ json: { pid: PLAN } });
    });
    await page.goto("/en-001/planning");
    await page.getByTestId("plan-name").fill("Exact budget");
    await page
      .getByTestId("plan-org")
      .fill("organization:33333333-3333-4333-8333-333333333333");
    await page.getByTestId("plan-start").fill("2027-01-01");
    await page.getByTestId("plan-end").fill("2027-12-31");
    await page.getByTestId("plan-currency").fill("CLF");
    await page.getByTestId("plan-budget").fill("900719925474.0991");
    await page.getByTestId("plan-create").click();
    await expect.poll(() => created.length).toBe(1);
    expect(created[0]).toMatchObject({
      budget_minor: Number.MAX_SAFE_INTEGER,
      budget_currency: "CLF",
    });

    await page.getByTestId("plan-name").fill("Unsafe budget");
    await page.getByTestId("plan-budget").fill("900719925474.0992");
    await page.getByTestId("plan-create").click();
    await expect(page.getByTestId("error")).toBeVisible();
    expect(created).toHaveLength(1);
  });
});

test.describe("a plan's percentages (WPM-T375)", () => {
  test("are read in the page's number format and sent as basis points; a non-number is refused", async ({
    page,
  }) => {
    await signIn(page);
    await stub(page);
    const created: Array<Record<string, unknown>> = [];
    await page.route("**/api/proxy/workforce-plans", (route) => {
      if (route.request().method() !== "POST") return route.fallback();
      created.push(route.request().postDataJSON());
      return route.fulfill({ json: { pid: PLAN } });
    });
    await page.goto("/de-001/planning");
    await page.getByTestId("plan-name").fill("FY28");
    await page
      .getByTestId("plan-org")
      .fill("organization:33333333-3333-4333-8333-333333333333");
    await page.getByTestId("plan-start").fill("2027-01-01");
    await page.getByTestId("plan-end").fill("2027-12-31");
    // A decimal comma, as a German page writes it; a full stop is a group mark here, not a decimal.
    await page.getByTestId("plan-attrition").fill("zwölf");
    await page.getByTestId("plan-create").click();
    await expect(page.getByTestId("error")).toContainText("2,5");
    expect(created).toHaveLength(0);
    await page.getByTestId("plan-attrition").fill("12,5");
    await page.getByTestId("plan-on-cost").fill("28,3");
    await page.getByTestId("plan-create").click();
    await expect.poll(() => created.length).toBe(1);
    expect(created[0]).toMatchObject({ attrition_bp: 1250, on_cost_bp: 2830 });
  });
});

const axeOf = async (page: Page) =>
  (
    await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa"]).analyze()
  ).violations.map((v) => `${v.id}: ${v.nodes[0]?.target.join(" ")}`);

test.describe("a plan in the list that could not be read (WPM-T722)", () => {
  test("is named, the others still show, and the selected plan is read once", async ({
    page,
  }) => {
    const OTHER = "99999999-9999-4999-8999-999999999999";
    await signIn(page);
    await stub(page);
    await page.route(
      `**/api/proxy/workforce-plans/${PLAN}/tolerances`,
      (route) => route.fulfill({ json: TOLERANCES }),
    );
    const row = (pid: string, name: string) => ({
      pid,
      name,
      organization_ref: "organization:33333333-3333-4333-8333-333333333333",
      horizon_start: "2026-01-01",
      horizon_end: "2027-12-31",
      status: "active",
      attrition_bp: 1000,
      demand_lines: 2,
    });
    await page.route(/\/api\/proxy\/workforce-plans(\?.*)?$/, (route) =>
      route.request().method() === "GET"
        ? route.fulfill({
            json: [row(PLAN, "FY27"), row(OTHER, "Winter ward")],
          })
        : route.fallback(),
    );
    await page.route(`**/api/proxy/workforce-plans/${OTHER}`, (route) =>
      route.fulfill({ status: 500, json: { description: "boom" } }),
    );
    const reads: string[] = [];
    page.on("request", (request) => {
      const path = new URL(request.url()).pathname;
      if (request.method() === "GET" && /\/workforce-plans\/[^/]+$/.test(path))
        reads.push(path.split("/").pop() ?? "");
    });
    await page.goto("/en-001/planning");

    const note = page.getByTestId("plans-unread");
    await expect(note).toHaveText(
      "Plans that could not be read (1): Winter ward. They are not on the timeline, and their planned headcount is not known.",
    );
    // The plan that was read still shows, with its detail; the one that was not has no figure, not a zero.
    const compare = page.getByTestId("plan-compare");
    await expect(compare).toContainText("FY27");
    await expect(page.getByTestId("plan-tolerances")).toBeVisible();
    const unreadRow = compare
      .getByRole("row")
      .filter({ hasText: "Winter ward" });
    await expect(unreadRow.getByRole("cell").last()).toHaveText("—");
    // One read for each plan in the list, and none again for the plan that is open.
    expect(reads.filter((pid) => pid === PLAN)).toHaveLength(1);
    expect(reads.filter((pid) => pid === OTHER)).toHaveLength(1);

    for (const theme of ["light", "dark"] as const) {
      await useTheme(page, theme);
      await expect(note).toBeVisible();
      await settled(page);
      expect(await axeOf(page), `axe (${theme})`).toEqual([]);
      await note.scrollIntoViewIfNeeded();
      await page.screenshot({ path: `test-results/plans-unread-${theme}.png` });
    }

    await page.goto("/de-001/planning");
    await expect(page.getByTestId("plans-unread")).toContainText(
      "Pläne, die nicht gelesen werden konnten (1): Winter ward.",
    );
  });
});

test.describe("one read for every plan in the list (WPM-T722)", () => {
  const ORG3 = "organization:33333333-3333-4333-8333-333333333333";
  const pidOf = (n: number) => `9999999${n}-9999-4999-8999-999999999999`;
  const line = (n: number, headcount: number) => ({
    pid: `777777${String(n).padStart(2, "0")}-7777-4777-8777-777777777777`,
    department: `Ward ${n}`,
    role_profile_pid: null,
    job_title: null,
    target_on: "2026-06-01",
    target_headcount: headcount,
    target_fte: null,
    basis: "permanent",
    expected_ends_on: null,
    programme_ref: null,
    note: null,
  });
  const row = (
    pid: string,
    name: string,
    lines: ReturnType<typeof line>[],
  ) => ({
    pid,
    name,
    organization_ref: ORG3,
    horizon_start: "2026-01-01",
    horizon_end: "2027-12-31",
    status: "active",
    attrition_bp: 1000,
    demand_lines: lines.length,
    target_headcount_total:
      lines.length === 0
        ? null
        : lines.reduce((sum, l) => sum + l.target_headcount, 0),
    demand_line_items: lines,
  });
  /** The open plan (the suite's own) and `others` more, each with two lines; the last has none. */
  const rows = (others: number) => [
    row(PLAN, "FY27", [line(0, 4)]),
    ...Array.from({ length: others }, (_, i) =>
      row(
        pidOf(i + 1),
        `Plan ${i + 1}`,
        i === others - 1 ? [] : [line(2 * i + 1, 10 + i), line(2 * i + 2, 1)],
      ),
    ),
  ];

  async function open(page: Page, others: number) {
    await signIn(page);
    await stub(page);
    await page.route(
      `**/api/proxy/workforce-plans/${PLAN}/tolerances`,
      (route) => route.fulfill({ json: TOLERANCES }),
    );
    const calls = { list: [] as URL[], plan: [] as string[] };
    await page.route(/\/api\/proxy\/workforce-plans(\?.*)?$/, (route) => {
      if (route.request().method() !== "GET") return route.fallback();
      calls.list.push(new URL(route.request().url()));
      return route.fulfill({ json: rows(others) });
    });
    page.on("request", (request) => {
      const path = new URL(request.url()).pathname;
      if (request.method() === "GET" && /\/workforce-plans\/[^/]+$/.test(path))
        calls.plan.push(path.split("/").pop() ?? "");
    });
    await page.goto("/en-001/planning");
    await expect(page.getByTestId("plan-tolerances")).toBeVisible();
    return calls;
  }

  for (const others of [2, 7])
    test(`${others + 1} plans: one list read, and no plan read but the open one's`, async ({
      page,
    }) => {
      const calls = await open(page, others);
      const compare = page.getByTestId("plan-compare");
      await expect(compare.getByRole("row")).toHaveCount(others + 2);
      expect(calls.list).toHaveLength(1);
      expect(calls.list[0]?.searchParams.get("include")).toBe("demand_lines");
      // The open plan is read once, for its objectives; no other plan is read at all.
      expect(calls.plan).toEqual([PLAN]);

      // The headcount is the service's total; a plan with no lines has a dash, never 0.
      const cellOf = (name: string) =>
        compare
          .getByRole("row")
          .filter({ hasText: name })
          .getByRole("cell")
          .last();
      await expect(cellOf("FY27")).toHaveText("4");
      await expect(cellOf("Plan 1")).toHaveText("11");
      await expect(cellOf(`Plan ${others}`)).toHaveText("—");
      // The timeline is drawn from the lines the list carried.
      await expect(page.getByText("Ward 1 · 10").first()).toBeAttached();
      await expect(page.getByTestId("plans-unread")).toHaveCount(0);
    });

  test("a failed list read is an error, and no list or figure is drawn as empty", async ({
    page,
  }) => {
    await signIn(page);
    await stub(page);
    await page.route(/\/api\/proxy\/workforce-plans(\?.*)?$/, (route) =>
      route.request().method() === "GET"
        ? route.fulfill({ status: 500, json: { description: "boom" } })
        : route.fallback(),
    );
    await page.goto("/en-001/planning");
    await expect(page.getByTestId("error")).toBeVisible();
    // Not "No plans yet", and no table of figures: nothing is known about the list.
    await expect(page.getByTestId("plan-compare")).toHaveCount(0);
    await expect(page.getByText("No plans yet")).toHaveCount(0);
    for (const theme of ["light", "dark"] as const) {
      await useTheme(page, theme);
      await expect(page.getByTestId("error")).toBeVisible();
      await settled(page);
      expect(await axeOf(page), `axe (${theme})`).toEqual([]);
    }
  });
});

test.describe("editing a plan (WPM-R36, WPM-R38, WPM-R326)", () => {
  const path = `**/api/proxy/workforce-plans/${PLAN}`;
  const when = "2027-06-01";
  const ward = {
    pid: "line",
    department: "Ward",
    target_on: when,
    target_headcount: 3,
    target_fte: 2.5,
    basis: "permanent",
  };
  let linked: string[];
  test.beforeEach(async ({ page }) => {
    linked = [];
    await signIn(page);
    await stub(page);
    await page.route(path, (route) =>
      route.fulfill({
        json: {
          pid: PLAN,
          name: "FY27",
          status: "active",
          horizon_start: "2026-01-01",
          horizon_end: "2027-12-31",
          demand_lines: [{ ...ward, objective_pids: linked }],
          objectives: [{ pid: "cover", title: "Extend hours" }],
        },
      }),
    );
    await page.route(path + "/tolerances", (route) =>
      route.fulfill({ json: TOLERANCES }),
    );
  });

  test("a refused link reverts and a failed forecast leaves the new link readable", async ({
    page,
  }) => {
    const sent: string[][] = [];
    let fail = false;
    await page.route(path + "/forecast", (route) =>
      fail ? route.fulfill({ status: 503, json: {} }) : route.fallback(),
    );
    await page.route(path + "/demand-lines/line/objectives", (route) => {
      sent.push(route.request().postDataJSON().objective_pids);
      if (sent.length === 1) return route.fulfill({ status: 422, json: {} });
      linked = sent.at(-1)!;
      fail = sent.length === 2;
      return route.fulfill({ json: {} });
    });
    await page.goto("/en-001/planning");
    const box = page.getByRole("checkbox", {
      name: "Ward serves Extend hours",
    });
    await expect(page.getByTestId("plan-forecast")).toBeVisible();
    await box.click();
    await expect(page.getByTestId("error")).toBeVisible();
    await expect(box).not.toBeChecked();
    await box.click();
    const retry = page.getByRole("button", { name: "Try again" });
    await expect(retry).toBeVisible();
    await expect(box).toBeChecked();
    await expect(page.getByTestId("plan-forecast")).toHaveCount(0);
    await expect(page.getByTestId("plan-cost-total")).toBeVisible();
    fail = false;
    await retry.click();
    await expect(page.getByTestId("plan-forecast")).toBeVisible();
    await expect(retry).toHaveCount(0);
    await box.click();
    await expect.poll(() => sent).toEqual([["cover"], ["cover"], []]);
    await expect(box).not.toBeChecked();
  });

  test("a slow save leaves a newer objective alone and waits before another write", async ({
    page,
  }) => {
    const sent: string[] = [];
    let finish!: () => void;
    const pending = new Promise<void>((resolve) => {
      finish = resolve;
    });
    await page.route(path + "/objectives", async (route) => {
      sent.push(route.request().postDataJSON().title);
      await pending;
      await route.fulfill({ json: { pid: "second" } });
    });
    await page.goto("/en-001/planning");
    const title = page.getByTestId("objective-title");
    const add = page.locator("form").filter({ has: title }).getByRole("button");
    await title.fill("Open weekends");
    await add.click();
    await expect.poll(() => sent).toEqual(["Open weekends"]);
    await title.fill("Open evenings");
    const waiting = await add.isDisabled();
    finish();
    await expect(add).toBeEnabled();
    await expect(title).toHaveValue("Open evenings");
    expect(waiting).toBe(true);
    await add.click();
    await expect(title).toHaveValue("");
    expect(sent).toEqual(["Open weekends", "Open evenings"]);
  });

  test("a slow tolerance save preserves later edits in the same row (WPM-R140)", async ({
    page,
  }) => {
    let finish!: () => void;
    const pending = new Promise<void>((resolve) => {
      finish = resolve;
    });
    const sent: unknown[] = [];
    await page.route(path + "/tolerances/time", async (route) => {
      sent.push(route.request().postDataJSON());
      await pending;
      await route.fulfill({ json: {} });
    });
    await page.goto("/en-001/planning");
    const time = page.getByTestId("tolerance-time");
    const limit = time.getByLabel(/Tolerance \(largest/);
    await limit.fill("55");
    const save = time.getByRole("button", { name: "Set tolerance" });
    await save.click();
    await expect.poll(() => sent.length).toBe(1);
    await limit.fill("66");
    const waiting = await save.isDisabled();
    finish();
    await expect(save).toBeEnabled();
    await expect(limit).toHaveValue("66");
    expect(waiting).toBe(true);
  });

  test("archive by name from the board or the open plan, and ignore a cancelled move", async ({
    page,
  }) => {
    const writes: unknown[] = [];
    await page.route(path + "/status", (route) => {
      writes.push(route.request().postDataJSON());
      return route.fulfill({ json: {} });
    });
    const questions: string[] = [];
    page.on("dialog", (d) => {
      questions.push(d.message());
      return questions.length === 1 ? d.dismiss() : d.accept();
    });
    await page.goto("/en-001/planning");
    await page.getByRole("button", { name: "Mark archived" }).click();
    expect(questions[0]).toContain("Mark archived\nFY27");
    expect(writes).toHaveLength(0);
    await page.getByRole("button", { name: /Move FY27/ }).click();
    await page.getByRole("option", { name: /archived/i }).click();
    expect(questions[1]).toEqual(questions[0]);
    await expect.poll(() => writes).toEqual([{ to: "archived" }]);
  });

  test("removing a demand line asks before deleting its objective links", async ({
    page,
  }) => {
    linked = ["cover"];
    const requests: string[] = [];
    await page.route(path + "/demand-lines/line", (route) => {
      requests.push(route.request().method());
      return route.fulfill({ json: {} });
    });
    const prompts: string[] = [];
    page.on("dialog", (dialog) => {
      prompts.push(dialog.message());
      return prompts.length === 1 ? dialog.dismiss() : dialog.accept();
    });
    await page.goto("/en-001/planning");
    const row = page.getByRole("row").filter({ hasText: "Ward" });
    const remove = row.getByRole("button", { name: "Remove" });
    await remove.click();
    expect(prompts[0]).toMatch(/FY27 · Ward .*2027/);
    expect(requests).toHaveLength(0);
    await expect(row.getByRole("checkbox")).toBeChecked();
    await remove.click();
    await expect.poll(() => requests).toEqual(["DELETE"]);
  });

  test("switching plans keeps drafts and late replies off the next plan", async ({
    page,
  }) => {
    const other = "99999999-9999-4999-8999-999999999999";
    const row = (pid: string, name: string) => ({
      pid,
      name,
      status: "active",
      horizon_start: "2026-01-01",
      horizon_end: "2027-12-31",
      demand_lines: 0,
      demand_line_items: [],
      target_headcount_total: null,
    });
    await page.route(/\/api\/proxy\/workforce-plans(\?.*)?$/, (route) =>
      route.fulfill({ json: [row(PLAN, "FY27"), row(other, "Summer")] }),
    );
    const second = `**/api/proxy/workforce-plans/${other}`;
    await page.route(second, (route) =>
      route.fulfill({
        json: { ...row(other, "Summer"), demand_lines: [], objectives: [] },
      }),
    );
    await page.route(second + "/*", (route) =>
      route.fulfill({ status: 403, json: {} }),
    );
    let finish!: () => void;
    const pending = new Promise<void>((resolve) => {
      finish = resolve;
    });
    await page.route(path + "/cost", async (route) => {
      await pending;
      await route.fallback();
    });
    await page.goto("/en-001/planning");
    const title = page.getByTestId("objective-title");
    const dept = page.getByTestId("line-department");
    await title.fill("Late shifts");
    await dept.fill("Ward");
    await page
      .getByTestId("plan-compare")
      .getByRole("button", { name: "Summer" })
      .click();
    await expect(page.getByRole("heading", { name: /Summer/ })).toBeVisible();
    const reply = page.waitForResponse((response) =>
      response.url().endsWith(PLAN + "/cost"),
    );
    finish();
    await reply;
    await expect(title).toHaveValue("");
    await expect(dept).toHaveValue("");
    await expect(page.getByTestId("plan-cost-total")).toHaveCount(0);
    await expect(page.getByRole("alert")).toHaveCount(0);
  });

  test("a missing projection never invents supply or hides a skill shortage (WPM-R37)", async ({
    page,
  }) => {
    await page.route(path + "/forecast", (route) =>
      route.fulfill({
        json: {
          derivation: "",
          assumptions: {
            attrition_bp: null,
            attrition_source: "insufficient_history",
            hires_assumed: 0,
          },
          programmes: [],
          departments: [
            {
              department: "Ward",
              target_on: when,
              opening_headcount: 2,
              planned_demand: 3,
              projected_supply: null,
              headcount_gap: null,
              fte_gap: null,
              levers: null,
              demand_by_basis: [{ basis: "permanent", headcount: 3, fte: 2.5 }],
              supply_by_basis: {},
              supply_assumptions: [],
              competency_gaps: [
                {
                  job_title: "Nurse",
                  skill: "Triage",
                  importance: "critical",
                  min_proficiency: 3,
                  needed: 3,
                  proficient_now: 1,
                  shortfall: 2,
                  reskill_pool: 1,
                },
              ],
            },
          ],
        },
      }),
    );
    await page.route(path + "/alignment", (route) =>
      route.fulfill({
        json: {
          derivation: "",
          aligned_share: null,
          unresourced_objectives: ["Train staff"],
          unaligned_demand_lines: [ward],
          critical_roles_without_bench: {
            in_plan_departments: 1,
            all_departments: 2,
          },
        },
      }),
    );
    await page.goto("/en-001/planning");
    await expect(page.getByTestId("plan-assumptions")).toContainText(
      "insufficient history",
    );
    const table = page.getByTestId("plan-forecast");
    await expect(table.getByRole("row").nth(1).getByRole("cell")).toHaveText([
      "Ward",
      /2027/,
      "2",
      "3",
      "—",
      "—",
      "—",
    ]);
    await expect(page.getByTestId("forecast-contract")).toHaveCount(0);
    await expect(table).toContainText("Nurse: Triage");
    await expect(table).toContainText("shortfall 2");
    await expect(
      page.getByText(/Objectives with no demand behind/),
    ).toContainText("Train staff");
    await expect(page.getByText(/Demand serving no objective/)).toContainText(
      "Ward",
    );
    await page.goto("/de-001/planning");
    await expect(page.getByTestId("forecast-basis")).toContainText("2,5");
    await expect(
      page.getByRole("cell", { name: "2,5", exact: true }),
    ).toBeVisible();
  });

  test("the FTE gap uses the reader's decimal mark (WPM-R37)", async ({
    page,
  }) => {
    await page.route(path + "/forecast", (route) =>
      route.fulfill({
        json: {
          derivation: "",
          assumptions: {
            attrition_bp: 0,
            attrition_source: "plan_assumption",
            hires_assumed: 0,
          },
          programmes: [],
          departments: [
            {
              department: "Ward",
              target_on: when,
              opening_headcount: 2,
              planned_demand: 3,
              projected_supply: 2,
              headcount_gap: 1,
              fte_gap: 0.75,
              levers: ["hire"],
              demand_by_basis: [{ basis: "permanent", headcount: 3, fte: 2.5 }],
              supply_by_basis: { permanent: { headcount: 2, fte: 1.75 } },
              supply_assumptions: [],
              competency_gaps: [],
            },
          ],
        },
      }),
    );
    await page.goto("/de-001/planning");
    await expect(page.getByTestId("forecast-basis")).toContainText(
      "2,5 → 1,75",
    );
    await expect(page.getByTestId("forecast-fte-gap")).toContainText("0,75");
  });

  test("retrying the role list keeps demand drafts and reads no plans", async ({
    page,
  }) => {
    let failed = true;
    await page.route("**/api/proxy/role-profiles**", (route) =>
      failed
        ? route.fulfill({ status: 503, json: {} })
        : route.fulfill({ json: [{ pid: "role", job_title: "Nurse" }] }),
    );
    await page.goto("/en-001/planning");
    await expect(page.getByTestId("roles-error")).toBeVisible();
    const department = page.getByTestId("line-department");
    await department.fill("Ward");
    const reads: string[] = [];
    page.on("request", (request) => {
      if (request.url().includes("/workforce-plans")) reads.push(request.url());
    });
    failed = false;
    await page.getByRole("button", { name: "Try again" }).click();
    await page.getByLabel("Role (optional)").selectOption({ label: "Nurse" });
    await expect(page.getByTestId("roles-error")).toHaveCount(0);
    await expect(department).toHaveValue("Ward");
    expect(reads).toEqual([]);
  });

  test("a costed gap shows the source, the cost and the remaining budget", async ({
    page,
  }) => {
    await page.route(path + "/cost", (route) =>
      route.fulfill({
        json: {
          derivation: "",
          currency: "GBP",
          salary_visible: true,
          assumptions: { on_cost_bp: 0 },
          groups: [
            {
              department: "Ward",
              target_on: when,
              hires_needed: 2,
              unit_cost_minor: 3000000,
              unit_cost_source: "benchmark",
              annual_cost_minor: 6000000,
              reason: null,
            },
          ],
          total_annual_cost_minor: 6000000,
          uncosted_groups: 0,
          affordability: {
            budget_minor: 7000000,
            remaining_minor: 1000000,
            within_budget: true,
          },
        },
      }),
    );
    await page.goto("/en-001/planning");
    const group = page
      .getByTestId("plan-cost")
      .getByRole("row")
      .filter({ hasText: "Ward" });
    await expect(group).toContainText(/benchmark/i);
    await expect(group).toContainText("30,000");
    await expect(group).toContainText("60,000");
    await expect(page.getByTestId("plan-cost-total")).toContainText(
      /within budget .*10,000/,
    );
  });

  test("a failed list can be retried and only a successful empty list says no plans", async ({
    page,
  }) => {
    let reads = 0;
    await page.route(/\/api\/proxy\/workforce-plans(\?.*)?$/, (route) =>
      route.fulfill(++reads === 1 ? { status: 503, json: {} } : { json: [] }),
    );
    await page.goto("/en-001/planning");
    await page.getByRole("button", { name: "Try again" }).click();
    await expect(page.getByTestId("plan-compare")).toHaveText("No plans yet.");
    await expect(page.getByTestId("error")).toHaveCount(0);
  });

  test("a failed tolerance refresh can be retried without losing another note or writing twice", async ({
    page,
  }) => {
    let fail = false;
    let changes = 0;
    await page.route(path + "/tolerances", (route) =>
      fail ? route.fulfill({ status: 503, json: {} }) : route.fallback(),
    );
    await page.route(path + "/tolerances/time", (route) => {
      changes++;
      fail = true;
      return route.fulfill({ json: {} });
    });
    await page.goto("/en-001/planning");
    const cell = page.getByTestId("escalation-resources");
    await cell.getByRole("button", { name: "Escalate" }).click();
    await cell.getByRole("textbox").fill("Two shifts");
    await page
      .getByTestId("tolerance-time")
      .getByRole("button", { name: "Remove" })
      .click();
    await expect(page.getByTestId("plan-tolerances-error")).toBeVisible();
    await expect(page.getByTestId("plan-tolerances")).toHaveCount(0);
    fail = false;
    await page.getByRole("button", { name: "Try again" }).click();
    await expect(cell.getByRole("textbox")).toHaveValue("Two shifts");
    expect(changes).toBe(1);
  });

  for (const theme of ["light", "dark"] as const)
    test(`at phone width every demand column is reachable by keyboard in ${theme} (WPM-R247)`, async ({
      page,
    }) => {
      await page.setViewportSize({ width: 390, height: 844 });
      await page.goto("/en-001/planning");
      await useTheme(page, theme);
      const region = page.getByRole("region", { name: "Demand lines" });
      await expect(region).toHaveAttribute("tabindex", "0");
      await region.focus();
      await region.press("ArrowRight");
      await expect
        .poll(() => region.evaluate((node) => node.scrollLeft))
        .toBeGreaterThan(0);
      await page.keyboard.press("Tab");
      await expect(
        page.getByRole("checkbox", { name: "Ward serves Extend hours" }),
      ).toBeInViewport();
      const remove = region.getByRole("button", { name: "Remove" });
      await page.keyboard.press("Tab");
      await expect(remove).toBeFocused();
      await expect(remove).toBeInViewport({ ratio: 1 });
      expect(await remove.evaluate((node) => node.clientHeight)).toBeLessThan(
        60,
      );
      await region.screenshot({
        path: `test-results/plan-demand-${theme}.png`,
      });
      expect(await axeOf(page)).toEqual([]);
    });

  test("an invalid FTE is refused before the demand is sent", async ({
    page,
  }) => {
    const writes: string[] = [];
    await page.route(path + "/demand-lines", (route) => {
      writes.push(route.request().method());
      return route.fulfill({ json: {} });
    });
    await page.goto("/en-001/planning");
    await page.getByTestId("line-department").fill("Ward");
    await page.getByTestId("line-target").fill(when);
    await page.getByTestId("line-fte").fill("two");
    await page.getByTestId("line-add").click();
    await expect(page.getByTestId("error")).toContainText("FTE");
    expect(writes).toHaveLength(0);
  });
});

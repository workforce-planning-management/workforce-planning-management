// The organization chart by department, level, tenure and location, the chief executive's screen with its figures, capability on the learning
// page, and employee interest on the roles page (WPM-T803). The API is stubbed per test; an unstubbed /api/proxy call 404s loudly.

import { expect, test } from "@playwright/test";
import { WORKER, stubSignedIn } from "./support";
import { base, json, stubRoles } from "./fixtures";

test.describe("The organization chart's other views", () => {
  const person = (n: number, over: Record<string, unknown>) => ({
    pid: `aaaaaaaa-0000-4000-8000-00000000000${n}`,
    display_name: `Person ${n}`,
    job_title: "Engineer",
    department: "engineering",
    tenure: "1_to_3y",
    location: "Cardiff",
    reports: [],
    ...over,
  });

  test("group the same people by department, level, tenure and location, and an unknown location is said", async ({
    page,
  }) => {
    await base(page);
    const chart = [
      person(1, {
        job_title: "Director",
        department: "board",
        tenure: "over_10y",
        reports: [
          person(2, {}),
          person(3, { location: null, tenure: "not_started" }),
        ],
      }),
    ];
    await json(page, "**/api/proxy/org-chart?organization=*", chart);
    await json(page, "**/api/proxy/org-chart/size?organization=*", {
      people: 3,
    });
    await page.goto("/org-chart");
    const section = page.getByTestId("org-chart");
    const view = page.getByTestId("org-view");
    const groups = async () => section.locator("h3").allInnerTexts();
    const people = section.locator("li a");

    await view.selectOption("department");
    await expect(section.locator("h3")).toHaveCount(2);
    expect(await groups()).toEqual(["board (1)", "engineering (2)"]);
    await expect(people).toHaveCount(3);
    await expect(people.first()).toHaveAttribute(
      "href",
      /\/workers\/aaaaaaaa-0000-4000-8000-000000000001$/,
    );

    await view.selectOption("level");
    await expect(section.locator("h3").first()).toHaveText("Level 1 (1)");
    expect(await groups()).toEqual(["Level 1 (1)", "Level 2 (2)"]);

    await view.selectOption("tenure");
    await expect(section.locator("h3")).toHaveCount(3);
    expect((await groups())[0]).toContain("10+ years");
    await expect(people).toHaveCount(3);

    await view.selectOption("location");
    await expect(section).toContainText("Location not recorded");
    expect(await groups()).toHaveLength(2);
    await expect(people).toHaveCount(3);
  });
});

test.describe("The chief executive's screen", () => {
  const metrics = (closing: number) => ({
    period: { from: "2026-01-01", to: "2026-12-24" },
    headcount: { opening: 100, closing },
    leavers: 5,
    turnover_rate: { numerator: 5, denominator: 100, value: 0.05 },
    time_to_fill: { median_days: 41.5, filled: 4 },
  });

  test("states the change, the trend, the findings and the oldest escalation, and the period is in the address", async ({
    page,
  }) => {
    await stubSignedIn(page);
    const asked: string[] = [];
    await page.route(
      "**/api/proxy/workforce-intelligence/metrics**",
      (route) => {
        asked.push(new URL(route.request().url()).search);
        return route.fulfill({ json: metrics(110) });
      },
    );
    await json(page, "**/api/proxy/workforce-intelligence/insights**", {
      period: { from: "2026-01-01", to: "2026-12-24" },
      thresholds: {},
      insights: [
        {
          code: "a_finding_the_page_has_no_words_for",
          severity: "attention",
          observation: "The service's own sentence.",
          suggestion: "",
          params: {},
        },
        {
          code: "another_one",
          severity: "info",
          observation: "A second sentence.",
          suggestion: "",
          params: {},
        },
      ],
    });
    await json(page, "**/api/proxy/escalations?organization=*", [
      { pid: "e1", days_open: 12 },
      { pid: "e2", days_open: null },
    ]);
    await page.goto("/ceo");
    const headcount = page.getByTestId("kpi-headcount");
    await expect(headcount).toContainText("110");
    await expect(headcount.locator(".cx-delta")).toHaveAttribute(
      "data-direction",
      "up",
    );
    await expect(headcount).toContainText("vs start of period");
    await expect(page.getByTestId("kpi-open")).toContainText("41.5");
    // Two organizations are in scope, each with two open.
    const escalations = page.getByTestId("kpi-escalations");
    await expect(escalations).toContainText("4");
    await expect(escalations).toContainText("oldest 12 calendar days");
    const insights = page.getByTestId("ceo-insights");
    await expect(insights).toContainText("The service's own sentence.");
    await expect(insights.locator("li").first()).toContainText("Attention");
    const chart = page.getByTestId("trend-chart");
    await expect(chart.locator("table tr")).toHaveCount(7);
    await chart.locator("svg").hover();
    await expect(chart.locator(".tiptext.strong")).toHaveText("110");
    await expect(page.getByTestId("ceo-not-read")).toHaveCount(0);

    const before = asked.length;
    await page.getByTestId("range-90d").click();
    await expect(page).toHaveURL(/\?range=90d$/);
    await expect(page.getByTestId("range-90d")).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    await expect.poll(() => asked.length).toBeGreaterThan(before);
  });

  test("no escalation, no gap and no finding are said, not left blank", async ({
    page,
  }) => {
    await stubSignedIn(page);
    await json(
      page,
      "**/api/proxy/workforce-intelligence/metrics**",
      metrics(100),
    );
    await json(page, "**/api/proxy/workforce-intelligence/insights**", {
      period: { from: "2026-01-01", to: "2026-12-24" },
      thresholds: {},
      insights: [],
    });
    await json(page, "**/api/proxy/escalations?organization=*", []);
    await page.goto("/ceo");
    await expect(page.getByTestId("kpi-escalations")).toContainText(
      "None open",
    );
    await expect(page.getByTestId("kpi-gaps")).toContainText("No gaps");
    await expect(
      page.getByTestId("kpi-headcount").locator(".cx-delta"),
    ).toHaveAttribute("data-direction", "flat");
  });
});

test.describe("Capability on the learning page", () => {
  test("is read again for another bar, and a thin skill is marked", async ({
    page,
  }) => {
    await stubSignedIn(page);
    const asked: string[] = [];
    await json(page, "**/api/proxy/learning/skills-matrix", {
      as_of: "2026-12-24T00:00:00Z",
      note: "",
      matrix: [],
      gaps: [],
    });
    await json(page, "**/api/proxy/learning/training-analytics", {
      as_of: "2026-12-24",
      horizon: "2027-03-24",
      note: "",
      departments: [],
    });
    await json(page, "**/api/proxy/learning-paths", [
      { pid: "path1", name: "Backend basics", summary: null, steps: 2 },
      { pid: "path2", name: "Leading people", summary: null, steps: 1 },
    ]);
    for (const [pid, name] of [
      ["path1", "Backend basics"],
      ["path2", "Leading people"],
    ])
      await json(page, `**/api/proxy/learning-paths/${pid}/progress`, {
        as_of: "2026-12-24T00:00:00Z",
        path: { pid, name },
        steps: [],
        derivation: "",
        members:
          pid === "path1"
            ? [
                {
                  worker_pid: WORKER.pid,
                  display_name: "Sam Mentee",
                  completed_steps: 1,
                  total_steps: 2,
                },
              ]
            : [],
      });
    await page.route("**/capability**", (route) => {
      const { searchParams } = new URL(route.request().url());
      const bar = `${searchParams.get("min_proficiency")}/${searchParams.get("min_depth")}`;
      asked.push(bar);
      return route.fulfill({
        json: {
          derivation: "Declared levels only.",
          thresholds: { min_proficiency: 3, min_depth: 2 },
          headcount: 12,
          skills_in_catalog: 2,
          adequately_covered: { numerator: 1, denominator: 2, value: 0.5 },
          by_category: {},
          skills: [
            {
              skill: "Rust",
              category: "technical",
              declared_by: 4,
              proficient: 1,
              proficient_departments: 1,
              proficient_share: null,
              status: bar === "5/2" ? "no_proficient" : "thin",
            },
            {
              skill: "SQL",
              category: "technical",
              declared_by: 9,
              proficient: 7,
              proficient_departments: 3,
              proficient_share: null,
              status: "adequate",
            },
          ],
        },
      });
    });
    await page.goto("/learning");
    await expect(page.getByTestId("capability-summary")).toHaveText(
      "Adequately covered skills: 50% (1/2)",
    );
    await expect(page.locator("td.cx-warn")).toHaveText("thin");
    await page.getByLabel("Proficiency bar").selectOption("5");
    await expect(page.locator("td.cx-warn")).toHaveText("nobody proficient");
    await page.getByLabel("Workers needed").selectOption("4");
    await expect.poll(() => asked).toEqual(["3/2", "5/2", "5/4"]);

    // Another path: the last one's members never stay under its name.
    await expect(page.getByText("Sam Mentee")).toBeVisible();
    await page
      .locator("select")
      .filter({ hasText: "Leading people" })
      .selectOption("path2");
    await expect(page.getByText("No one enrolled.")).toBeVisible();
    await expect(page.getByText("Sam Mentee")).toHaveCount(0);
  });
});

test.describe("The roles page", () => {
  test("shows employee interest as counts, and a new profile is chosen once it is made", async ({
    page,
  }) => {
    await base(page);
    await stubRoles(page);
    await json(page, "**/api/proxy/mobility/interest-summary", {
      derivation: "Counts only.",
      targets: [
        {
          target_pid: "q1",
          kind: "requisition",
          title: "Platform Engineer",
          interested: 6,
        },
      ],
    });
    const writes: string[] = [];
    let refuse = true;
    await page.route("**/api/proxy/role-profiles", (route) => {
      if (route.request().method() === "GET") return route.fallback();
      writes.push(route.request().postData() ?? "");
      return refuse
        ? route.fulfill({
            status: 422,
            json: { error: "validation", description: "That title is taken." },
          })
        : route.fulfill({
            json: { pid: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa" },
          });
    });
    await page.goto("/roles");
    await expect(
      page.getByRole("heading", { name: "Employee interest" }),
    ).toBeVisible();
    await expect(
      page.getByRole("cell", { name: "Platform Engineer" }),
    ).toBeVisible();

    const title = page.getByTestId("role-new-title");
    await title.fill("Data engineer");
    await page.getByTestId("role-create").click();
    await expect(page.getByRole("alert")).toBeVisible();
    await expect(title).toHaveValue("Data engineer");
    refuse = false;
    await page.getByTestId("role-create").click();
    await expect(title).toHaveValue("");
    await expect(page.getByRole("alert")).toHaveCount(0);
    expect(writes).toEqual([
      '{"job_title":"Data engineer"}',
      '{"job_title":"Data engineer"}',
    ]);
  });
});

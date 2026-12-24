// Someone with several records chooses which one a page is about, and every call names it (WPM-D269, WPM-T817). The API is stubbed
// per test; an unstubbed /api/proxy call 404s loudly.

import { expect, test, type Page } from "@playwright/test";
import { stubSignedIn } from "./support";

const goal = (worker: string) => ({
  goal: {
    pid: `g-${worker}`,
    worker_pid: worker,
    title: `Goal of ${worker}`,
    description: null,
    period_start: "2026-01-01",
    period_end: "2026-12-31",
    skill_pid: null,
    plan_item_pid: null,
    aligns_to: null,
    status: "agreed",
    proposed_by: "worker",
  },
  measures: [],
  check_ins: [],
});

const slip = (worker: string) => ({
  pid: `s-${worker}`,
  period_start: "2026-07-01",
  period_end: "2026-07-31",
  run_status: "paid",
  currency: "GBP",
  gross_minor: worker === "w1" ? 300000 : 120000,
  statutory_overtime_minor: 0,
  deductions: [],
  net_minor: worker === "w1" ? 235000 : 100000,
  query: null,
});

const due = { standing: "unknown", due_on: null };

/** Two records of one person; every answer is about the record the call names. */
async function twoRecords(page: Page) {
  await stubSignedIn(page);
  await page.route("**/api/proxy/me/organizations", (route) =>
    route.fulfill({
      json: ["w1", "w2"].map((worker_pid) => ({
        pid: `m-${worker_pid}`,
        organization_ref: `organization:${worker_pid}`,
        worker_pid,
        employed: true,
      })),
    }),
  );
  const sent: string[] = [];
  const named = (url: string) => new URL(url).searchParams.get("worker") ?? "";
  await page.route("**/api/proxy/me/payslips*", (route) => {
    const worker = named(route.request().url());
    sent.push(`payslips ${worker}`);
    return route.fulfill({
      json: { payslips: [slip(worker)], year_to_date: null },
    });
  });
  await page.route("**/api/proxy/me/padrs*", (route) => {
    const worker = named(route.request().url());
    sent.push(`padrs ${worker}`);
    return route.fulfill({
      json: {
        worker_pid: worker,
        due,
        padrs: [
          {
            pid: `p-${worker}`,
            status: "draft",
            completed_on: null,
            period_start: worker === "w1" ? "2026-01-01" : "2025-01-01",
            period_end: worker === "w1" ? "2026-12-31" : "2025-12-31",
          },
        ],
        team: [],
      },
    });
  });
  await page.route("**/api/proxy/me/goals*", (route) => {
    sent.push(
      `${route.request().method()} goals ${named(route.request().url())}`,
    );
    return route.fulfill({ json: { pid: "new" } });
  });
  await page.route("**/api/proxy/me/team-goals", (route) =>
    route.fulfill({ json: { team: [] } }),
  );
  await page.route("**/api/proxy/me/team-course-requests", (route) =>
    route.fulfill({ json: { waiting: [] } }),
  );
  await page.route("**/api/proxy/workers/*/goals", (route) => {
    const worker = route.request().url().split("/workers/")[1]!.split("/")[0]!;
    return route.fulfill({
      json: { worker_pid: worker, has_manager: true, goals: [goal(worker)] },
    });
  });
  await page.route("**/api/proxy/workers/*/development-plans", (route) => {
    const worker = route.request().url().split("/workers/")[1]!.split("/")[0]!;
    sent.push(`plans ${worker}`);
    return route.fulfill({ json: { plans: [] } });
  });
  await page.route("**/api/proxy/workers/*/notifications", (route) => {
    const worker = route.request().url().split("/workers/")[1]!.split("/")[0]!;
    return route.fulfill({
      json:
        worker === "w2"
          ? [
              {
                pid: "n1",
                kind: "goal_waiting",
                body: "",
                data: {},
                created_at: "2026-07-01T09:00:00Z",
                read_at: null,
              },
            ]
          : [],
    });
  });
  return sent;
}

test("payslips are those of the record chosen", async ({ page }) => {
  const sent = await twoRecords(page);
  await page.goto("/en-001/me/payslips");
  await expect(page.getByTestId("payslip-net")).toHaveText("£2,350.00");
  // What was typed about one record's payslip does not stay for the other.
  await page.getByTestId("payslip-query-open").click();
  await page.getByTestId("payslip-query-comment").fill("typed for the first");
  await page.getByTestId("record-choice").selectOption("w2");
  await expect(page.getByTestId("payslip-net")).toHaveText("£1,000.00");
  await expect(page.getByTestId("payslip-query-comment")).toHaveCount(0);
  expect(sent).toEqual(["payslips w1", "payslips w2"]);
});

test("a goal is proposed for the record chosen", async ({ page }) => {
  const sent = await twoRecords(page);
  await page.goto("/en-001/me/goals?worker=w2");
  await expect(page.getByTestId("record-choice")).toHaveValue("w2");
  await expect(page.getByTestId("goal")).toContainText("Goal of w2");
  await page.getByTestId("goal-title").fill("Learn to weld");
  await page.getByTestId("goal-start").fill("2026-08-01");
  await page.getByTestId("goal-end").fill("2026-12-31");
  await page.getByTestId("goal-propose").click();
  await expect.poll(() => sent).toContain("POST goals w2");
  expect(sent).not.toContain("POST goals w1");
  await page.getByTestId("record-choice").selectOption("w1");
  await expect(page.getByTestId("goal")).toContainText("Goal of w1");
});

test("reviews and development plans are those of the record chosen", async ({
  page,
}) => {
  const sent = await twoRecords(page);
  await page.goto("/en-001/me/padr");
  await expect(page.getByTestId("padr-line")).toContainText("2026");
  await page.getByTestId("record-choice").selectOption("w2");
  await expect(page.getByTestId("padr-line")).toContainText("2025");
  await page.goto("/en-001/me/development?worker=w2");
  await expect(page.getByTestId("development-none")).toBeVisible();
  expect(sent).toContain("plans w2");
  expect(sent).not.toContain("plans w1");
});

test("the profile page's links keep the record, and so does what is waiting", async ({
  page,
}) => {
  await twoRecords(page);
  await page.goto("/en-001/me");
  await expect(page.getByTestId("my-payslips-link")).toHaveAttribute(
    "href",
    "/en-001/me/payslips?worker=w1",
  );
  // The first record is shown, and the item is for the second.
  await expect(
    page.getByTestId("waiting-item").getByRole("link"),
  ).toHaveAttribute("href", "/en-001/me/goals?worker=w2");
  await page.getByTestId("record-choice").selectOption("w2");
  for (const [link, path] of [
    ["my-payslips-link", "payslips"],
    ["my-goals-link", "goals"],
    ["my-padr-link", "padr"],
    ["my-development-link", "development"],
    ["my-details-link", "details"],
  ] as const) {
    await expect(page.getByTestId(link)).toHaveAttribute(
      "href",
      `/en-001/me/${path}?worker=w2`,
    );
  }
});

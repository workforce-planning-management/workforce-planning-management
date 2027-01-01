// One loader (WPM-T260): on a worker's page a failed secondary panel reports its own error in its own place
// and the rest of the page still shows. The API is stubbed per test; an unstubbed /api/proxy call 404s loudly.

import { expect, test, type Page } from "@playwright/test";

async function signIn(page: Page) {
  await page.context().addCookies([
    {
      name: "__Host-mxi_session",
      value: "loader-spec-session",
      domain: "localhost",
      path: "/",
      httpOnly: true,
      secure: true,
      sameSite: "Lax",
    },
  ]);
}

const WORKER = {
  pid: "11111111-1111-4111-8111-111111111111",
  person_ref: "person:22222222-2222-4222-8222-222222222222",
  upstream_worker_ref: null,
  organization_ref: "organization:33333333-3333-4333-8333-333333333333",
  worker_number: "E-0001",
  display_name: "Test Worker 001",
  status: "active",
  employment_type: "employee",
  fte_percent: 100,
  department: "engineering",
  job_title: "Engineer",
  location: null,
  manager_pid: null,
  salary_minor: null,
  salary_currency: null,
  hired_on: "2026-01-05",
  terminated_on: null,
  engagement_ends_on: null,
};

test.describe("a worker's page loads panel by panel (WPM-T260)", () => {
  test.beforeEach(async ({ page }) => {
    await signIn(page);
    await page.route("**/api/proxy/**", (route) =>
      route.fulfill({
        status: 404,
        body: "unstubbed: " + route.request().url(),
      }),
    );
    for (const list of [
      "onboarding",
      "leave-entitlements",
      "leave-requests",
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
  });

  test("a failed payslips panel says so and hides nothing else", async ({
    page,
  }) => {
    await page.route(`**/api/proxy/workers/${WORKER.pid}/payslips`, (route) =>
      route.fulfill({
        status: 500,
        json: { code: "internal", detail: "payslips are down" },
      }),
    );
    await page.goto(`/workers/${WORKER.pid}`);
    await expect(page.getByTestId("facts")).toContainText("Engineer");
    await expect(page.getByTestId("panel-error-payslips")).toBeVisible();
    // The other panels loaded, so none of them reports an error.
    await expect(page.getByTestId("panel-error-leave")).toHaveCount(0);
    await expect(page.getByTestId("panel-error-balances")).toHaveCount(0);
    await expect(page.getByTestId("appraisals")).toBeVisible();
  });

  test("a failed worker read does not offer an empty table or calendar (WPM-R326)", async ({
    page,
  }) => {
    const panels = [
      ["leave-entitlements", "balances", "Leave balances"],
      ["leave-requests", "leave", "Leave requests"],
      ["payslips", "payslips", "Payslips"],
      ["reviews", "reviews", "Reviews"],
      ["training-enrollments", "training", "Training"],
    ] as const;
    const release = Promise.withResolvers<void>();
    for (const [path] of panels) {
      await page.route(
        `**/api/proxy/workers/${WORKER.pid}/${path}`,
        async (route) => {
          await release.promise;
          return route.fulfill({ status: 500 });
        },
      );
    }
    await page.goto(`/workers/${WORKER.pid}`);
    await expect(page.getByTestId("appraisals")).toBeVisible();
    const calendar = page.getByTestId("leave-calendar");
    await expect(calendar).toHaveCount(0);
    release.resolve();
    for (const [, key, name] of panels) {
      await expect(page.getByTestId("panel-error-" + key)).toBeVisible();
      await expect(page.getByRole("table", { name, exact: true })).toHaveCount(
        0,
      );
    }
    await expect(calendar).toHaveCount(0);
    await expect(page.getByTestId("facts")).toContainText("Engineer");
  });

  test("worker tables show review content, local certificate dates and HTTPS course links (WPM-R138)", async ({
    page,
  }) => {
    const base = `**/api/proxy/workers/${WORKER.pid}`;
    await page.route(base + "/reviews", (route) =>
      route.fulfill({
        json: [
          {
            pid: "r1",
            status: "shared",
            rating: 4,
            content: "Team coaching",
          },
        ],
      }),
    );
    await page.route(base + "/training-enrollments", (route) =>
      route.fulfill({
        json: [
          {
            pid: "t1",
            course_ref: "First aid",
            status: "completed",
            certificate_expires_on: "2027-04-19",
            lms_url: "https://learning.example/aid",
          },
          {
            pid: "t2",
            course_ref: "Orientation",
            status: "completed",
            certificate_expires_on: null,
            lms_url: "http://learning.example/welcome",
          },
        ],
      }),
    );
    await page.goto(`/workers/${WORKER.pid}`);
    await expect(
      page.getByRole("table", { name: "Reviews", exact: true }),
    ).toContainText("Team coaching");
    const courses = page.getByRole("table", { name: "Training", exact: true });
    await expect(courses).toContainText("Orientation");
    await expect(courses.getByRole("link")).toHaveCount(1);
    await expect(
      courses.getByRole("link", { name: /First aid/ }),
    ).toHaveAttribute("href", "https://learning.example/aid");
    await expect(courses).toContainText(/19 Apr 2027/);
  });

  test("when the worker itself fails to load, the page says so", async ({
    page,
  }) => {
    await page.route(`**/api/proxy/workers/${WORKER.pid}`, (route) =>
      route.fulfill({
        status: 500,
        json: { code: "internal", detail: "down" },
      }),
    );
    await page.goto(`/workers/${WORKER.pid}`);
    await expect(page.getByTestId("error")).toBeVisible();
    await expect(page.getByTestId("facts")).toHaveCount(0);
  });
});

// A failed read is never shown as none, empty or zero (WPM-R326, WPM-T779): the page names what it could not read, in its own place,
// and shows the rest. The API is stubbed per test; an unstubbed /api/proxy call 404s loudly.

import { expect, test, type Page } from "@playwright/test";
import { WORKER, stubSignedIn } from "./support";

const ORG_A = WORKER.organization_ref;
const ORG_B = "organization:44444444-4444-4444-8444-444444444444";
const WRONG = "Something went wrong on our side";

/** Answer `path` with a `500` whose text must never reach the page. */
const fails = (page: Page, path: string, organization?: string) =>
  page.route(
    (url) =>
      url.pathname === `/api/proxy/${path}` &&
      (organization === undefined ||
        url.searchParams.get("organization") === organization),
    (route) => route.fulfill({ status: 500, json: { description: "boom" } }),
  );

test.beforeEach(async ({ page }) => {
  await stubSignedIn(page);
});

test("memberships that cannot be read are not 'no organization', and can be read again", async ({
  page,
}) => {
  let down = true;
  await page.route("**/api/proxy/me/organizations", (route) =>
    down
      ? route.fulfill({ status: 500, json: { description: "boom" } })
      : route.fallback(),
  );
  await page.goto("/");
  await expect(page.getByTestId("organizations-error")).toContainText(
    "Your organizations could not be read.",
  );
  await expect(page.getByTestId("organizations-error")).toContainText(WRONG);
  await expect(page.getByTestId("my-organizations")).not.toContainText(
    "No organization memberships yet",
  );
  down = false;
  await page.getByTestId("organizations-retry").click();
  await expect(page.getByTestId("my-organizations")).toContainText(ORG_A);
  await expect(page.getByTestId("organizations-error")).toHaveCount(0);
});

test("someone who belongs to no organization is told so, with no error", async ({
  page,
}) => {
  await page.route("**/api/proxy/me/organizations**", (route) =>
    route.fulfill({ json: [] }),
  );
  await page.goto("/");
  await expect(page.getByTestId("no-organization")).toContainText(
    "No organization memberships yet",
  );
  await expect(page.getByTestId("organizations-error")).toHaveCount(0);
});

test("the home page: one failed tile is a dash that says why, and the others keep their figures", async ({
  page,
}) => {
  await fails(page, "succession-plans/gaps");
  await page.goto("/");
  await expect(page.getByTestId("tile-gaps")).toContainText("—");
  await expect(page.getByTestId("tile-active")).toContainText("2");
  await expect(page.getByTestId("tiles-not-read")).toContainText(
    "it is not zero",
  );
});

test("a tile the reader may not see is a dash and no error", async ({
  page,
}) => {
  for (const path of [
    "workforce-intelligence/key-person",
    "early-warnings",
    "capacity",
  ])
    await page.route(`**/api/proxy/${path}**`, (route) =>
      route.fulfill({ status: 403, json: {} }),
    );
  await page.goto("/");
  await expect(page.getByTestId("tile-active")).toContainText("2");
  await expect(page.getByTestId("tile-warnings")).toContainText("—");
  await expect(page.getByTestId("tiles-not-read")).toHaveCount(0);
});

test("announcements that cannot be read are not 'no announcements'", async ({
  page,
}) => {
  await page.route("**/api/proxy/announcements**", (route) =>
    route.fulfill({ status: 500, json: { description: "boom" } }),
  );
  await page.goto("/");
  await expect(page.getByTestId("announcements-error")).toContainText(WRONG);
  await expect(page.getByTestId("announcements-none")).toHaveCount(0);
});

test("when what has been read is not known, no post is marked unread", async ({
  page,
}) => {
  await page.route("**/api/proxy/announcements**", (route) =>
    route.fulfill({
      json: [
        {
          pid: "n1",
          organization_ref: ORG_A,
          title: "Office closed Monday",
          body: "Text",
          pinned: false,
          publish_on: "2026-10-01",
          expires_on: null,
          department: null,
          links: [],
          read_count: 0,
          status: "live",
          author: null,
        },
      ],
    }),
  );
  await fails(page, `workers/${WORKER.pid}/announcement-reads`);
  await page.goto("/");
  await expect(page.getByTestId("announcement-list")).toContainText(
    "Office closed Monday",
  );
  await expect(page.getByTestId("unread")).toHaveCount(0);
});

test("choosing an organization whose records cannot be read leaves none of the last one's under its name", async ({
  page,
}) => {
  await fails(page, "coverage-evidence", ORG_B);
  await page.route(
    (url) =>
      url.pathname === "/api/proxy/coverage-evidence" &&
      url.searchParams.get("organization") === ORG_A,
    (route) =>
      route.fulfill({
        json: [
          {
            pid: "c1",
            organization_ref: ORG_A,
            jurisdiction: "XA",
            kind: "statutory_scheme",
            insurer: null,
            policy_reference: null,
            minimum_cover_minor: null,
            currency: null,
            valid_from: "2026-01-01",
            valid_to: null,
            certificate_ref: null,
            standing: "no_end_date",
            days_left: null,
            retired_on: null,
          },
        ],
      }),
  );
  await page.goto("/coverage-evidence");
  await page.getByTestId("coverage-organization").selectOption(ORG_A);
  await expect(page.getByTestId("coverage-row")).toHaveCount(1);
  await page.getByTestId("coverage-organization").selectOption(ORG_B);
  await expect(page.getByTestId("error")).toContainText(WRONG);
  await expect(page.getByTestId("coverage-row")).toHaveCount(0);
});

test("the organization chart: one organization that cannot be read hides no other, and an unknown size is said", async ({
  page,
}) => {
  await fails(page, "org-chart", ORG_B);
  await page.route(
    (url) =>
      url.pathname === "/api/proxy/org-chart" &&
      url.searchParams.get("organization") === ORG_A,
    (route) =>
      route.fulfill({
        json: [
          {
            pid: WORKER.pid,
            display_name: WORKER.display_name,
            job_title: WORKER.job_title,
            department: WORKER.department,
            reports: [],
          },
        ],
      }),
  );
  await page.goto("/org-chart");
  const sections = page.getByTestId("org-chart");
  await expect(sections.nth(0)).toContainText(WORKER.display_name);
  await expect(
    sections.nth(0).getByTestId("org-chart-size-unread"),
  ).toContainText("may not show everyone");
  await expect(sections.nth(1).getByTestId("org-chart-error")).toContainText(
    WRONG,
  );
});

test("allocations and plans that cannot be read are not 'nobody' and 'no plans'", async ({
  page,
}) => {
  await fails(page, "allocations");
  await page.goto("/allocations");
  await expect(page.getByTestId("allocations-page-error")).toContainText(WRONG);
  await expect(page.getByTestId("allocations-empty")).toHaveCount(0);
  await fails(page, "workforce-plans");
  await page.goto("/org-chart/shape");
  await expect(page.getByTestId("error")).toContainText(WRONG);
  await expect(page.getByTestId("shape-none")).toHaveCount(0);
});

test("a weekly pace the service refuses keeps the field that corrects it", async ({
  page,
}) => {
  await page.route(`**/api/proxy/workers/${WORKER.pid}/skill-gaps`, (route) =>
    route.fulfill({
      json: {
        worker_pid: WORKER.pid,
        includes_aspirations: false,
        counts: { met: 0, below: 0, undeclared: 0 },
        gaps: [],
      },
    }),
  );
  await page.route(
    `**/api/proxy/workers/${WORKER.pid}/training-plan**`,
    (route) => {
      const weekly = new URL(route.request().url()).searchParams.get(
        "weekly_hours",
      );
      return weekly === "60"
        ? route.fulfill({ status: 422, json: {} })
        : route.fulfill({
            json: {
              worker_pid: WORKER.pid,
              weekly_hours: Number(weekly ?? 4),
              start: "2026-10-06",
              total_hours: 0,
              total_weeks: 0,
              finish_on: null,
              plan: [],
              assess_first: [],
            },
          });
    },
  );
  await page.goto("/me");
  const pace = page.getByTestId("plan-weekly");
  await expect(page.getByTestId("plan-none")).toBeVisible();
  await pace.fill("60");
  await expect(page.getByTestId("plan-error")).toBeVisible();
  await pace.fill("6");
  await expect(page.getByTestId("plan-error")).toHaveCount(0);
  await expect(page.getByTestId("plan-none")).toBeVisible();
});

test("the learning page: a part that cannot be read says so in its place, and the others still show", async ({
  page,
}) => {
  await fails(page, "learning/skills-matrix");
  await fails(page, "learning-paths");
  await page.route("**/api/proxy/learning/training-analytics", (route) =>
    route.fulfill({
      json: {
        as_of: "2026-07-20",
        horizon: "2026-10-18",
        note: "completion rate = completed / non-failed",
        departments: [
          {
            department: "engineering",
            by_status: { completed: 1 },
            completion_rate: { numerator: 1, denominator: 1, value: 1 },
            certs_expiring: 0,
          },
        ],
      },
    }),
  );
  await page.goto("/learning");
  await expect(page.getByTestId("training-analytics")).toContainText(
    "engineering",
  );
  await expect(page.getByTestId("matrix-error")).toContainText(WRONG);
  await expect(page.getByTestId("paths-error")).toContainText(WRONG);
  await expect(page.getByTestId("analytics-error")).toHaveCount(0);
  await expect(page.getByText("No learning paths defined")).toHaveCount(0);
});

test("the learning page: parts the reader may not see are left out, and the page says so once", async ({
  page,
}) => {
  for (const path of [
    "learning/skills-matrix",
    "learning/training-analytics",
    "workforce-intelligence/capability-analysis",
    "learning-paths",
  ])
    await page.route(`**/api/proxy/${path}**`, (route) =>
      route.fulfill({ status: 403, json: {} }),
    );
  await page.goto("/learning");
  await expect(page.getByTestId("matrix-error")).toBeVisible();
  for (const part of ["analytics", "capability", "paths", "progress"])
    await expect(page.getByTestId(`${part}-error`)).toHaveCount(0);
  await expect(
    page.getByRole("heading", { name: "Training analytics" }),
  ).toHaveCount(0);
});

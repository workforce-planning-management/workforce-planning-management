// Post-grade vs holder pay-position differences on /positions and assignment grade UI on /workers/[pid] (WPM-T558, WPM-R255).
import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import { base, json, ORG, stubWorkerPage } from "./fixtures";
import { WORKER } from "./support";

const POS_PID = "11111111-1111-4111-8111-111111111111";
const AS_PID = "22222222-2222-4222-8222-222222222222";

test("shows HR grade differences on /positions without auto-reconciling, and hides on 403", async ({
  page,
}) => {
  await base(page);
  await json(page, "**/api/proxy/positions?organization=*", {
    organization: ORG,
    positions: [],
  });
  await json(page, "**/api/proxy/positions/establishment?organization=*", {
    organization: ORG,
    cost_centres: [],
    bands: [],
    pay_points: [],
  });
  await json(page, "**/api/proxy/positions/grade-differences?organization=*", {
    organization: ORG,
    reconciled_automatically: false,
    summary: {
      held_positions: 3,
      matched: 1,
      band_differs: 1,
      pay_point_differs: 0,
      unknown_post_grade: 1,
      unknown_holder_pay_position: 0,
    },
    differences: [
      {
        position_pid: POS_PID,
        position_number: "POST-01",
        cost_centre: "WARD-1",
        title: "Charge Nurse",
        worker_pid: WORKER.pid,
        worker_number: WORKER.worker_number,
        difference: "band_differs",
        post_grade: { scale: "national-2026-27", band: "7", pay_point: 1 },
        holder_pay_position: {
          scale: "national-2026-27",
          band: "6",
          step: 2,
        },
      },
    ],
  });

  await page.goto("/positions");
  await expect(page.getByTestId("grade-differences")).toBeVisible();
  await expect(page.getByTestId("grade-differences-summary")).toContainText(
    "3",
  );
  await expect(page.getByTestId(`grade-diff-${POS_PID}`)).toContainText(
    "national-2026-27:7:1",
  );
  await expect(page.getByTestId(`grade-diff-${POS_PID}`)).toContainText(
    "national-2026-27:6:2",
  );

  for (const theme of ["light", "dark"] as const) {
    await page.emulateMedia({ colorScheme: theme });
    await page.evaluate((t) => {
      localStorage.setItem("mxi.wpm.theme", t);
      document.documentElement.dataset.theme = t;
    }, theme);
    const axe = await new AxeBuilder({ page })
      .withTags(["wcag2a", "wcag2aa"])
      .analyze();
    expect(
      axe.violations,
      `positions grade-differences axe (${theme})`,
    ).toEqual([]);
  }

  // Non-HR caller receives 403 -> panel hides silently.
  await page.unroute("**/api/proxy/positions/grade-differences?organization=*");
  await page.route(
    "**/api/proxy/positions/grade-differences?organization=*",
    (route) =>
      route.fulfill({
        status: 403,
        json: { error: "HR only" },
      }),
  );
  await page.reload();
  await expect(page.getByTestId("grade-differences")).toHaveCount(0);

  // HR caller with zero differences shows empty message.
  await page.unroute("**/api/proxy/positions/grade-differences?organization=*");
  await json(page, "**/api/proxy/positions/grade-differences?organization=*", {
    organization: ORG,
    reconciled_automatically: false,
    summary: {
      held_positions: 1,
      matched: 1,
      band_differs: 0,
      pay_point_differs: 0,
      unknown_post_grade: 0,
      unknown_holder_pay_position: 0,
    },
    differences: [],
  });
  await page.reload();
  await expect(page.getByTestId("grade-differences-none")).toBeVisible();
});

test("lists worker assignments with grade and allows HR to set and clear an assignment grade", async ({
  page,
}) => {
  await base(page);
  await stubWorkerPage(page);

  let currentGrade: {
    scale: string | null;
    band: string | null;
    pay_point: number | null;
  } = {
    scale: "national-2026-27",
    band: "5",
    pay_point: 1,
  };

  await page.route(`**/api/proxy/workers/${WORKER.pid}/assignments`, (route) =>
    route.fulfill({
      json: {
        worker_pid: WORKER.pid,
        fte_total: 100,
        assignments: [
          {
            pid: AS_PID,
            job_title: "Staff Nurse",
            department: "Ward 1",
            fte_percent: 100,
            current: true,
            grade_scale: currentGrade.scale,
            grade_band: currentGrade.band,
            grade_pay_point: currentGrade.pay_point,
          },
          {
            pid: "33333333-3333-4333-8333-333333333333",
            job_title: "Student Nurse",
            department: "Ward 1",
            fte_percent: 50,
            current: false,
            grade_scale: null,
            grade_band: null,
            grade_pay_point: null,
          },
        ],
      },
    }),
  );

  const changeBodies: Record<string, unknown>[] = [];
  await page.route(`**/api/proxy/assignments/${AS_PID}/change`, (route) => {
    const body = route.request().postDataJSON() as {
      grade?: { scale: string; band: string; pay_point?: number };
      clear_grade?: boolean;
    };
    changeBodies.push(body);
    if (body.clear_grade) {
      currentGrade = { scale: null, band: null, pay_point: null };
    } else if (body.grade) {
      currentGrade = {
        scale: body.grade.scale,
        band: body.grade.band,
        pay_point: body.grade.pay_point ?? null,
      };
    }
    return route.fulfill({
      json: {
        pid: AS_PID,
        job_title: "Staff Nurse",
        department: "Ward 1",
        fte_percent: 100,
        current: true,
        grade_scale: currentGrade.scale,
        grade_band: currentGrade.band,
        grade_pay_point: currentGrade.pay_point,
      },
    });
  });

  await page.goto(`/workers/${WORKER.pid}`);
  await expect(page.getByTestId("assignments-panel")).toBeVisible();
  await expect(page.getByTestId(`assignment-row-${AS_PID}`)).toContainText(
    "national-2026-27:5:1",
  );

  // Set a new grade.
  await page.getByTestId("assignment-grade-band").fill("6");
  await page.getByTestId("assignment-grade-pay-point").fill("2");
  await page.getByTestId("assignment-grade-save").click();
  await expect(page.getByTestId(`assignment-row-${AS_PID}`)).toContainText(
    "national-2026-27:6:2",
  );

  // Clear the grade -> renders em-dash (unknown).
  await page.getByTestId("assignment-grade-clear").click();
  await expect(page.getByTestId(`assignment-row-${AS_PID}`)).toContainText("—");
  await expect(page.getByTestId(`assignment-row-${AS_PID}`)).not.toContainText(
    "national-2026-27",
  );

  expect(changeBodies).toEqual([
    { grade: { scale: "national-2026-27", band: "6", pay_point: 2 } },
    { clear_grade: true },
  ]);

  // Refused save/clear shows action error.
  await page.unroute(`**/api/proxy/assignments/${AS_PID}/change`);
  await page.route(`**/api/proxy/assignments/${AS_PID}/change`, (route) =>
    route.fulfill({ status: 422, json: { error: "invalid band" } }),
  );
  await page.getByTestId("assignment-grade-band").fill("99");
  await page.getByTestId("assignment-grade-save").click();
  await expect(page.getByTestId("assignment-grade-error")).toBeVisible();
  await page.getByTestId("assignment-grade-clear").click();
  await expect(page.getByTestId("assignment-grade-error")).toBeVisible();

  // Empty assignments state, then 500 read error.
  await page.unroute(`**/api/proxy/workers/${WORKER.pid}/assignments`);
  await json(page, `**/api/proxy/workers/${WORKER.pid}/assignments`, {
    worker_pid: WORKER.pid,
    fte_total: 0,
    assignments: [],
  });
  await page.reload();
  await expect(page.getByTestId("assignments-none")).toBeVisible();

  await page.unroute(`**/api/proxy/workers/${WORKER.pid}/assignments`);
  await page.route(`**/api/proxy/workers/${WORKER.pid}/assignments`, (route) =>
    route.fulfill({ status: 500, json: { error: "failed" } }),
  );
  await page.reload();
  await expect(page.getByTestId("assignments-error")).toBeVisible();
});

// Combined-dimension workforce analysis screen (`/analysis`, WPM-T568, WPM-R256, WPM-D209).
import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import { base, ORG } from "./fixtures";

const TABLE_RESPONSE = {
  organization: ORG,
  as_of: "2026-06-01",
  dimensions: ["organizational_unit", "engagement_basis"],
  cost_basis: "salary",
  salary_visible: true,
  min_group: 10,
  cells: [
    {
      key: ["Finance", "permanent"],
      suppressed: false,
      measures: {
        headcount: { status: "shown", value: 11 },
        fte_centi: { status: "shown", value: 1100 },
        vacancy_centi: null,
        cost_minor: { status: "shown", value: 44000000 },
      },
    },
    {
      key: ["Nursing", "contractor"],
      suppressed: true,
      measures: {
        headcount: { status: "withheld" },
        fte_centi: { status: "withheld" },
        vacancy_centi: null,
        cost_minor: { status: "withheld" },
      },
    },
    {
      key: ["Nursing", "permanent"],
      suppressed: true,
      measures: {
        headcount: { status: "withheld" },
        fte_centi: { status: "withheld" },
        vacancy_centi: null,
        cost_minor: { status: "withheld" },
      },
    },
  ],
  marginals: [],
  grand_total: {
    headcount: { status: "shown", value: 26 },
    fte_centi: { status: "shown", value: 2450 },
    vacancy_centi: null,
    cost_minor: { status: "shown", value: 101000000 },
  },
};

test("runs combined-dimension analysis, shows table and bar chart, and keeps suppressed cells withheld", async ({
  page,
}) => {
  await base(page);
  let sentBody: Record<string, unknown> | null = null;
  await page.route("**/api/proxy/analysis/workforce", (route) => {
    sentBody = route.request().postDataJSON();
    return route.fulfill({ json: TABLE_RESPONSE });
  });

  await page.goto("/analysis");
  await page.getByTestId("measure-cost").check();
  await page.getByTestId("analysis-cost-basis").selectOption("salary");
  await page.getByTestId("analysis-as-of").fill("2026-06-01");
  await page.getByTestId("run-analysis").click();

  await expect(page.getByTestId("analysis-table")).toBeVisible();
  await expect(page.getByTestId("analysis-chart")).toBeVisible();
  await expect(page.getByTestId("analysis-row-0")).toContainText("Finance");
  await expect(page.getByTestId("analysis-row-0")).toContainText("11");
  await expect(page.getByTestId("analysis-row-1")).toHaveAttribute(
    "data-suppressed",
    "true",
  );
  await expect(page.getByTestId("analysis-row-1")).toContainText("Withheld");
  await expect(page.getByTestId("analysis-grand-total")).toContainText("26");

  expect(sentBody).toEqual({
    organization: ORG,
    dimensions: ["organizational_unit", "engagement_basis"],
    measures: ["headcount", "fte", "cost"],
    cost_basis: "salary",
    as_of: "2026-06-01",
  });

  for (const theme of ["light", "dark"] as const) {
    await page.emulateMedia({ colorScheme: theme });
    await page.evaluate((t) => {
      localStorage.setItem("mxi.wpm.theme", t);
      document.documentElement.dataset.theme = t;
    }, theme);
    const axe = await new AxeBuilder({ page })
      .withTags(["wcag2a", "wcag2aa"])
      .analyze();
    expect(axe.violations, `analysis axe (${theme})`).toEqual([]);
  }
});

test("handles validation, withheld cost for non-salary readers, empty results, and API errors", async ({
  page,
}) => {
  await base(page);
  await page.goto("/analysis");

  // Unchecking all measures shows client validation error.
  await page.getByTestId("measure-headcount").uncheck();
  await page.getByTestId("measure-fte").uncheck();
  await page.getByTestId("run-analysis").click();
  await expect(page.getByTestId("analysis-error")).toBeVisible();

  // Vacancy + cost with salary_visible=false and empty cells.
  await page.getByTestId("measure-vacancy").check();
  await page.getByTestId("measure-cost").check();
  await page.getByTestId("analysis-dim-3").selectOption("band");
  await page.route("**/api/proxy/analysis/workforce", (route) =>
    route.fulfill({
      json: {
        organization: ORG,
        as_of: "2026-06-01",
        dimensions: ["organizational_unit", "engagement_basis", "band"],
        cost_basis: "post_grade",
        salary_visible: false,
        min_group: 10,
        cells: [
          {
            key: ["unknown", "permanent", "5"],
            suppressed: false,
            measures: {
              headcount: null,
              fte_centi: null,
              vacancy_centi: { status: "unknown" },
              cost_minor: { status: "withheld" },
            },
          },
        ],
        marginals: [],
        grand_total: {
          headcount: null,
          fte_centi: null,
          vacancy_centi: { status: "unknown" },
          cost_minor: { status: "withheld" },
        },
      },
    }),
  );
  await page.getByTestId("run-analysis").click();
  await expect(page.getByTestId("analysis-meta")).toContainText(
    "Cost withheld",
  );
  await expect(page.getByTestId("analysis-row-0")).toContainText("Unknown");

  // Empty result table.
  await page.unroute("**/api/proxy/analysis/workforce");
  await page.route("**/api/proxy/analysis/workforce", (route) =>
    route.fulfill({
      json: {
        ...TABLE_RESPONSE,
        cells: [],
      },
    }),
  );
  await page.getByTestId("run-analysis").click();
  await expect(page.getByTestId("analysis-empty")).toBeVisible();

  // 500 error.
  await page.unroute("**/api/proxy/analysis/workforce");
  await page.route("**/api/proxy/analysis/workforce", (route) =>
    route.fulfill({ status: 500, json: { error: "boom" } }),
  );
  await page.getByTestId("run-analysis").click();
  await expect(page.getByTestId("analysis-error")).toBeVisible();
});

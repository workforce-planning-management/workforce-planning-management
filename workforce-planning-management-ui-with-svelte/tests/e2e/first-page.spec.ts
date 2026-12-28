// No list stops without saying so (WPM-T721). The service serves its long lists a page at a time and names the next
// page in a Link header; a screen that reads one page either offers the next or says that more exist. The API is
// stubbed per test; an unstubbed /api/proxy call 404s loudly.

import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";
import { WORKER, stubSignedIn, useTheme } from "./support";

const person = (n: number) => ({
  ...WORKER,
  pid: `00000000-0000-4000-8000-00000000000${n}`,
  display_name: `Person ${n}`,
});

/** Two people on the first page, with a next page named; one more on the second. */
async function stubPagedWorkers(page: Page, asked: URL[] = []) {
  await page.route(
    (url) => url.pathname.endsWith("/api/proxy/workers"),
    (route) => {
      const url = new URL(route.request().url());
      asked.push(url);
      if (url.searchParams.get("cursor") === "C2")
        return route.fulfill({ json: [person(3)] });
      return route.fulfill({
        json: [person(1), person(2)],
        headers: {
          link: '</api/workers?limit=500&cursor=C2>; rel="next"',
        },
      });
    },
  );
}

const axe = async (page: Page) =>
  (
    await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa"]).analyze()
  ).violations.map((v) => `${v.id}: ${v.nodes[0]?.target.join(" ")}`);

test.beforeEach(async ({ page }) => {
  await stubSignedIn(page);
});

test("a picker of people says its list is cut, and offers the rest", async ({
  page,
}) => {
  const asked: URL[] = [];
  await stubPagedWorkers(page, asked);
  await page.route("**/api/proxy/movements?limit=500", (route) =>
    route.fulfill({ json: [] }),
  );
  await page.goto("/movements");
  const picker = page.getByTestId("movement-person");
  await expect(picker.locator("option")).toHaveCount(3);
  const cut = page.getByTestId("people-cut");
  // The picker is in the "Start a record" disclosure; the note sits beside it.
  const open = () =>
    page.locator("details", { has: picker }).locator("summary").click();
  await open();
  await expect(cut).toContainText(
    "This list holds the first 2 people. More exist.",
  );

  for (const theme of ["light", "dark"] as const) {
    await useTheme(page, theme);
    await open();
    await expect(cut).toBeVisible();
    expect(await axe(page), `axe (${theme})`).toEqual([]);
    await page.screenshot({ path: `test-results/people-cut-${theme}.png` });
  }

  await page.getByTestId("people-more").click();
  await expect(picker.locator("option")).toHaveCount(4);
  await expect(picker).toContainText("Person 3");
  // Everyone is held: nothing more is claimed or offered.
  await expect(cut).toHaveCount(0);
  expect(asked.at(-1)?.searchParams.get("cursor")).toBe("C2");
});

test("a picker that holds everyone says nothing; one whose next page fails keeps what it has", async ({
  page,
}) => {
  await page.route("**/api/proxy/movements?limit=500", (route) =>
    route.fulfill({ json: [] }),
  );
  // The shared stub: one page, no Link header.
  await page.goto("/movements");
  await expect(
    page.getByTestId("movement-person").locator("option"),
  ).toHaveCount(3);
  await expect(page.getByTestId("people-cut")).toHaveCount(0);

  await page.route(
    (url) => url.pathname.endsWith("/api/proxy/workers"),
    (route) =>
      new URL(route.request().url()).searchParams.has("cursor")
        ? route.fulfill({ status: 500, json: { description: "boom" } })
        : route.fulfill({
            json: [person(1), person(2)],
            headers: {
              link: '</api/workers?limit=500&cursor=C2>; rel="next"',
            },
          }),
  );
  await page.goto("/cy-001/movements");
  await expect(page.getByTestId("people-cut")).toContainText(
    "Mae'r rhestr hon yn dal y 2 person cyntaf. Mae rhagor.",
  );
  await page
    .locator("details", { has: page.getByTestId("movement-person") })
    .locator("summary")
    .click();
  await page.getByTestId("people-more").click();
  await expect(page.getByTestId("people-more-error")).toBeVisible();
  await expect(page.getByTestId("people-cut")).toBeVisible();
  await expect(
    page.getByTestId("movement-person").locator("option"),
  ).toHaveCount(3);
});

test("the directory offers the next page while more people follow", async ({
  page,
}) => {
  const entry = (n: number) => ({
    pid: `00000000-0000-4000-8000-00000000001${n}`,
    display_name: `Person ${n}`,
    job_title: "Nurse",
    department: n === 3 ? "Pharmacy" : "Theatres",
    location: "Leeds",
    organization_ref: WORKER.organization_ref,
    manager_name: null,
    away_today: false,
    covered_by: null,
    on_call: [],
  });
  const asked: URL[] = [];
  await page.route(
    (url) => url.pathname === "/api/proxy/directory",
    (route) => {
      const url = new URL(route.request().url());
      asked.push(url);
      if (url.searchParams.get("q") === "one")
        return route.fulfill({ json: [entry(1)] });
      if (url.searchParams.get("cursor") === "C2")
        return route.fulfill({ json: [entry(3)] });
      return route.fulfill({
        json: [entry(1), entry(2)],
        headers: {
          link: '</api/directory?limit=500&cursor=C2>; rel="next"',
        },
      });
    },
  );
  await page.goto("/directory");
  const table = page.getByTestId("directory-table");
  await expect(table).toContainText("Person 2");
  await expect(table).not.toContainText("Person 3");
  const more = page.getByTestId("load-more-button");
  await expect(more).toBeVisible();
  expect(asked[0]?.searchParams.get("limit")).toBe("500");
  expect(await axe(page), "axe").toEqual([]);

  await more.click();
  await expect(table).toContainText("Person 3");
  await expect(table).toContainText("Person 1");
  await expect(page.getByTestId("load-more")).toHaveCount(0);
  expect(asked.at(-1)?.searchParams.get("cursor")).toBe("C2");

  // A search is a new list: it starts at its first page, without the old cursor.
  await page.getByTestId("directory-search").fill("one");
  await expect(table).not.toContainText("Person 2");
  expect(asked.at(-1)?.searchParams.get("q")).toBe("one");
  expect(asked.at(-1)?.searchParams.has("cursor")).toBe(false);
  await expect(page.getByTestId("load-more")).toHaveCount(0);
});

test("the chief executive's open-vacancies figure says when it counts only a first page", async ({
  page,
}) => {
  await page.route("**/api/proxy/requisitions?status=open**", (route) =>
    route.fulfill({
      json: [{}, {}, {}, {}],
      headers: {
        link: '</api/requisitions?status=open&limit=500&cursor=C2>; rel="next"',
      },
    }),
  );
  await page.goto("/ceo");
  const tile = page.getByTestId("kpi-open");
  await expect(tile.locator(".cx-hero")).toHaveText("4+");
  await expect(tile.getByTestId("kpi-open-first-only")).toHaveText(
    "Only the first 4 were counted. More exist.",
  );
  await page.screenshot({ path: "test-results/ceo-first-only.png" });
});

// WPM-T849. Try the old button while the replacement first page is held.
for (const screen of ["expenses", "directory"]) {
  test(`${screen} discards the previous cursor when the filter changes`, async ({
    page,
  }) => {
    const expenses = screen === "expenses";
    const endpoint = expenses ? "expense-claims" : "directory";
    const filter = expenses ? "status" : "q";
    const value = expenses ? "approved" : "new";
    const rows = (name: string) => [
      expenses
        ? { pid: WORKER.pid, title: name, total_minor: 100, currency: "GBP" }
        : { ...WORKER, display_name: name, on_call: [] },
    ];
    const cursors: string[] = [];
    let release!: () => void;
    const held = new Promise<void>((resolve) => (release = resolve));
    await page.route(
      (url) => url.pathname === `/api/proxy/${endpoint}`,
      async (route) => {
        const params = new URL(route.request().url()).searchParams;
        const cursor = params.get("cursor");
        if (cursor) cursors.push(cursor);
        if (params.get(filter) === value) {
          if (!cursor) await held;
          return route.fulfill({ json: rows("New result") });
        }
        return route.fulfill({
          json: rows("Previous result"),
          headers: {
            link: `</api/${endpoint}?limit=500&cursor=OLD>; rel="next"`,
          },
        });
      },
    );
    await page.goto(`/${screen}`);
    const more = page.getByTestId("load-more-button");
    await expect(more).toBeVisible();
    const requested = page.waitForRequest((request) => {
      const url = new URL(request.url());
      return (
        url.pathname === `/api/proxy/${endpoint}` &&
        url.searchParams.get(filter) === value
      );
    });
    if (expenses)
      await page.getByTestId("expense-queue-status").selectOption(value);
    else await page.getByTestId("directory-search").fill(value);
    await requested;
    try {
      if (await more.isVisible()) await more.click();
      expect(await more.count()).toBe(0);
      expect(
        await page.getByText("Previous result", { exact: false }).count(),
      ).toBe(0);
    } finally {
      release();
    }
    await expect(page.getByText("New result", { exact: false })).toBeVisible();
    expect(cursors).toEqual([]);
  });
}

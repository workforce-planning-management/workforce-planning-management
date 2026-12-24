// Workforce (`/workforce`): leave requests waiting for a decision, the shift rota, ergonomic issues and working-time
// flags. The API is stubbed per test; an unstubbed /api/proxy call 404s loudly.

import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import { WORKER, settled, stubSignedIn, useTheme } from "./support";

const REQUEST = {
  pid: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
  worker_pid: WORKER.pid,
  kind: "annual",
  start_on: "2026-11-02",
  end_on: "2026-11-06",
  days: 5,
  status: "requested",
  negative_balance: false,
};
const SHIFT = {
  shift: {
    pid: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
    department: "support",
    starts_at: "2026-11-02T08:00:00Z",
    ends_at: "2026-11-02T16:00:00Z",
    required_headcount: 3,
  },
  assignments: [
    { pid: "cccccccc-cccc-4ccc-8ccc-cccccccccccc", worker_pid: WORKER.pid },
  ],
};

async function stubWorkforce(
  page: import("@playwright/test").Page,
  options: {
    requests?: unknown[];
    flagged?: unknown[];
    notConfigured?: {
      average: number;
      rest: number;
      no_work_jurisdiction: number;
    };
    issues?: unknown[];
  } = {},
) {
  // The approver's list is one paged call that carries each worker's name (WPM-R306), not one call per worker.
  await page.route(
    (url) => url.pathname.endsWith("/api/proxy/leave-requests"),
    (route) =>
      route.fulfill({
        json: (options.requests ?? [REQUEST]).map((request) => ({
          ...(request as object),
          worker_display_name: WORKER.display_name,
        })),
      }),
  );
  await page.route("**/api/proxy/shifts**", (route) =>
    route.fulfill({ json: [SHIFT] }),
  );
  await page.route("**/api/proxy/workforce/working-time**", (route) =>
    route.fulfill({
      json: {
        as_of: "2026-10-24",
        rest_window_days: 7,
        workers_checked: 2,
        derivation: "Average weekly minutes over the reference weeks.",
        not_configured: options.notConfigured ?? {
          average: 0,
          rest: 0,
          no_work_jurisdiction: 0,
        },
        flagged: options.flagged ?? [],
      },
    }),
  );
  await page.route("**/api/proxy/ergonomics/issues", (route) =>
    route.fulfill({
      json: {
        as_of: "2026-10-24",
        by_department: {},
        issues: options.issues ?? [],
        derivation: "x",
      },
    }),
  );
}

test.describe("Workforce", () => {
  test.beforeEach(async ({ page }) => {
    await stubSignedIn(page);
  });

  test("a manager sees pending leave and the rota, and approves a request", async ({
    page,
  }) => {
    const decided: string[] = [];
    await stubWorkforce(page);
    await page.route(
      `**/api/proxy/leave-requests/${REQUEST.pid}/approve`,
      (route) => {
        decided.push("approve");
        return route.fulfill({ json: { ...REQUEST, status: "approved" } });
      },
    );
    await page.goto("/workforce");
    await expect(page).toHaveTitle("Workforce — WPM");
    const pending = page.getByTestId("pending-leave");
    await expect(pending).toContainText("Test Worker 001");
    await expect(pending).toContainText("5 calendar days");
    await expect(page.getByTestId("rota")).toContainText("support");
    await expect(page.getByTestId("rota")).toContainText("1 / 3");
    await expect(page.getByTestId("working-time-clear")).toBeVisible();
    await pending.getByRole("button", { name: "Approve" }).click();
    expect(decided).toEqual(["approve"]);
  });

  test("a refused decision is shown beside the table, in words", async ({
    page,
  }) => {
    await stubWorkforce(page);
    await page.route(
      `**/api/proxy/leave-requests/${REQUEST.pid}/reject`,
      (route) =>
        route.fulfill({
          status: 422,
          json: { description: "already decided" },
        }),
    );
    await page.goto("/workforce");
    await page
      .getByTestId("pending-leave")
      .getByRole("button", { name: "Reject" })
      .click();
    // The catalogue's words, not the service's.
    await expect(page.getByTestId("action-error")).toContainText(
      "That was not accepted",
    );
    await expect(page.getByTestId("action-error")).not.toContainText(
      "already decided",
    );
  });

  test("working-time flags and ergonomic issues appear only when there are some", async ({
    page,
  }) => {
    await stubWorkforce(page, {
      flagged: [
        {
          worker_pid: WORKER.pid,
          display_name: "Test Worker 001",
          department: "engineering",
          work_jurisdiction: "XA-01",
          average_weekly: {
            numerator_minutes: 3000,
            denominator_weeks: 1,
            value_minutes_per_week: 3000,
          },
          over_average: true,
          limits: {
            reference_weeks: {
              state: "resolved",
              value: 1,
              status: "example",
              from: [
                {
                  code: "XA",
                  layer: "national",
                  status: "example",
                  source: "s",
                  effective_from: "2000-01-01",
                },
              ],
            },
            max_average_weekly_minutes: {
              state: "resolved",
              value: 2400,
              status: "example",
              from: [
                {
                  code: "QZ",
                  layer: "supranational",
                  status: "example",
                  source: "s",
                  effective_from: "2000-01-01",
                },
              ],
            },
            min_daily_rest_minutes: {
              state: "resolved",
              value: 720,
              status: "example",
              from: [
                {
                  code: "XA-01",
                  layer: "subnational",
                  status: "example",
                  source: "s",
                  effective_from: "2000-01-01",
                },
              ],
            },
          },
          rest_breaches: [
            {
              prev_end: "2026-10-20T22:00:00Z",
              next_start: "2026-10-21T06:00:00Z",
              gap_minutes: 480,
            },
          ],
        },
      ],
      issues: [
        {
          department: "engineering",
          worker_pid: WORKER.pid,
          display_name: "Test Worker 001",
          workstation: "Desk 4",
          item: "monitor_height",
          item_key: null,
          note: null,
          assessment_status: "completed",
        },
      ],
    });
    await page.goto("/workforce");
    await expect(page.getByTestId("working-time")).toContainText(
      "Test Worker 001",
    );
    // The limit is the profile's, and says where it came from.
    await expect(page.getByTestId("working-time")).toContainText(
      "Over the 40h average limit (QZ)",
    );
    await expect(page.getByTestId("working-time")).toContainText(
      "Rest gap under 12h: 8h",
    );
    await expect(page.getByTestId("working-time-clear")).toHaveCount(0);
    await expect(page.getByTestId("working-time-not-configured")).toHaveCount(
      0,
    );
    await expect(page.getByTestId("ergonomic-issues")).toContainText("Desk 4");
  });

  test("workers with no limit configured are counted, not passed", async ({
    page,
  }) => {
    await stubWorkforce(page, {
      notConfigured: { average: 2, rest: 1, no_work_jurisdiction: 2 },
    });
    await page.goto("/workforce");
    await expect(page.getByTestId("working-time-clear")).toBeVisible();
    await expect(page.getByTestId("working-time-not-configured")).toContainText(
      "No limit configured: the weekly average for 2 and the rest gap for 1 of 2 workers",
    );
  });

  test("the board asks for shifts from today, says so, and offers the rest of a board longer than a page", async ({
    page,
  }) => {
    await stubWorkforce(page);
    const shift = (n: number, department: string) => ({
      shift: {
        ...SHIFT.shift,
        pid: `bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbb${n}`,
        department,
      },
      assignments: [],
    });
    const asked: URL[] = [];
    await page.route("**/api/proxy/shifts**", (route) => {
      const url = new URL(route.request().url());
      asked.push(url);
      // The first page says another follows (the Link header, as the service sends it); the second is the last.
      if (url.searchParams.get("cursor") === "C2")
        return route.fulfill({ json: [shift(3, "pharmacy")] });
      return route.fulfill({
        json: [shift(1, "support"), shift(2, "theatres")],
        headers: {
          link: `</api/shifts?from=${url.searchParams.get("from")}&limit=500&cursor=C2>; rel="next"`,
        },
      });
    });
    await page.clock.setFixedTime(new Date("2026-12-10T12:00:00Z"));
    await page.goto("/workforce");
    const rota = page.getByTestId("rota");
    await expect(rota).toContainText("theatres");
    // The UTC date of the fixed instant: the service reads `from` as a UTC day.
    const today = "2026-12-10";
    expect(asked[0]?.searchParams.get("from")).toBe(today);
    expect(asked[0]?.searchParams.has("to")).toBe(false);
    expect(asked[0]?.searchParams.has("cursor")).toBe(false);
    await expect(page.getByTestId("rota-window")).toHaveText(
      "Shifts from today onward",
    );

    // More follow: the board says so, and is not passed off as whole.
    const more = page.getByTestId("rota-more").getByTestId("load-more-button");
    await expect(more).toBeVisible();
    await expect(rota).not.toContainText("pharmacy");
    // The whole page, in the app's real light and dark themes (the saved Lily theme, not the colour scheme alone).
    for (const theme of ["light", "dark"] as const) {
      await useTheme(page, theme);
      await expect(more).toBeVisible();
      const result = await new AxeBuilder({ page })
        .withTags(["wcag2a", "wcag2aa"])
        .analyze();
      expect(
        result.violations.map(
          (v) => `${v.id}: ${v.nodes[0]?.target.join(" ")}`,
        ),
        `axe (${theme} theme)`,
      ).toEqual([]);
      await page.getByTestId("rota-window").scrollIntoViewIfNeeded();
      await page.screenshot({
        path: `test-results/rota-load-more-${theme}.png`,
      });
    }

    await more.click();
    await expect(rota).toContainText("pharmacy");
    // The second page is added to the first: three shifts, each once.
    for (const department of ["support", "theatres", "pharmacy"])
      await expect(rota.getByText(department, { exact: true })).toHaveCount(1);
    const second = asked.find((u) => u.searchParams.get("cursor") === "C2");
    // The cursor is signed over the filters, so the next page sends the same window.
    expect(second?.searchParams.get("from")).toBe(today);
    // The last page: nothing more is offered.
    await expect(
      page.getByTestId("rota-more").getByTestId("load-more-button"),
    ).toHaveCount(0);
  });

  test("a shift whose assigned person is not available counts who is, and says so in words (WPM-T711)", async ({
    page,
  }) => {
    const seat = (n: number, available?: boolean) => ({
      pid: `cccccccc-cccc-4ccc-8ccc-ccccccccccc${n}`,
      worker_pid: WORKER.pid,
      ...(available === undefined ? {} : { available }),
    });
    const shift = (n: number, department: string, rest: object) => ({
      shift: {
        ...SHIFT.shift,
        pid: `bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbb${n}`,
        department,
        required_headcount: 2,
      },
      ...rest,
    });
    await stubWorkforce(page);
    await page.route("**/api/proxy/shifts**", (route) =>
      route.fulfill({
        json: [
          // Two assigned, one of them not available: one seat is held, one is to fill.
          shift(1, "theatres", {
            assignments: [seat(1, true), seat(2, false)],
            cover: { assigned: 2, available: 1, gap: 1 },
          }),
          // Fully covered.
          shift(2, "pharmacy", {
            assignments: [seat(3, true), seat(4, true)],
            cover: { assigned: 2, available: 2, gap: 0 },
          }),
          // An older service: no cover, no availability.
          shift(3, "support", { assignments: [seat(5), seat(6)] }),
        ],
      }),
    );
    // The morning of the shifts' day, so the calendar opens on their month.
    await page.clock.setFixedTime(new Date("2026-11-02T06:00:00Z"));
    await page.goto("/workforce");
    const rota = page.getByTestId("rota");
    const row = (department: string) =>
      rota.getByRole("row").filter({ hasText: department });
    await expect(row("theatres")).toContainText("1 / 2");
    await expect(row("theatres").getByTestId("cover-note")).toHaveText(
      "1 assigned person is not available",
    );
    // Not available is all that is said: no reason, in any wording.
    expect(await row("theatres").innerText()).not.toMatch(
      /leave|sick|holiday|absen/i,
    );
    await expect(row("pharmacy")).toContainText("2 / 2");
    await expect(row("pharmacy").getByTestId("cover-note")).toHaveCount(0);
    // With no cover, the figure is who is assigned and nothing is said of availability.
    await expect(row("support")).toContainText("2 / 2");
    await expect(row("support").getByTestId("cover-note")).toHaveCount(0);
    await expect(page.getByTestId("cover-note")).toHaveCount(1);

    for (const theme of ["light", "dark"] as const) {
      await useTheme(page, theme);
      await expect(page.getByTestId("cover-note")).toBeVisible();
      await settled(page);
      const result = await new AxeBuilder({ page })
        .withTags(["wcag2a", "wcag2aa"])
        .analyze();
      expect(
        result.violations.map(
          (v) => `${v.id}: ${v.nodes[0]?.target.join(" ")}`,
        ),
        `axe (${theme} theme)`,
      ).toEqual([]);
      await page.getByTestId("rota-window").scrollIntoViewIfNeeded();
      await page.screenshot({
        path: `test-results/rota-not-available-${theme}.png`,
      });
    }

    // The shift calendar's agenda carries the same figure and the same words.
    const calendar = page.getByTestId("shift-calendar");
    await calendar.getByRole("button", { name: "Agenda" }).click();
    await expect(calendar).toContainText(
      "theatres 8:00 am · 1 / 2 · 1 assigned person is not available",
    );
    await expect(calendar).toContainText("pharmacy 8:00 am · 2 / 2");
    expect(await calendar.innerText()).not.toMatch(/leave|sick|holiday|absen/i);

    await page.goto("/de-001/workforce");
    await expect(page.getByTestId("cover-note")).toHaveText(
      "1 eingeteilte Person ist nicht verfügbar",
    );
  });

  test("a board that fits one page offers no more, and the window line is in the reader's language", async ({
    page,
  }) => {
    await stubWorkforce(page);
    await page.goto("/workforce");
    await expect(page.getByTestId("rota")).toContainText("support");
    await expect(page.getByTestId("rota-window")).toBeVisible();
    await expect(page.getByTestId("load-more-button")).toHaveCount(0);

    await page.goto("/de-001/workforce");
    await expect(page.getByTestId("rota-window")).toHaveText(
      "Schichten ab heute",
    );
    await page.goto("/cy-001/workforce");
    await expect(page.getByTestId("rota-window")).toHaveText(
      "Sifftiau o heddiw ymlaen",
    );
  });

  test("a failed second page keeps the shifts already shown and says so", async ({
    page,
  }) => {
    await stubWorkforce(page);
    await page.route("**/api/proxy/shifts**", (route) => {
      const url = new URL(route.request().url());
      if (url.searchParams.has("cursor"))
        return route.fulfill({ status: 500, json: { description: "boom" } });
      return route.fulfill({
        json: [SHIFT],
        headers: { link: '</api/shifts?limit=500&cursor=C2>; rel="next"' },
      });
    });
    await page.goto("/workforce");
    await page.getByTestId("rota-more").getByTestId("load-more-button").click();
    await expect(page.getByTestId("rota-more-error")).toContainText(
      "Something went wrong on our side",
    );
    await expect(page.getByTestId("rota-more-error")).not.toContainText("boom");
    await expect(page.getByTestId("rota")).toContainText("support");
  });

  test("one failed read is said in its own section, leave can still be decided, and nothing is drawn as empty", async ({
    page,
  }) => {
    await stubWorkforce(page);
    await page.route("**/api/proxy/shifts**", (route) =>
      route.fulfill({ status: 500, json: { description: "boom" } }),
    );
    await page.goto("/workforce");
    await expect(page.getByTestId("rota-error")).toContainText(
      "Something went wrong on our side",
    );
    await expect(page.getByTestId("pending-leave")).toContainText(
      WORKER.display_name,
    );
    await expect(page.getByTestId("working-time-clear")).toBeVisible();
    // The board is not drawn empty either: an unknown is never a zero.
    await expect(page.getByTestId("rota")).toHaveCount(0);
    await expect(page.getByTestId("rota-window")).toHaveCount(0);
  });
});

// The service reads `from` as a UTC day, so the board sends the UTC date of now, whatever the reader's own date is.
for (const [zone, now, why] of [
  // 23:30 UTC on the 10th is already the 11th here (+14:00): the reader's date would start the window in the future.
  ["Pacific/Kiritimati", "2026-12-10T23:30:00Z", "a reader a day ahead of UTC"],
  // 00:30 UTC on the 11th is still the 10th here (-10:00).
  ["Pacific/Honolulu", "2026-12-11T00:30:00Z", "a reader a day behind UTC"],
] as const)
  test.describe(`Workforce, ${why}`, () => {
    test.use({ timezoneId: zone });

    test("the board asks from the UTC date of now, so a shift under way is not left off", async ({
      page,
    }) => {
      await stubSignedIn(page);
      await stubWorkforce(page);
      const asked: URL[] = [];
      await page.route("**/api/proxy/shifts**", (route) => {
        asked.push(new URL(route.request().url()));
        return route.fulfill({ json: [SHIFT] });
      });
      await page.clock.setFixedTime(new Date(now));
      await page.goto("/workforce");
      await expect(page.getByTestId("rota")).toContainText("support");
      // The browser really is on another date than UTC, and the request carries UTC's.
      const local = await page.evaluate(() => new Date().getDate());
      const utc = now.slice(0, 10);
      expect(local).not.toBe(Number(utc.slice(8)));
      expect(asked[0]?.searchParams.get("from")).toBe(utc);
      await expect(page.getByTestId("rota-window")).toHaveText(
        "Shifts from today onward",
      );
    });
  });

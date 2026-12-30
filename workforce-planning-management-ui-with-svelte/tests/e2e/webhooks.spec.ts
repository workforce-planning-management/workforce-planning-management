// Outbound webhook delivery outcomes & batch replay admin UI (WPM-T516, WPM-T517, WPM-R249, WPM-R250).
import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import { base, json } from "./fixtures";

const SUB_PID = "11111111-1111-4111-8111-111111111111";
const DEL_GIVEN_UP = "22222222-2222-4222-8222-222222222222";
const DEL_REJECTED = "33333333-3333-4333-8333-333333333333";
const REPLAY_ID = "44444444-4444-4444-8444-444444444444";

const SUBSCRIPTIONS = {
  kinds: ["worker_hired", "worker_terminated"],
  subscriptions: [
    {
      pid: SUB_PID,
      name: "directory-sync",
      url: "https://hooks.example.org/wpm",
      kinds: ["worker_hired"],
      secret_ref: "WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_DIRECTORY",
      secret_set: true,
      active: true,
      deliveries: {
        pending: 0,
        delivered: 12,
        rejected: 1,
        given_up: 1,
      },
    },
  ],
};

const ALL_DELIVERIES = [
  {
    pid: DEL_GIVEN_UP,
    subscription_pid: SUB_PID,
    event_id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
    kind: "worker_hired",
    subject: "worker:00000000-0000-4000-8000-000000000001",
    occurred_at: "2026-12-20T10:15:00Z",
    status: "given_up",
    attempts: 5,
    last_status: 503,
    last_error: "HTTP 503",
    next_attempt_at: null,
    delivered_at: null,
    replay_id: null,
  },
  {
    pid: DEL_REJECTED,
    subscription_pid: SUB_PID,
    event_id: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
    kind: "worker_hired",
    subject: "worker:00000000-0000-4000-8000-000000000002",
    occurred_at: "2026-12-20T09:00:00Z",
    status: "rejected",
    attempts: 1,
    last_status: 400,
    last_error: "HTTP 400",
    next_attempt_at: null,
    delivered_at: null,
    replay_id: null,
  },
];

test("lists subscriptions, filters given-up deliveries, and replays a chosen batch", async ({
  page,
}) => {
  await base(page);
  await json(page, "**/api/proxy/webhook-subscriptions", SUBSCRIPTIONS);

  const requestedStatuses: (string | null)[] = [];
  await page.route(
    `**/api/proxy/webhook-subscriptions/${SUB_PID}/deliveries*`,
    (route) => {
      const url = new URL(route.request().url());
      if (url.pathname.endsWith("/replay")) return route.fallback();
      const status = url.searchParams.get("status");
      requestedStatuses.push(status);
      const rows = status
        ? ALL_DELIVERIES.filter((d) => d.status === status)
        : ALL_DELIVERIES;
      return route.fulfill({ json: rows });
    },
  );

  let replayedBody: { delivery_pids?: string[] } | null = null;
  await page.route(
    `**/api/proxy/webhook-subscriptions/${SUB_PID}/deliveries/replay`,
    (route) => {
      replayedBody = route.request().postDataJSON();
      return route.fulfill({
        json: {
          replay_id: REPLAY_ID,
          queued: [DEL_GIVEN_UP],
          already_delivered: [],
          already_pending: [],
          not_eligible: [],
        },
      });
    },
  );

  await page.goto("/webhooks");
  await expect(page.getByTestId(`subscription-${SUB_PID}`)).toContainText(
    "directory-sync",
  );
  await expect(page.getByTestId("deliveries-table")).toBeVisible();

  // Only given_up rows have a selection checkbox; rejected rows cannot be selected for replay.
  await expect(page.getByTestId(`select-${DEL_GIVEN_UP}`)).toBeVisible();
  await expect(page.getByTestId(`select-${DEL_REJECTED}`)).toHaveCount(0);

  // Filter to given_up deliveries.
  await page.getByTestId("status-filter").selectOption("given_up");
  await expect(page.getByTestId(`delivery-${DEL_REJECTED}`)).toHaveCount(0);
  await expect(page.getByTestId(`delivery-${DEL_GIVEN_UP}`)).toContainText(
    "503",
  );
  expect(requestedStatuses).toContain("given_up");

  // Select and replay the given-up delivery.
  await page.getByTestId(`select-${DEL_GIVEN_UP}`).check();
  await page.getByTestId("replay-selected").click();
  await expect(page.getByTestId("replay-result")).toContainText(REPLAY_ID);
  expect(replayedBody).toEqual({ delivery_pids: [DEL_GIVEN_UP] });

  // WCAG 2 A/AA check with data populated in both light and dark themes.
  for (const theme of ["light", "dark"] as const) {
    await page.emulateMedia({ colorScheme: theme });
    await page.evaluate((t) => {
      localStorage.setItem("mxi.wpm.theme", t);
      document.documentElement.dataset.theme = t;
    }, theme);
    const axe = await new AxeBuilder({ page })
      .withTags(["wcag2a", "wcag2aa"])
      .analyze();
    expect(axe.violations, `webhooks axe (${theme})`).toEqual([]);
  }
});

test("shows translated refusal on 403 without leaking raw API body", async ({
  page,
}) => {
  await base(page);
  await page.route("**/api/proxy/webhook-subscriptions", (route) =>
    route.fulfill({
      status: 403,
      json: { error: "webhooks are for administrators" },
    }),
  );

  await page.goto("/webhooks");
  await expect(page.getByTestId("error")).toBeVisible();
  await expect(page.getByTestId("error")).not.toContainText(
    "webhooks are for administrators",
  );
});

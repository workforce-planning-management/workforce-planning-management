// What a person changes about themselves goes by their own route, `/me/…`, and HR's by the worker's (WPM-T760). The API is stubbed
// per test; an unstubbed /api/proxy call 404s loudly.

import { expect, test, type Page } from "@playwright/test";
import { MASKED_WORKER, WORKER, stubSignedIn } from "./support";

const GROUP = {
  pid: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
  organization_ref: WORKER.organization_ref,
  scope: "organization",
  name: "Rust guild",
  kind: "practice",
  description: null,
  members: 2,
};
const SKILL = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";
const SWAP = {
  pid: "dddddddd-dddd-4ddd-8ddd-dddddddddddd",
  rota_pid: "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee",
  rota_name: "Platform on-call",
  requester_pid: MASKED_WORKER.pid,
  requester_name: MASKED_WORKER.display_name,
  taker_pid: WORKER.pid,
  taker_name: WORKER.display_name,
  starts_on: "2026-12-21",
  ends_on: "2026-12-27",
  note: null,
  status: "requested",
};

/** Every write the page makes, as "METHOD /path", each answered with an empty object. */
async function recordWrites(page: Page) {
  const writes: string[] = [];
  await page.route("**/api/proxy/**", (route) => {
    const request = route.request();
    if (request.method() === "GET") return route.fallback();
    const { pathname, search } = new URL(request.url());
    writes.push(
      `${request.method()} ${pathname.replace("/api/proxy", "")}${search}`,
    );
    return route.fulfill({ json: {} });
  });
  return writes;
}

async function stubReads(page: Page, pid: string) {
  const worker = `**/api/proxy/workers/${pid}`;
  await page.route(worker, (route) => route.fulfill({ json: WORKER }));
  await page.route(`${worker}/groups`, (route) =>
    route.fulfill({ json: { groups: [] } }),
  );
  await page.route("**/api/proxy/groups?organization_ref=*", (route) =>
    route.fulfill({ json: [GROUP] }),
  );
  await page.route("**/api/proxy/skills", (route) =>
    route.fulfill({
      json: [
        { pid: SKILL, name: "Widgets", category: null, external_refs: [] },
      ],
    }),
  );
  await page.route(`${worker}/aspirations`, (route) =>
    route.fulfill({
      json: {
        viewer: "person",
        viewer_is_the_person: true,
        aspirations: [
          {
            pid: "a1",
            kind: "skill",
            framework: null,
            role_label: null,
            skill: "Widgets",
            skill_pid: SKILL,
            target_level: 4,
            horizon: "within_1y",
            status: "idea",
            note: null,
            visibility: "private",
            recorded_by: null,
            on_behalf: false,
            progress: null,
          },
        ],
      },
    }),
  );
  await page.route(`${worker}/on-call*`, (route) =>
    route.fulfill({ json: [] }),
  );
  await page.route(`${worker}/swap-requests`, (route) =>
    route.fulfill({ json: { incoming: [SWAP], outgoing: [] } }),
  );
}

test.describe("A person's own record", () => {
  test.beforeEach(async ({ page }) => {
    await stubSignedIn(page);
    await stubReads(page, WORKER.pid);
  });

  test("a group, an aspiration and a swap are changed by the person's own routes", async ({
    page,
  }) => {
    const writes = await recordWrites(page);
    await page.goto("/me");

    const groups = page.getByTestId("groups");
    await groups.getByRole("combobox").first().selectOption(GROUP.pid);
    await groups.getByRole("button", { name: "Join", exact: true }).click();
    await expect
      .poll(() => writes)
      .toContain(
        `POST /me/groups/${GROUP.pid}/membership?worker=${WORKER.pid}`,
      );

    await page
      .getByTestId("aspirations")
      .getByRole("button", { name: "Remove" })
      .click();
    await expect.poll(() => writes).toContain("DELETE /me/aspirations/a1");

    await page.getByRole("button", { name: "Accept" }).click();
    await expect
      .poll(() => writes)
      .toContain(`POST /me/swap-requests/${SWAP.pid}/accept`);

    expect(writes.every((write) => write.includes(" /me/"))).toBe(true);
  });

  test("someone with two records changes the one chosen, by their own route naming it (WPM-D269)", async ({
    page,
  }) => {
    await page.route("**/api/proxy/me/organizations", (route) =>
      route.fulfill({
        json: [WORKER, MASKED_WORKER].map((worker, i) => ({
          pid: `88888888-8888-4888-8888-88888888888${i}`,
          person_ref: WORKER.person_ref,
          organization_ref: `${worker.organization_ref}-${i}`,
          worker_pid: worker.pid,
          employed: true,
          role: "member",
          starts_on: "2026-01-05",
          ends_on: null,
        })),
      }),
    );
    await stubReads(page, MASKED_WORKER.pid);
    const writes = await recordWrites(page);
    await page.goto("/me");
    // The second record, not the one the page opens with.
    await page
      .getByRole("combobox", { name: "Organization" })
      .selectOption(MASKED_WORKER.pid);
    const groups = page.getByTestId("groups");
    await groups.getByRole("combobox").first().selectOption(GROUP.pid);
    await groups.getByRole("button", { name: "Join", exact: true }).click();
    await expect
      .poll(() => writes)
      .toEqual([
        `POST /me/groups/${GROUP.pid}/membership?worker=${MASKED_WORKER.pid}`,
      ]);
  });

  test("an employee is not offered what only HR may do (WPM-T761)", async ({
    page,
  }) => {
    await page.route("**/api/proxy/workers/*/access", (route) =>
      route.fulfill({ json: { write: false, manage: false } }),
    );
    await page.goto("/me");
    const groups = page.getByTestId("groups");
    await expect(
      groups.getByRole("button", { name: "Join", exact: true }),
    ).toBeVisible();
    await expect(page.getByTestId("group-new")).toHaveCount(0);
    await expect(page.getByTestId("dotted-new")).toHaveCount(0);
    await expect(page.getByTestId("qualification-verify")).toHaveCount(0);
  });
});

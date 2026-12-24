// One action is sent once, and a retry repeats it under its first key (WPM-R326, WPM-T778). The API is stubbed per test.

import { expect, test } from "@playwright/test";
import { stubSignedIn, WORKER } from "./support";

const ME = "33333333-3333-4333-8333-333333333333";

test("a double press asks for one goal, says that it is saving, and a retry keeps the key", async ({
  page,
}) => {
  await stubSignedIn(page);
  await page.route("**/api/proxy/me/organizations", (route) =>
    route.fulfill({
      json: [
        {
          organization_ref: WORKER.organization_ref,
          role: "employee",
          worker_pid: ME,
        },
      ],
    }),
  );
  await page.route(`**/api/proxy/workers/${ME}/goals`, (route) =>
    route.fulfill({ json: { worker_pid: ME, has_manager: true, goals: [] } }),
  );
  await page.route("**/api/proxy/me/team-goals", (route) =>
    route.fulfill({ json: { team: [] } }),
  );
  const keys: Array<string | undefined> = [];
  let release: () => void = () => {};
  await page.route("**/api/proxy/me/goals*", async (route) => {
    keys.push(route.request().headers()["idempotency-key"]);
    if (keys.length === 1) {
      await new Promise<void>((done) => (release = done));
      return route.abort("connectionreset");
    }
    return route.fulfill({ json: { pid: "g2" } });
  });
  await page.goto("/me/goals");
  await page.getByTestId("goal-title").fill("Publish it");
  await page.getByTestId("goal-start").fill("2026-01-01");
  await page.getByTestId("goal-end").fill("2026-12-31");
  await page.getByTestId("goal-propose").dblclick();
  await expect(page.getByTestId("saving")).toHaveText("Saving…");
  expect(keys).toHaveLength(1);
  release();
  await expect(page.getByTestId("goal-form-error")).toBeVisible();
  await expect(page.getByTestId("saving")).toHaveText("");

  await page.getByTestId("goal-propose").click();
  await expect(page.getByTestId("goal-title")).toHaveValue("");
  await page.getByTestId("goal-title").fill("Publish it");
  await page.getByTestId("goal-propose").click();
  await expect.poll(() => keys.length).toBe(3);
  expect(keys[0]).toBeTruthy();
  expect(keys[1]).toBe(keys[0]);
  expect(keys[2]).not.toBe(keys[0]);
});

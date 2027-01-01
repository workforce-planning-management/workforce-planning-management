// Emergency contacts and backups (WPM-R40, WPM-R41, WPM-R326). The API is stubbed per test; an unstubbed /api/proxy call 404s loudly.

import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";
import { MASKED_WORKER, WORKER, stubSignedIn } from "./support";

test.describe("Emergency contacts and backups", () => {
  test.beforeEach(async ({ page }) => {
    await stubSignedIn(page);
  });

  test("a person provides emergency contacts and names a backup", async ({
    page,
  }) => {
    const base = `**/api/proxy/workers/${WORKER.pid}`;
    const contacts: Array<Record<string, unknown>> = [];
    const backups: Array<Record<string, unknown>> = [];
    const colleague = MASKED_WORKER;
    await page.route(
      `**/api/proxy/me/emergency-contacts?worker=${WORKER.pid}`,
      async (route) => {
        if (route.request().method() === "POST") {
          const body = route.request().postDataJSON();
          contacts.push({
            pid: `c${contacts.length + 1}`,
            priority: contacts.length + 1,
            alt_phone: null,
            email: null,
            note: null,
            on_behalf: false,
            ...body,
          });
          return route.fulfill({ json: { pid: `c${contacts.length}` } });
        }
        return route.fulfill({ json: contacts });
      },
    );
    await page.route(`${base}/backups`, (route) =>
      route.fulfill({ json: backups }),
    );
    // Written by the person's own route (WPM-T760).
    await page.route(
      `**/api/proxy/me/backups?worker=${WORKER.pid}`,
      async (route) => {
        if (route.request().method() === "POST") {
          const body = route.request().postDataJSON();
          backups.push({
            pid: `b${backups.length + 1}`,
            priority: backups.length + 1,
            backup_name: colleague.display_name,
            backup_title: colleague.job_title,
            starts_on: null,
            ends_on: null,
            note: null,
            on_behalf: false,
            ...body,
          });
          return route.fulfill({ json: { pid: `b${backups.length}` } });
        }
        return route.fulfill({ json: backups });
      },
    );
    await page.route(`${base}/cover*`, (route) =>
      route.fulfill({
        json: {
          on: "2026-10-05",
          worker_pid: WORKER.pid,
          covered_by: backups.length ? colleague.pid : null,
          covered_by_name: backups.length ? colleague.display_name : null,
          covered_by_title: null,
          backups_named: backups.length,
        },
      }),
    );

    await page.goto("/me");
    const panel = page.getByTestId("emergency-contacts");
    await expect(panel).toContainText("Emergency contacts");
    await expect(panel).toContainText("No emergency contacts yet.");
    await page.getByTestId("contact-name").fill("Sam Lee");
    await page.getByTestId("contact-relationship").fill("Partner");
    await page.getByTestId("contact-phone").fill("+44 7700 900123");
    await page.getByTestId("contact-add").click();
    await expect(page.getByTestId("contact-list")).toContainText("Sam Lee");
    await expect(page.getByTestId("contact-list")).toContainText("Partner");

    const backupsPanel = page.getByTestId("backups");
    await expect(backupsPanel).toContainText("No backup named yet.");
    await page.getByTestId("backup-choice").selectOption(colleague.pid);
    await page.getByTestId("backup-add").click();
    await expect(page.getByTestId("backup-list")).toContainText(
      colleague.display_name,
    );
    await expect(page.getByTestId("cover-today")).toContainText(
      colleague.display_name,
    );
  });

  test("a refused contact can be retried once and a late reply keeps the next draft", async ({
    page,
  }) => {
    const keys: Array<string | undefined> = [];
    const release = Promise.withResolvers<void>();
    let read = 0;
    await page.route(
      `**/api/proxy/me/emergency-contacts?worker=${WORKER.pid}`,
      async (route) => {
        if (route.request().method() === "GET") {
          if (++read === 2) return route.fulfill({ status: 500, json: {} });
          return route.fulfill({
            json:
              read === 1
                ? []
                : [
                    {
                      pid: "c1",
                      name: "Sam Lee",
                      relationship: "Partner",
                      phone: "01632960001",
                    },
                  ],
          });
        }
        keys.push(route.request().headers()["idempotency-key"]);
        if (keys.length === 1) return route.fulfill({ status: 500, json: {} });
        await release.promise;
        return route.fulfill({ json: { pid: "c1" } });
      },
    );
    await page.goto("/me");
    const panel = page.getByTestId("emergency-contacts");
    const add = panel.getByTestId("contact-add");
    const name = panel.getByTestId("contact-name");
    await expect(panel).toContainText("No emergency contacts yet.");
    await name.fill("Sam Lee");
    await panel.getByTestId("contact-relationship").fill("Partner");
    await panel.getByTestId("contact-phone").fill("01632960001");
    await add.click();
    await expect(panel.getByRole("alert")).toBeVisible();
    await expect(name).toHaveValue("Sam Lee");
    await add.click();
    await expect.poll(() => keys.length).toBe(2);
    await name.fill("Pat");
    await name.press("Enter");
    release.resolve();
    await expect(panel.getByRole("alert")).toBeVisible();
    await expect(panel.getByTestId("contact-list")).toBeEmpty();
    await panel.getByRole("button", { name: "Try again" }).click();
    await expect(panel.getByTestId("contact-list")).toContainText("Sam Lee");
    await expect(panel.getByRole("alert")).toHaveCount(0);
    await expect(name).toHaveValue("Pat");
    expect(keys[0]).toBeTruthy();
    expect(keys).toEqual([keys[0], keys[0]]);
  });

  test("removing a contact drops its personal data even if the new list fails", async ({
    page,
  }) => {
    let removed = false;
    await page.route(
      `**/api/proxy/me/emergency-contacts?worker=${WORKER.pid}`,
      (route) =>
        removed
          ? route.fulfill({ status: 500, json: {} })
          : route.fulfill({
              json: [
                {
                  pid: "c1",
                  name: "Sam Lee",
                  relationship: "Partner",
                  phone: "01632960001",
                },
              ],
            }),
    );
    await page.route("**/api/proxy/me/emergency-contacts/c1", (route) => {
      removed = route.request().method() === "DELETE";
      return route.fulfill({ json: {} });
    });
    await page.goto("/me");
    const panel = page.getByTestId("emergency-contacts");
    await panel.getByRole("button", { name: "Remove" }).click();
    await expect(panel.getByRole("alert")).toBeVisible();
    await expect(panel.getByTestId("contact-list")).toBeEmpty();
  });

  test("a backup refusal keeps the dates and delayed success keeps the next note", async ({
    page,
  }) => {
    const base = `**/api/proxy/workers/${WORKER.pid}`;
    const release = Promise.withResolvers<void>();
    const sent: unknown[] = [];
    await page.route(`${base}/backups`, (route) =>
      route.fulfill({
        json:
          sent.length === 2
            ? [
                {
                  pid: "b1",
                  backup_pid: MASKED_WORKER.pid,
                  backup_name: MASKED_WORKER.display_name,
                },
              ]
            : [],
      }),
    );
    await page.route(`${base}/cover*`, (route) =>
      route.fulfill({ status: 403, json: {} }),
    );
    await page.route(
      `**/api/proxy/me/backups?worker=${WORKER.pid}`,
      async (route) => {
        sent.push(route.request().postDataJSON());
        if (sent.length === 1) return route.fulfill({ status: 422, json: {} });
        await release.promise;
        return route.fulfill({ json: { pid: "b1" } });
      },
    );
    await page.goto("/me");
    const panel = page.getByTestId("backups");
    const choice = panel.getByTestId("backup-choice");
    const add = panel.getByTestId("backup-add");
    const note = panel.getByLabel("Note (optional)");
    const from = panel.getByLabel("From (optional)");
    await choice.selectOption(MASKED_WORKER.pid);
    await from.fill("2027-01-04");
    await note.fill("Mornings");
    await add.click();
    await expect(panel.getByTestId("error")).toBeVisible();
    await expect(from).toHaveValue("2027-01-04");
    await expect(choice).toHaveValue(MASKED_WORKER.pid);
    await add.click();
    await expect.poll(() => sent.length).toBe(2);
    await note.fill("Evenings");
    await note.press("Enter");
    release.resolve();
    await expect(panel.getByTestId("backup-list")).toContainText(
      MASKED_WORKER.display_name,
    );
    await expect(add).toBeEnabled();
    await expect(note).toHaveValue("Evenings");
    await expect(choice).toHaveValue("");
    await expect(panel.getByRole("alert")).toHaveCount(0);
    expect(sent).toEqual(
      Array(2).fill({
        backup_pid: MASKED_WORKER.pid,
        starts_on: "2027-01-04",
        note: "Mornings",
      }),
    );
  });

  test("a failed cover read leaves the backup list useful and a retry never repeats removal", async ({
    page,
  }) => {
    const base = `**/api/proxy/workers/${WORKER.pid}`;
    let removed = 0;
    let fail = true;
    await page.route(`${base}/backups`, (route) => {
      if (removed && fail) return route.fulfill({ status: 500, json: {} });
      return route.fulfill({
        json: removed
          ? []
          : [
              {
                pid: "b1",
                backup_pid: MASKED_WORKER.pid,
                backup_name: MASKED_WORKER.display_name,
              },
            ],
      });
    });
    await page.route(`${base}/cover*`, (route) =>
      fail
        ? route.fulfill({ status: 500, json: {} })
        : route.fulfill({ json: { backups_named: 0, covered_by_name: null } }),
    );
    await page.route("**/api/proxy/me/backups/b1", (route) => {
      if (route.request().method() === "DELETE") removed++;
      return route.fulfill({ json: {} });
    });
    await page.goto("/me");
    const panel = page.getByTestId("backups");
    await expect(panel.getByRole("alert")).toBeVisible();
    await expect(panel.getByTestId("cover-today")).toHaveCount(0);
    await expect(panel.getByTestId("backup-list")).toContainText(
      MASKED_WORKER.display_name,
    );
    await panel.getByRole("button", { name: "Remove" }).click();
    await expect(panel.getByTestId("backup-list")).toBeEmpty();
    const retry = panel.getByRole("button", { name: "Try again" });
    await expect(retry).toBeEnabled();
    fail = false;
    await retry.click();
    await expect(panel).toContainText("No backup named yet.");
    await expect(panel.getByRole("alert")).toHaveCount(0);
    expect(removed).toBe(1);
  });

  test.describe("changing an emergency contact (WPM-T756)", () => {
    const CONTACT = {
      pid: "c1",
      name: "Sam Lee",
      relationship: "Partner",
      phone: "+44 7700 900123",
      alt_phone: null,
      email: "sam@example.org",
      priority: 1,
      note: null,
      on_behalf: false,
    };

    /** The panel with one contact; `sent` collects each PUT body, and `refuse` answers the next one with a 500. */
    async function open(page: Page) {
      const state = {
        sent: [] as Record<string, unknown>[],
        refuse: false,
        contact: { ...CONTACT } as Record<string, unknown>,
      };
      const base = `**/api/proxy/workers/${WORKER.pid}`;
      await page.route(
        `**/api/proxy/me/emergency-contacts?worker=${WORKER.pid}`,
        (route) => route.fulfill({ json: [state.contact] }),
      );
      await page.route(`${base}/backups`, (route) =>
        route.fulfill({ json: [] }),
      );
      await page.route("**/api/proxy/me/emergency-contacts/c1", (route) => {
        expect(route.request().method()).toBe("PUT");
        const body = route.request().postDataJSON();
        state.sent.push(body);
        if (state.refuse) {
          state.refuse = false;
          return route.fulfill({ status: 500, json: {} });
        }
        state.contact = { ...state.contact, ...body };
        return route.fulfill({ json: state.contact });
      });
      await page.goto("/me");
      await page.getByRole("button", { name: "Edit Sam Lee" }).click();
      const dialog = page.getByRole("dialog", {
        name: "Edit emergency contact",
      });
      await expect(dialog).toBeVisible();
      return { state, dialog };
    }

    test("sends only what changed, and gives focus back", async ({ page }) => {
      const { state, dialog } = await open(page);
      await expect(dialog.getByLabel("Name", { exact: true })).toBeFocused();
      await dialog.getByLabel("Phone", { exact: true }).fill("+44 7700 900456");
      await dialog.getByLabel("Email (optional)").fill("");
      await dialog.getByRole("button", { name: "Save" }).click();
      await expect(dialog).toHaveCount(0);
      expect(state.sent).toEqual([{ phone: "+44 7700 900456", email: "" }]);
      await expect(page.getByTestId("contact-list")).toContainText(
        "+44 7700 900456",
      );
      await expect(
        page.getByRole("button", { name: "Edit Sam Lee" }),
      ).toBeFocused();
    });

    test("HR changes one from the worker's page, by the worker's route", async ({
      page,
    }) => {
      const sent: unknown[] = [];
      await page.route(`**/api/proxy/workers/${WORKER.pid}`, (route) =>
        route.fulfill({ json: WORKER }),
      );
      await page.route(
        `**/api/proxy/workers/${WORKER.pid}/emergency-contacts`,
        (route) => route.fulfill({ json: [CONTACT] }),
      );
      await page.route("**/api/proxy/emergency-contacts/c1", (route) => {
        sent.push(route.request().postDataJSON());
        return route.fulfill({ json: CONTACT });
      });
      await page.goto(`/workers/${WORKER.pid}`);
      await page.getByRole("button", { name: "Edit Sam Lee" }).click();
      const dialog = page.getByTestId("contact-editor");
      await dialog.getByLabel("Relationship").fill("Spouse");
      await dialog.getByRole("button", { name: "Save" }).click();
      await expect(dialog).toHaveCount(0);
      expect(sent).toEqual([{ relationship: "Spouse" }]);
    });

    test("says which field to correct, and sends nothing until it is", async ({
      page,
    }) => {
      const { state, dialog } = await open(page);
      const phone = dialog.getByLabel("Phone", { exact: true });
      await phone.fill("call me");
      await phone.press("Enter");
      await expect(phone).toBeFocused();
      await expect(phone).toHaveAttribute("aria-invalid", "true");
      await expect(dialog).toContainText(
        "Enter a phone number with 5 to 15 digits",
      );
      expect(state.sent).toEqual([]);
    });

    test("keeps what was typed when the save fails, so it can be tried again", async ({
      page,
    }) => {
      const { state, dialog } = await open(page);
      state.refuse = true;
      await dialog.getByLabel("Relationship").fill("Spouse");
      await dialog.getByRole("button", { name: "Save" }).click();
      await expect(dialog.getByTestId("contact-edit-error")).toBeVisible();
      await expect(dialog.getByLabel("Relationship")).toHaveValue("Spouse");
      await dialog.getByRole("button", { name: "Save" }).click();
      await expect(dialog).toHaveCount(0);
      expect(state.sent).toEqual([
        { relationship: "Spouse" },
        { relationship: "Spouse" },
      ]);
    });

    test("Escape, Cancel and an unchanged save all send nothing", async ({
      page,
    }) => {
      const { state, dialog } = await open(page);
      const again = page.getByRole("button", { name: "Edit Sam Lee" });
      await dialog.getByLabel("Relationship").fill("Spouse");
      await page.keyboard.press("Escape");
      await expect(dialog).toHaveCount(0);
      await again.click();
      // A new draft: what was abandoned is not kept.
      await expect(dialog.getByLabel("Relationship")).toHaveValue("Partner");
      await dialog.getByRole("button", { name: "Cancel" }).click();
      await expect(dialog).toHaveCount(0);
      await again.click();
      await dialog.getByRole("button", { name: "Save" }).click();
      await expect(dialog).toHaveCount(0);
      expect(state.sent).toEqual([]);
    });

    for (const theme of ["light", "dark"])
      test(`the editor passes axe at phone width, ${theme}`, async ({
        page,
      }) => {
        await page.setViewportSize({ width: 390, height: 844 });
        await page.addInitScript(
          (value) => localStorage.setItem("mxi.wpm.theme", value),
          theme,
        );
        const { dialog } = await open(page);
        // With an error showing, so its colours are checked too.
        await dialog.getByLabel("Name", { exact: true }).fill("");
        await dialog.getByRole("button", { name: "Save" }).click();
        await expect(dialog).toContainText("Enter a name");
        // A colour read while the editor is still fading in is not the colour it has.
        await expect
          .poll(() => page.evaluate(() => document.getAnimations().length))
          .toBe(0);
        const result = await new AxeBuilder({ page })
          .include('[data-testid="contact-editor"]')
          .withTags(["wcag2a", "wcag2aa"])
          .analyze();
        expect(result.violations).toEqual([]);
        const overflow = await dialog.evaluate(
          (node) => node.scrollWidth - node.clientWidth,
        );
        expect(overflow).toBeLessThanOrEqual(0);
        await page.screenshot({
          path: `test-results/contact-editor-${theme}.png`,
        });
      });
  });
});

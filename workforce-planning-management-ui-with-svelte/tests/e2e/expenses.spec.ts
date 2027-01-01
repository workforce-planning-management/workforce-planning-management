// Expense claims (WPM-R55, WPM-R326). The API is stubbed per test; an unstubbed /api/proxy call 404s loudly.

import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";
import { WORKER, stubSignedIn } from "./support";

test.describe("Expense claims", () => {
  test.beforeEach(async ({ page }) => {
    await stubSignedIn(page);
  });

  /** A tiny in-memory expense service: one claim, with the `can` flags the real one sends. */
  async function stubExpenses(
    page: Page,
    role: "claimant" | "decider",
    seed?: { status: string },
  ) {
    const cid = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";
    type Item = {
      pid: string;
      incurred_on: string;
      category: string;
      amount_minor: number;
      description: string | null;
      receipt_ref: string | null;
    };
    const state = {
      claim: seed
        ? {
            pid: cid,
            status: seed.status,
            title: "Leeds visit",
            currency: "GBP",
            note: null as string | null,
            paid: null as string | null,
          }
        : (null as null | {
            pid: string;
            status: string;
            title: string;
            currency: string;
            note: string | null;
            paid: string | null;
          }),
      items: (seed
        ? [
            {
              pid: "i1",
              incurred_on: "2026-10-01",
              category: "travel",
              amount_minor: 4250,
              description: "train",
              receipt_ref: null,
            },
          ]
        : []) as Item[],
    };
    const sent: Array<{ verb: string; body: unknown }> = [];
    const summary = () => ({
      pid: cid,
      worker_pid: WORKER.pid,
      title: state.claim!.title,
      description: null,
      currency: state.claim!.currency,
      status: state.claim!.status,
      total_minor: state.items.reduce((n, i) => n + i.amount_minor, 0),
      item_count: state.items.length,
      submitted_at: null,
      decided_at: null,
      decision_note: state.claim!.note,
      reimbursed_on: state.claim!.paid,
      on_behalf: false,
      worker_name: WORKER.display_name,
    });
    const detail = () => {
      const st = state.claim!.status;
      const seen = new Map<string, number>();
      for (const i of state.items)
        seen.set(
          `${i.incurred_on}|${i.category}|${i.amount_minor}`,
          (seen.get(`${i.incurred_on}|${i.category}|${i.amount_minor}`) ?? 0) +
            1,
        );
      return {
        ...summary(),
        items: state.items.map((i) => ({
          ...i,
          possible_duplicate:
            (seen.get(`${i.incurred_on}|${i.category}|${i.amount_minor}`) ??
              0) > 1,
        })),
        can: {
          edit: role === "claimant" && st === "draft",
          submit:
            role === "claimant" && st === "draft" && state.items.length > 0,
          withdraw: role === "claimant" && st === "submitted",
          cancel: role === "claimant" && (st === "draft" || st === "submitted"),
          decide: role === "decider" && st === "submitted",
          reimburse: role === "decider" && st === "approved",
        },
      };
    };
    await page.route(
      `**/api/proxy/workers/${WORKER.pid}/expense-claims`,
      (route) => route.fulfill({ json: state.claim ? [summary()] : [] }),
    );
    // The claimant writes by their own routes, and only a decider by the claim's (WPM-T761).
    await page.route(
      `**/api/proxy/me/expense-claims?worker=${WORKER.pid}`,
      (route) => {
        const body = route.request().postDataJSON();
        state.claim = {
          pid: cid,
          status: "draft",
          title: body.title,
          currency: body.currency,
          note: null,
          paid: null,
        };
        return route.fulfill({ json: summary() });
      },
    );
    const written =
      role === "claimant" ? "me/expense-claims" : "expense-claims";
    await page.route(
      (url) => url.pathname === "/api/proxy/expense-claims",
      (route) => {
        const wanted = new URL(route.request().url()).searchParams.get(
          "status",
        );
        return route.fulfill({
          json: state.claim && state.claim.status === wanted ? [summary()] : [],
        });
      },
    );
    await page.route(`**/api/proxy/expense-claims/${cid}`, (route) =>
      route.fulfill({ json: detail() }),
    );
    // Generic verb handler first: Playwright prefers the LAST registered match, so the
    // more specific `/items` route below must come after it.
    await page.route(`**/api/proxy/${written}/${cid}/*`, (route) => {
      const verb = route.request().url().split("/").pop()!;
      const body = route.request().postDataJSON();
      sent.push({ verb, body });
      const to: Record<string, string> = {
        submit: "submitted",
        withdraw: "draft",
        cancel: "cancelled",
        approve: "approved",
        reject: "rejected",
        reimburse: "reimbursed",
      };
      state.claim!.status = to[verb]!;
      if (verb === "reject") state.claim!.note = body?.note ?? null;
      if (verb === "reimburse")
        state.claim!.paid = body?.reimbursed_on ?? "2026-10-07";
      return route.fulfill({ json: summary() });
    });
    await page.route(`**/api/proxy/${written}/${cid}/items`, (route) => {
      const b = route.request().postDataJSON();
      state.items.push({
        pid: `i${state.items.length + 1}`,
        description: null,
        receipt_ref: null,
        ...b,
      });
      return route.fulfill({ json: { pid: `i${state.items.length}` } });
    });
    await page.route("**/api/proxy/me/expense-items/*", (route) => {
      const pid = route.request().url().split("/").pop();
      state.items = state.items.filter((i) => i.pid !== pid);
      return route.fulfill({ status: 204, body: "" });
    });
    return sent;
  }

  async function confirmAction(page: Page, button: string, accept: boolean) {
    const messages: string[] = [];
    page.once("dialog", async (dialog) => {
      messages.push(dialog.message());
      await (accept ? dialog.accept() : dialog.dismiss());
    });
    await page.getByTestId(button).click();
    expect(messages).toHaveLength(1);
    expect(messages[0]).toContain("Leeds visit");
  }

  test("retrying a claim keeps its key and a later title survives a failed list refresh", async ({
    page,
  }) => {
    await stubExpenses(page, "claimant");
    const release = Promise.withResolvers<void>();
    const keys: (string | undefined)[] = [];
    await page.route(
      `**/api/proxy/me/expense-claims?worker=${WORKER.pid}`,
      async (route) => {
        keys.push(route.request().headers()["idempotency-key"]);
        if (keys.length === 1) return route.fulfill({ status: 503 });
        await release.promise;
        return route.fallback();
      },
    );
    await page.goto("/me");
    const panel = page.getByTestId("expense-claims");
    await expect(panel.getByTestId("expense-none")).toBeVisible();
    await page.route(
      `**/api/proxy/workers/${WORKER.pid}/expense-claims`,
      (route) => route.fulfill({ status: 500 }),
      { times: 1 },
    );
    const title = panel.getByTestId("expense-title");
    const create = panel.getByTestId("expense-create");
    await title.fill("Leeds visit");
    await panel.getByTestId("expense-currency").fill("GBP");
    await create.click();
    await expect(panel.getByRole("alert")).toBeVisible();
    await expect(title).toHaveValue("Leeds visit");
    await create.click();
    await expect.poll(() => keys.length).toBe(2);
    await title.fill("Next visit");
    await title.press("Enter");
    release.resolve();
    await expect(panel.getByTestId("expense-claim")).toContainText(
      "Leeds visit",
    );
    await expect(title).toHaveValue("Next visit");
    await expect(panel.getByTestId("expense-none")).toHaveCount(0);
    await panel.getByTestId("expense-list-retry").click();
    await expect(panel.getByTestId("expense-list")).toContainText(
      "Leeds visit",
    );
    await expect(panel.getByRole("alert")).toHaveCount(0);
    expect(keys[0]).toBeTruthy();
    expect(keys).toEqual([keys[0], keys[0]]);
  });

  test("a late item refusal keeps newer text and amounts, and a read retry never adds again", async ({
    page,
  }) => {
    await stubExpenses(page, "claimant", { status: "draft" });
    const release = Promise.withResolvers<void>();
    const sent: unknown[] = [];
    await page.route(
      "**/api/proxy/me/expense-claims/*/items",
      async (route) => {
        sent.push(route.request().postDataJSON());
        if (sent.length > 1) return route.fallback();
        await release.promise;
        return route.fulfill({ status: 422 });
      },
    );
    await page.goto("/me");
    const panel = page.getByTestId("expense-claims");
    await panel.getByRole("button", { name: "Leeds visit" }).click();
    const amount = panel.getByTestId("expense-amount");
    const description = panel.getByTestId("expense-description");
    const receipt = panel.getByTestId("expense-receipt");
    const add = panel.getByTestId("expense-add");
    await panel.getByTestId("expense-date").fill("2026-10-02");
    await amount.fill("7");
    await description.fill("Lunch");
    await receipt.fill("R1");
    await add.click();
    await expect.poll(() => sent.length).toBe(1);
    await amount.fill("8");
    await description.fill("Taxi");
    await receipt.fill("R2");
    release.resolve();
    await expect(panel.getByTestId("expense-error")).toBeVisible();
    await expect(amount).toHaveValue("8");
    await expect(description).toHaveValue("Taxi");
    await expect(receipt).toHaveValue("R2");
    const saved = Promise.withResolvers<void>();
    await page.route(
      "**/api/proxy/me/expense-claims/*/items",
      async (route) => {
        await saved.promise;
        return route.fallback();
      },
      { times: 1 },
    );
    await page.route(
      "**/api/proxy/expense-claims/*",
      (route) => route.fulfill({ status: 500 }),
      { times: 1 },
    );
    await add.click();
    await expect(add).toBeDisabled();
    await expect(panel.getByTestId("expense-submit")).toBeDisabled();
    await expect(panel.getByTestId("expense-remove")).toBeDisabled();
    await amount.fill("9");
    await description.fill("Bus");
    await receipt.fill("R3");
    await receipt.press("Enter");
    saved.resolve();
    await expect(panel.getByTestId("expense-detail-retry")).toBeVisible();
    await expect(panel.getByTestId("expense-total")).toHaveCount(0);
    await expect(panel.getByTestId("expense-list")).toContainText("£50.50");
    await panel.getByTestId("expense-detail-retry").click();
    await expect(panel.getByTestId("expense-total")).toHaveText("£50.50");
    await expect(panel.getByTestId("expense-items")).toContainText("Taxi");
    await expect(amount).toHaveValue("9");
    await expect(description).toHaveValue("Bus");
    await expect(receipt).toHaveValue("R3");
    expect(sent).toHaveLength(2);
    expect(sent[1]).toMatchObject({
      description: "Taxi",
      receipt_ref: "R2",
      amount_minor: 800,
    });
  });

  test("a cancelled confirmation sends nothing and failed queue reads hide completed decisions", async ({
    page,
  }) => {
    const sent = await stubExpenses(page, "decider", { status: "submitted" });
    await page.goto("/expenses");
    await page.getByTestId(/expense-open-/).click();
    const note = page.getByTestId("expense-note");
    await note.fill("Missing evidence");
    await confirmAction(page, "expense-reject", false);
    await expect(note).toHaveValue("Missing evidence");
    expect(sent).toEqual([]);
    await page.route(
      (url) => url.pathname === "/api/proxy/expense-claims",
      (route) => route.fulfill({ status: 500 }),
      { times: 1 },
    );
    await confirmAction(page, "expense-reject", true);
    await expect(page.getByTestId("expense-queue-retry")).toBeVisible();
    await expect(page.getByTestId("expense-queue")).toHaveCount(0);
    await page.getByTestId("expense-queue-retry").click();
    await expect(page.getByTestId("expense-queue-empty")).toBeVisible();
    expect(sent).toEqual([
      { verb: "reject", body: { note: "Missing evidence" } },
    ]);
  });

  for (const theme of ["light", "dark"])
    test(`a cancelled claim needs confirmation and a read retry at phone width, ${theme}`, async ({
      page,
    }) => {
      await page.setViewportSize({ width: 390, height: 844 });
      await page.addInitScript(
        (value) => localStorage.setItem("mxi.wpm.theme", value),
        theme,
      );
      const sent = await stubExpenses(page, "claimant", { status: "draft" });
      await page.goto("/me");
      const panel = page.getByTestId("expense-claims");
      await panel.getByRole("button", { name: "Leeds visit" }).click();
      await confirmAction(page, "expense-cancel", false);
      expect(sent).toEqual([]);
      await expect(panel.getByTestId("expense-item-form")).toBeVisible();
      await page.route(
        `**/api/proxy/workers/${WORKER.pid}/expense-claims`,
        (route) => route.fulfill({ status: 500 }),
        { times: 1 },
      );
      await confirmAction(page, "expense-cancel", true);
      await expect(panel.getByTestId("expense-status")).toContainText(
        "Cancelled",
      );
      await expect(panel.getByTestId("expense-item-form")).toHaveCount(0);
      await expect(panel.getByTestId("expense-list")).toHaveCount(0);
      const retry = panel.getByTestId("expense-list-retry");
      await expect(retry).toBeEnabled();
      await expect
        .poll(() => page.evaluate(() => document.getAnimations().length))
        .toBe(0);
      await panel.screenshot({ path: `test-results/expenses-${theme}.png` });
      expect(
        await panel.evaluate((node) => node.scrollWidth - node.clientWidth),
      ).toBeLessThanOrEqual(0);
      const result = await new AxeBuilder({ page })
        .include('[data-testid="expense-claims"]')
        .withTags(["wcag2a", "wcag2aa"])
        .analyze();
      expect(result.violations).toEqual([]);
      await retry.click();
      await expect(panel.getByTestId("expense-list")).toContainText(
        "Cancelled",
      );
      expect(sent.map((s) => s.verb)).toEqual(["cancel"]);
    });

  test("a person builds an expense claim, sees a duplicate flagged, submits it, and cannot approve it", async ({
    page,
  }) => {
    await stubExpenses(page, "claimant");
    await page.goto("/me");
    const panel = page.getByTestId("expense-claims");
    await expect(panel.getByTestId("expense-none")).toBeVisible();
    await panel.getByTestId("expense-title").fill("Leeds visit");
    await panel.getByTestId("expense-currency").fill("GBP");
    await panel.getByTestId("expense-create").click();
    // The new draft opens: add two identical lunches and a fare.
    const add = async (category: string, amount: string) => {
      await panel.getByTestId("expense-date").fill("2026-10-01");
      await panel.getByTestId("expense-category").selectOption(category);
      await panel.getByTestId("expense-amount").fill(amount);
      await panel.getByTestId("expense-add").click();
    };
    await add("travel", "42.50");
    await add("meals", "12.50");
    await expect(panel.getByTestId("expense-total")).toHaveText("£55.00");
    await expect(panel.getByTestId("expense-duplicate")).toHaveCount(0);
    await add("meals", "12.50");
    await expect(panel.getByTestId("expense-total")).toHaveText("£67.50");
    await expect(panel.getByTestId("expense-duplicate")).toHaveCount(2);
    // Flagged, not refused: remove one, and the flag goes.
    await panel.getByTestId("expense-remove").last().click();
    await expect(panel.getByTestId("expense-duplicate")).toHaveCount(0);
    await panel.getByTestId("expense-submit").click();
    await expect(panel.getByTestId("expense-status")).toContainText(
      "Submitted",
    );
    // Nothing editable, and — the point — no way for the claimant to decide.
    await expect(panel.getByTestId("expense-item-form")).toHaveCount(0);
    await expect(panel.getByTestId("expense-approve")).toHaveCount(0);
    await expect(panel.getByTestId("expense-reject")).toHaveCount(0);
    await panel.getByTestId("expense-withdraw").click();
    await expect(panel.getByTestId("expense-status")).toContainText("Draft");
  });

  test("opening another claim never leaves the last one's actions on screen (WPM-R326)", async ({
    page,
  }) => {
    const ids = {
      a: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
      b: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
    };
    const summary = (pid: string, title: string) => ({
      pid,
      worker_pid: WORKER.pid,
      title,
      description: null,
      currency: "GBP",
      status: "submitted",
      total_minor: 4250,
      item_count: 1,
      submitted_at: null,
      decided_at: null,
      decision_note: null,
      reimbursed_on: null,
      on_behalf: false,
      worker_name: WORKER.display_name,
    });
    await page.route(
      `**/api/proxy/workers/${WORKER.pid}/expense-claims`,
      (route) =>
        route.fulfill({
          json: [summary(ids.a, "Claim A"), summary(ids.b, "Claim B")],
        }),
    );
    const detail = (pid: string, title: string) => ({
      ...summary(pid, title),
      items: [],
      can: {
        edit: false,
        submit: false,
        withdraw: false,
        cancel: false,
        decide: true,
        reimburse: false,
      },
    });
    await page.route(`**/api/proxy/expense-claims/${ids.a}`, (route) =>
      route.fulfill({ json: detail(ids.a, "Claim A") }),
    );
    // Claim B is slow to answer.
    let answer = () => {};
    const slow = new Promise<void>((resolve) => (answer = resolve));
    await page.route(`**/api/proxy/expense-claims/${ids.b}`, async (route) => {
      await slow;
      return route.fulfill({ json: detail(ids.b, "Claim B") });
    });
    await page.goto("/me");
    const panel = page.getByTestId("expense-claims");
    await panel.getByRole("button", { name: "Claim A" }).click();
    await expect(panel.getByTestId("expense-approve")).toBeVisible();
    await panel.getByRole("button", { name: "Claim B" }).click();
    await expect(panel.getByTestId("expense-approve")).toHaveCount(0);
    answer();
    await expect(panel.getByTestId("expense-approve")).toBeVisible();
  });

  test("no currency is assumed: a claim cannot start until the person names one (WPM-T376)", async ({
    page,
  }) => {
    await stubExpenses(page, "claimant");
    const posted: unknown[] = [];
    page.on("request", (request) => {
      if (
        request.method() === "POST" &&
        request.url().endsWith(`/me/expense-claims?worker=${WORKER.pid}`)
      )
        posted.push(request.postDataJSON());
    });
    await page.goto("/en-001/me");
    const panel = page.getByTestId("expense-claims");
    await expect(panel.getByTestId("expense-currency")).toHaveValue("");
    await panel.getByTestId("expense-title").fill("Osaka visit");
    await panel.getByTestId("expense-create").click();
    await expect(panel.getByTestId("expense-create-error")).toContainText(
      "three-letter code",
    );
    expect(posted).toHaveLength(0);
    // A yen claim: the amount is whole yen, not hundredths (WPM-T373).
    await panel.getByTestId("expense-currency").fill("jpy");
    await panel.getByTestId("expense-create").click();
    await expect
      .poll(() => posted.at(-1))
      .toEqual({
        title: "Osaka visit",
        currency: "JPY",
      });
    await panel.getByTestId("expense-date").fill("2026-10-01");
    await panel.getByTestId("expense-amount").fill("1500");
    await panel.getByTestId("expense-add").click();
    await expect(panel.getByTestId("expense-total")).toHaveText("JP¥1,500");
    await expect(panel.getByTestId("expense-items")).toContainText("JP¥1,500");
  });

  test("an amount is read in the page's own number format: a decimal comma in German (WPM-T376)", async ({
    page,
  }) => {
    await stubExpenses(page, "claimant");
    const items: Array<{ amount_minor: number }> = [];
    page.on("request", (request) => {
      if (request.method() === "POST" && request.url().endsWith("/items"))
        items.push(request.postDataJSON());
    });
    await page.goto("/de-001/me");
    const panel = page.getByTestId("expense-claims");
    await panel.getByTestId("expense-title").fill("Reise nach Köln");
    await panel.getByTestId("expense-currency").fill("EUR");
    await panel.getByTestId("expense-create").click();
    await panel.getByTestId("expense-date").fill("2026-10-01");
    // WPM-R214, WPM-D204: "12.50" used to post 125,000 euro cents.
    await panel.getByTestId("expense-amount").fill("12.50");
    await panel.getByTestId("expense-add").click();
    await expect(panel.getByTestId("expense-error")).toBeVisible();
    await expect(panel.getByTestId("expense-amount")).toHaveValue("12.50");
    expect(items).toHaveLength(0);
    await panel.getByTestId("expense-amount").fill("1.234,50");
    await panel.getByTestId("expense-add").click();
    await expect.poll(() => items.at(-1)?.amount_minor).toBe(123_450);
    await expect(panel.getByTestId("expense-total")).toHaveText(
      /^1\.234,50\s€$/u,
    );
    await panel.getByTestId("expense-date").fill("2026-10-02");
    await panel.getByTestId("expense-amount").fill("12,5");
    await panel.getByTestId("expense-add").click();
    await expect.poll(() => items.at(-1)?.amount_minor).toBe(1250);
    await expect(panel.getByTestId("expense-total")).toHaveText(
      /^1\.247,00\s€$/u,
    );
    // Text that is not a number is refused before anything is sent.
    await panel.getByTestId("expense-amount").fill("zwölf");
    await panel.getByTestId("expense-add").click();
    await expect(panel.getByTestId("expense-error")).toBeVisible();
    expect(items).toHaveLength(2);
    const result = await new AxeBuilder({ page })
      .include('[data-testid="expense-claims"]')
      .withTags(["wcag2a", "wcag2aa"])
      .analyze();
    expect(
      result.violations.map(
        (v) => `${v.id}: ${v.nodes.map((n) => n.html).join(" | ")}`,
      ),
    ).toEqual([]);
  });

  test("a manager decides claims from the queue: a rejection needs a note, then approve and reimburse", async ({
    page,
  }) => {
    const sent = await stubExpenses(page, "decider", { status: "submitted" });
    await page.goto("/expenses");
    const queue = page.getByTestId("expense-queue");
    await expect(queue).toContainText(WORKER.display_name);
    await expect(queue).toContainText("£42.50");
    await page.getByTestId(/expense-open-/).click();
    // Rejecting without a reason is refused before anything is sent.
    await page.getByTestId("expense-reject").click();
    await expect(page.getByTestId("expense-error")).toBeVisible();
    expect(sent).toHaveLength(0);
    // A decider cannot edit the claim.
    await expect(page.getByTestId("expense-item-form")).toHaveCount(0);
    await page.getByTestId("expense-note").fill("fine");
    await confirmAction(page, "expense-approve", true);
    await expect
      .poll(() => sent.at(-1))
      .toEqual({ verb: "approve", body: { note: "fine" } });
    // It leaves the submitted queue; reimburse it from the approved one.
    await expect(page.getByTestId("expense-queue-empty")).toBeVisible();
    await page.getByTestId("expense-queue-status").selectOption("approved");
    await page.getByTestId(/expense-open-/).click();
    await page.getByTestId("expense-paid-on").fill("2026-10-07");
    await confirmAction(page, "expense-reimburse", true);
    await expect
      .poll(() => sent.at(-1))
      .toEqual({
        verb: "reimburse",
        body: { reimbursed_on: "2026-10-07" },
      });
    await expect(page.getByTestId("expense-queue-empty")).toBeVisible();
  });
});

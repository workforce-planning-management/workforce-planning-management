// What a worker's page lets someone do in the panels that were split out of it (WPM-T267): answer a health
// prompt, send a pulse score, ask for an adjustment, record an ergonomic assessment, run a 360. Each write is
// recorded and its body checked. The API is stubbed per test; an unstubbed /api/proxy call 404s loudly.

import { expect, test, type Page } from "@playwright/test";
import { WORKER, useTheme, checkPhonePanel } from "./support";
import { base, json, stubWorkerPage } from "./fixtures";

const W = `**/api/proxy/workers/${WORKER.pid}`;

/** Record every POST under a pattern as "path body" and answer it. */
async function record(
  page: Page,
  pattern: string,
  writes: string[],
  answer: unknown = { pid: "new" },
) {
  await page.route(pattern, (route) => {
    if (route.request().method() === "GET") return route.fallback();
    const { pathname, search } = new URL(route.request().url());
    writes.push(
      `${pathname.split("/proxy")[1]}${search} ${route.request().postData() ?? ""}`.trim(),
    );
    return route.fulfill({ json: answer });
  });
}

test.describe("Worker page panels", () => {
  test.beforeEach(async ({ page }) => {
    await base(page);
    await stubWorkerPage(page);
  });

  test("a withheld payslip reads Withheld on the worker's page, and a flagged zero stays 0.00 (WPM-D260)", async ({
    page,
  }) => {
    const slip = (n: number, over: Record<string, unknown>) => ({
      pid: `77777777-7777-4777-8777-77777777777${n}`,
      run_pid: "66666666-6666-4666-8666-666666666667",
      worker_pid: WORKER.pid,
      currency: "GBP",
      ...over,
    });
    await json(page, `${W}/payslips`, [
      slip(1, {
        withheld: true,
        gross_minor: null,
        deductions: null,
        net_minor: null,
        statutory_overtime_minor: null,
        employer_cost_minor: null,
        employer_costs: null,
      }),
      slip(2, {
        withheld: false,
        gross_minor: 0,
        deductions: [],
        net_minor: 0,
        statutory_overtime_minor: 0,
        employer_cost_minor: 0,
        employer_costs: [],
      }),
    ]);
    await page.goto(`/workers/${WORKER.pid}`);
    const table = page.getByRole("table", { name: "Payslips" });
    await expect(table.getByText("Withheld", { exact: true })).toHaveCount(2);
    await expect(table.getByText("£0.00", { exact: true })).toHaveCount(2);
    // Sorted either way on gross, the withheld payslip is after the one with an amount.
    const sortGross = table
      .getByRole("columnheader", { name: /Gross/ })
      .getByRole("button");
    for (let i = 0; i < 2; i++) {
      await sortGross.click();
      const rows = table.getByRole("row");
      await expect(rows.nth(1)).toContainText("£0.00");
      await expect(rows.nth(2)).toContainText("Withheld");
    }
  });

  test("answers a health prompt and sends an anonymous pulse score", async ({
    page,
  }) => {
    const writes: string[] = [];
    await record(
      page,
      `**/api/proxy/me/wellbeing-acknowledgements?worker=${WORKER.pid}`,
      writes,
    );
    await record(
      page,
      "**/api/proxy/me/pulse-surveys/s1/responses",
      writes,
      {},
    );
    await page.goto(`/workers/${WORKER.pid}`);
    await page
      .getByTestId("wellbeing-prompts")
      .getByRole("button", { name: "I've booked it" })
      .click();
    await expect.poll(() => writes.length).toBe(1);
    expect(writes[0]).toBe(
      `/me/wellbeing-acknowledgements?worker=${WORKER.pid} {"entitlement_pid":"p1","response":"booked"}`,
    );
    await page
      .getByTestId("pulse-surveys")
      .getByRole("button", { name: "4", exact: true })
      .click();
    await expect(page.getByTestId("pulse-surveys")).toContainText("Thanks");
    expect(writes[1]).toBe(
      `/me/pulse-surveys/s1/responses {"worker_pid":"${WORKER.pid}","score":4}`,
    );
  });

  test("an action reads again only the sections it can change (WPM-R328)", async ({
    page,
  }) => {
    const reads: string[] = [];
    page.on("request", (request) => {
      const { pathname } = new URL(request.url());
      if (request.method() === "GET" && pathname.startsWith("/api/proxy/"))
        reads.push(pathname.slice("/api/proxy".length));
    });
    await record(page, "**/api/proxy/onboarding-items/o2/complete", [], {});
    await page.goto(`/workers/${WORKER.pid}`);
    await expect(page.getByText("Laptop issued")).toBeVisible();
    await page.waitForLoadState("networkidle");
    const again = page.waitForResponse(
      (r) => r.url().endsWith("/onboarding") && r.request().method() === "GET",
    );
    reads.length = 0;
    await page
      .getByRole("button", { name: "Mark Laptop issued as done" })
      .click();
    await again;
    await page.waitForLoadState("networkidle");
    expect(reads).toEqual([`/workers/${WORKER.pid}/onboarding`]);
  });

  test("a refused answer is shown beside the worker's facts", async ({
    page,
  }) => {
    await page.route(
      `**/api/proxy/me/wellbeing-acknowledgements?worker=${WORKER.pid}`,
      (route) =>
        route.fulfill({
          status: 422,
          json: { description: "already answered" },
        }),
    );
    await page.goto(`/workers/${WORKER.pid}`);
    await page
      .getByTestId("wellbeing-prompts")
      .getByRole("button", { name: "Done" })
      .click();
    // The catalogue's words, not the service's.
    await expect(page.getByTestId("action-error")).toContainText(
      "That was not accepted",
    );
    await expect(page.getByTestId("action-error")).not.toContainText(
      "already answered",
    );
  });

  test("asks for an adjustment only once all three answers are in, and decides one", async ({
    page,
  }) => {
    const writes: string[] = [];
    await record(
      page,
      `**/api/proxy/me/adjustment-requests?worker=${WORKER.pid}`,
      writes,
    );
    await record(
      page,
      "**/api/proxy/adjustment-requests/j1/status",
      writes,
      {},
    );
    await page.goto(`/workers/${WORKER.pid}`);
    const panel = page.getByTestId("adjustments");
    const ask = panel.getByRole("button", { name: "Ask for a change" });
    await expect(ask).toBeDisabled();
    await panel.getByLabel("What barrier do you face?").fill("Noise");
    await panel
      .getByLabel("How does it affect your work?")
      .fill("Cannot focus");
    await expect(ask).toBeDisabled();
    await panel.getByLabel("What change would reduce it?").fill("A quiet desk");
    await ask.click();
    await expect.poll(() => writes.length).toBe(1);
    expect(JSON.parse(writes[0]!.split(" ").slice(1).join(" "))).toEqual({
      category: "quieter_workspace",
      barrier: "Noise",
      impact: "Cannot focus",
      adjustment: "A quiet desk",
    });
    // Cancel sends nothing (WPM-R326).
    await panel.getByRole("button", { name: "Agree" }).click();
    await panel.getByLabel("Practical note (optional)").fill("Not yet");
    await panel.getByRole("button", { name: "Cancel", exact: true }).click();
    await expect(panel.getByTestId("adjustment-agree")).toHaveCount(0);
    expect(writes).toHaveLength(1);
    // Asked again, the abandoned note is gone.
    await panel.getByRole("button", { name: "Agree" }).click();
    const note = panel.getByLabel("Practical note (optional)");
    await expect(note).toHaveValue("");
    await note.fill("Agreed with the manager");
    await panel
      .getByTestId("adjustment-agree")
      .getByRole("button", { name: "Agree" })
      .click();
    await expect.poll(() => writes.length).toBe(2);
    expect(writes[1]).toContain('"to":"agreed"');
    expect(writes[1]).toContain("Agreed with the manager");
  });

  // WPM-R33, WPM-R326. A decision and a new request are independent drafts.
  test("a failed adjustment agreement keeps the note for the same request", async ({
    page,
  }) => {
    const decisions: unknown[] = [];
    const release = Promise.withResolvers<void>();
    await page.route(
      "**/api/proxy/adjustment-requests/j1/status",
      async (route) => {
        decisions.push(route.request().postDataJSON());
        if (decisions.length === 1)
          return route.fulfill({ status: 422, json: {} });
        await release.promise;
        return route.fulfill({ json: {} });
      },
    );
    await page.goto(`/workers/${WORKER.pid}`);
    const panel = page.getByTestId("adjustments");
    const agree = panel.getByRole("button", { name: "Agree" });
    await agree.click();
    const note = panel.getByLabel("Practical note (optional)");
    await note.fill("Near the window");
    await agree.click();
    await expect.poll(() => decisions.length).toBe(1);
    await expect(note).toHaveValue("Near the window");
    await expect(panel.getByRole("alert")).toContainText(
      "That was not accepted",
    );
    await note.fill("Desk 3");
    await agree.click();
    await expect.poll(() => decisions.length).toBe(2);
    await expect(note).toBeDisabled();
    await expect(agree).toBeDisabled();
    release.resolve();
    await expect(note).toHaveCount(0);
    await expect(panel.getByRole("alert")).toHaveCount(0);
    expect(decisions).toEqual([
      { to: "agreed", note: "Near the window" },
      { to: "agreed", note: "Desk 3" },
    ]);
  });

  test("a slow adjustment request preserves newer answers and retry only reads", async ({
    page,
  }) => {
    const release = Promise.withResolvers<void>();
    let writes = 0;
    await page.route(
      `**/api/proxy/me/adjustment-requests?worker=${WORKER.pid}`,
      async (route) => {
        writes++;
        if (writes === 1) return route.fulfill({ status: 500 });
        await release.promise;
        return route.fulfill({ json: { pid: "j2" } });
      },
    );
    await page.goto(`/workers/${WORKER.pid}`);
    const panel = page.getByTestId("adjustments");
    const ask = panel.getByRole("button", { name: "Ask for a change" });
    const change = panel.getByLabel("What change would reduce it?");
    await expect(panel).toContainText("Open-plan noise");
    await panel.getByLabel("What barrier do you face?").fill("Noise");
    await panel
      .getByLabel("How does it affect your work?")
      .fill("Cannot focus");
    await change.fill("Another desk");
    await ask.click();
    await expect.poll(() => writes).toBe(1);
    await expect(panel.getByRole("alert")).toBeVisible();
    await expect(change).toHaveValue("Another desk");
    await page.route(
      `${W}/adjustment-requests`,
      (route) => route.fulfill({ status: 500 }),
      { times: 1 },
    );
    await ask.click();
    await expect.poll(() => writes).toBe(2);
    await change.fill("Another office");
    await change.press("Enter");
    await expect(ask).toBeDisabled();
    await expect(panel.getByRole("button", { name: "Agree" })).toBeDisabled();
    release.resolve();
    const retry = page.getByTestId("adjustment-retry");
    await expect(retry).toBeEnabled();
    await expect(panel).not.toContainText("Open-plan noise");
    await expect(change).toHaveValue("Another office");
    await retry.click();
    await expect(panel).toContainText("Open-plan noise");
    await expect(change).toHaveValue("Another office");
    await expect(panel.getByRole("alert")).toHaveCount(0);
    expect(writes).toBe(2);
  });

  test("terminal adjustment decisions name the category, ask first and withhold private words", async ({
    page,
  }) => {
    const writes: string[] = [];
    await json(
      page,
      `${W}/adjustment-requests`,
      ["requested", "agreed"].map((status, i) => ({
        pid: "j" + i,
        category: "equipment",
        status,
        words_withheld: true,
        barrier: "Hidden barrier",
        adjustment: "Hidden suggestion",
        decision_note: "Hidden note",
      })),
    );
    await record(page, "**/api/proxy/adjustment-requests/*/status", writes, {});
    await page.goto(`/workers/${WORKER.pid}`);
    const panel = page.getByTestId("adjustments");
    const messages: string[] = [];
    page.on("dialog", async (dialog) => {
      messages.push(dialog.message());
      await (messages.length % 2 ? dialog.dismiss() : dialog.accept());
    });
    for (const [index, name] of ["Decline", "In place"].entries()) {
      const button = panel.getByRole("button", { name, exact: true });
      await button.click();
      expect(messages[index * 2]).toMatch(/equipment/i);
      expect(messages[index * 2]).not.toContain("Hidden");
      await expect(panel).not.toContainText("Hidden");
      expect(writes).toHaveLength(index);
      await button.click();
      await expect.poll(() => writes.length).toBe(index + 1);
    }
    expect(writes).toEqual([
      '/adjustment-requests/j0/status {"to":"declined"}',
      '/adjustment-requests/j1/status {"to":"in_place"}',
    ]);
  });

  for (const theme of ["light", "dark"] as const) {
    test(`a practical adjustment note stays with one request at phone width, ${theme}`, async ({
      page,
    }) => {
      await page.setViewportSize({ width: 390, height: 844 });
      await json(
        page,
        `${W}/adjustment-requests`,
        ["equipment", "other"].map((category, i) => ({
          pid: "j" + i,
          category,
          status: "requested",
          words_withheld: false,
          barrier: "Noise",
          adjustment: "A quiet desk",
        })),
      );
      await page.goto(`/workers/${WORKER.pid}`);
      await useTheme(page, theme);
      const panel = page.getByTestId("adjustments");
      const agree = panel.getByRole("button", { name: "Agree" });
      await agree.first().click();
      const note = panel.getByLabel("Practical note (optional)");
      await note.fill("Desk 4");
      await expect(agree.last()).toBeDisabled();
      await checkPhonePanel(page, "adjustments", theme);
      await panel.getByRole("button", { name: "Cancel", exact: true }).click();
      await agree.last().click();
      await expect(note).toHaveValue("");
    });
  }

  test("records an ergonomic assessment and completes an open one", async ({
    page,
  }) => {
    const writes: string[] = [];
    await record(page, `${W}/ergonomic-assessments`, writes);
    await record(
      page,
      "**/api/proxy/ergonomic-assessments/g1/complete",
      writes,
      {},
    );
    await page.goto(`/workers/${WORKER.pid}`);
    const panel = page.getByTestId("ergonomics");
    const create = panel.getByRole("button", { name: "New assessment" });
    await expect(create).toBeDisabled();
    await panel.getByLabel("Workstation").fill("Desk 9");
    await create.click();
    await expect.poll(() => writes.length).toBe(1);
    expect(writes[0]).toContain('"workstation":"Desk 9"');
    await expect(panel).toContainText("Desk 4");
    await panel.getByRole("button", { name: "Complete" }).click();
    await expect.poll(() => writes.length).toBe(2);
  });

  test("an ergonomic issue is sent only when it is saved (WPM-R326)", async ({
    page,
  }) => {
    const writes: string[] = [];
    await json(page, `${W}/ergonomic-assessments`, [
      {
        pid: "g3",
        workstation: "Desk 8",
        status: "open",
        assessed_on: null,
        open_issues: 0,
        items: [
          { pid: "i1", name: "Lamp", item_key: null, ok: null, note: null },
        ],
      },
    ]);
    await record(page, "**/api/proxy/ergonomic-items/**", writes, {});
    await page.goto(`/workers/${WORKER.pid}`);
    const panel = page.getByTestId("ergonomics");
    await panel.getByRole("button", { name: "Issue" }).click();
    await panel.getByRole("button", { name: "Cancel", exact: true }).click();
    await expect(panel.getByTestId("ergonomic-issue")).toHaveCount(0);
    expect(writes).toHaveLength(0);
    await panel.getByRole("button", { name: "Issue" }).click();
    await panel.getByLabel("Issue").fill("Glare");
    await panel.getByRole("button", { name: "Save" }).click();
    await expect.poll(() => writes.length).toBe(1);
    expect(writes[0]).toContain('"ok":false');
    expect(writes[0]).toContain("Glare");
  });

  test("shows a default checklist item in the reader's language and a custom one as typed (WPM-T386)", async ({
    page,
  }) => {
    const item = (pid: string, name: string, item_key: string | null) => ({
      pid,
      name,
      item_key,
      ok: null,
      note: null,
    });
    await json(page, `${W}/ergonomic-assessments`, [
      {
        pid: "g2",
        workstation: "Desk 7",
        status: "open",
        assessed_on: null,
        open_issues: 0,
        items: [
          item("i1", "Chair adjustable, with lower-back support", "chair"),
          item("i2", "Laptop stand present", null),
          item("i3", "Footrest available", "a_key_this_client_lacks"),
        ],
      },
    ]);
    await page.goto(`/de-001/workers/${WORKER.pid}`);
    const panel = page.getByTestId("ergonomics");
    await expect(panel).toContainText(
      "Stuhl verstellbar, mit Stütze für den unteren Rücken",
    );
    await expect(panel).not.toContainText("Chair adjustable");
    await expect(panel).toContainText("Laptop stand present");
    await expect(panel).toContainText("Footrest available");
    await expect(panel).not.toContainText("a_key_this_client_lacks");
  });

  test("starts a 360, opens it to nominate a rater, and moves it to collecting", async ({
    page,
  }) => {
    const writes: string[] = [];
    // A colleague to nominate: the person themself is not offered.
    await json(page, "**/api/proxy/workers?*", [
      WORKER,
      {
        ...WORKER,
        pid: "44444444-4444-4444-8444-444444444444",
        display_name: "Colleague One",
      },
    ]);
    await json(page, `${W}/appraisals`, [
      {
        pid: "a1",
        status: "draft",
        competencies: ["communication", "delivery"],
        shared_on: null,
        nominated: 0,
        responded: 0,
      },
    ]);
    await record(page, `${W}/appraisals`, writes);
    await record(page, "**/api/proxy/appraisals/a1/nominations", writes);
    await record(page, "**/api/proxy/appraisals/a1/status", writes, {});
    await json(page, "**/api/proxy/appraisals/a1", {
      pid: "a1",
      worker_pid: WORKER.pid,
      status: "draft",
      competencies: ["communication", "delivery"],
      shared_on: null,
      nominations: [],
    });
    await page.goto(`/workers/${WORKER.pid}`);
    const panel = page.getByTestId("appraisals");
    await panel.getByRole("button", { name: "New 360" }).click();
    await expect.poll(() => writes.length).toBe(1);
    expect(writes[0]).toContain(
      '"competencies":["communication","collaboration","delivery"]',
    );

    await panel
      .getByRole("button", { name: /communication · delivery/ })
      .click();
    const nominate = panel.getByRole("button", { name: "Nominate" });
    await expect(nominate).toBeDisabled();
    await panel
      .getByLabel("Colleague to nominate")
      .selectOption({ label: "Colleague One" });
    await panel
      .getByLabel("Relationship to the person")
      .selectOption("manager");
    await nominate.click();
    await expect.poll(() => writes.length).toBe(2);
    expect(writes[1]).toContain('"group":"manager"');

    await panel.getByRole("button", { name: "Start collecting" }).click();
    await expect.poll(() => writes.length).toBe(3);
    expect(writes[2]).toContain('"to":"collecting"');
  });

  test("a new 360 asks about the competencies the person names (WPM-T485)", async ({
    page,
  }) => {
    const writes: string[] = [];
    await json(page, `${W}/appraisals`, []);
    await record(page, `${W}/appraisals`, writes);
    await page.goto(`/workers/${WORKER.pid}#appraisals`);
    const panel = page.getByTestId("appraisals");
    await expect(page.locator("h2#appraisals")).toBeVisible();
    const field = panel.getByTestId("appraisal-competencies");
    await field.fill("listening, , planning ");
    await panel.getByTestId("appraisal-new").click();
    await expect.poll(() => writes.length).toBe(1);
    expect(writes[0]).toContain('"competencies":["listening","planning"]');
    await field.fill(" , ");
    await expect(panel.getByTestId("appraisal-new")).toBeDisabled();
  });

  test("an employee is not offered setting up a 360, which only HR may do (WPM-T814)", async ({
    page,
  }) => {
    await json(page, "**/api/proxy/workers/*/access", {
      write: false,
      manage: false,
    });
    const appraisal = {
      competencies: ["delivery"],
      nominated: 1,
      responded: 0,
    };
    await json(page, `${W}/appraisals`, [
      { ...appraisal, pid: "a1", status: "draft" },
      { ...appraisal, pid: "a2", status: "collecting" },
    ]);
    for (const [pid, status] of [
      ["a1", "draft"],
      ["a2", "collecting"],
    ])
      await json(page, `**/api/proxy/appraisals/${pid}`, {
        pid,
        status,
        competencies: ["delivery"],
        nominations: [
          {
            pid: "n1",
            rater_pid: "r1",
            display_name: "Rater One",
            group: "peer",
            responded: false,
          },
        ],
      });
    await page.goto(`/workers/${WORKER.pid}#appraisals`);
    const panel = page.getByTestId("appraisals");
    const rows = panel.getByRole("button");
    // Only the two appraisals themselves, which open to show who was asked.
    await expect(rows).toHaveCount(2);
    for (const i of [0, 1]) {
      await rows.nth(i).click();
      await expect(panel).toContainText("Rater One");
      await expect(rows).toHaveCount(2);
      await expect(panel.getByRole("combobox")).toHaveCount(0);
      await expect(panel.getByRole("textbox")).toHaveCount(0);
    }
  });

  test("answers a request to rate someone else", async ({ page }) => {
    const writes: string[] = [];
    await record(
      page,
      `**/api/proxy/me/appraisals/a9/responses?worker=${WORKER.pid}`,
      writes,
      {},
    );
    await page.goto(`/workers/${WORKER.pid}`);
    const requests = page.getByTestId("appraisal-requests");
    await requests.getByRole("button", { name: "Respond" }).click();
    await requests.getByLabel("Comment (optional)").fill("Clear and kind");
    // No score is filled in for the rater, and nothing is sent until each is given.
    await expect(requests.getByLabel("communication")).toHaveValue("");
    await expect(
      requests.getByRole("button", { name: "Respond" }),
    ).toBeDisabled();
    await requests.getByLabel("communication").selectOption("4");
    await requests.getByRole("button", { name: "Respond" }).click();
    await expect.poll(() => writes.length).toBe(1);
    expect(writes[0]).toContain('"comment":"Clear and kind"');
    expect(writes[0]).toContain('"communication":4');
  });
});

// Writes that no other spec makes (WPM-T803): what each sends, that what was typed is kept when the service refuses it, and that what cannot be
// undone is asked about first. The API is stubbed per test; an unstubbed /api/proxy call 404s loudly.

import { expect, test, type Page } from "@playwright/test";
import { MASKED_WORKER, WORKER, stubSignedIn } from "./support";
import { base, json, stubWorkerPage } from "./fixtures";

const refused = {
  status: 422,
  json: { error: "validation", description: "Refused." },
};

/** Answer writes under a pattern and keep them as "METHOD path body". `answer` may refuse. */
async function writes(
  page: Page,
  pattern: string | RegExp,
  answer: () => { status?: number; json: unknown } = () => ({
    json: { pid: "new" },
  }),
) {
  const sent: string[] = [];
  await page.route(pattern, (route) => {
    const request = route.request();
    if (request.method() === "GET") return route.fallback();
    const { pathname, search } = new URL(request.url());
    sent.push(
      `${request.method()} ${pathname.split("/proxy")[1]}${search} ${request.postData() ?? ""}`.trim(),
    );
    return route.fulfill(answer());
  });
  return sent;
}

test.describe("Health entitlements", () => {
  const rule = {
    pid: "w1",
    name: "Eye test",
    kind: "health",
    benefit_plan_pid: null,
    description: "One a year.",
    info_url: null,
    min_age: 40,
    max_age: null,
    departments: [],
    job_titles: ["Driver"],
    doses: 1,
    active_from: null,
    active_until: null,
  };

  test("are added with every field, kept when refused, and closed only after a confirmation", async ({
    page,
  }) => {
    await stubSignedIn(page);
    await json(page, "**/api/proxy/wellbeing-entitlements", [rule]);
    await json(page, "**/api/proxy/wellbeing/uptake", {
      as_of: "2026-12-24T00:00:00Z",
      derivation: "",
      entitlements: [],
    });
    await json(page, "**/api/proxy/pulse-surveys**", []);
    let refuse = true;
    const sent = await writes(
      page,
      "**/api/proxy/wellbeing-entitlements**",
      () => (refuse ? refused : { json: { pid: "w2" } }),
    );
    await page.goto("/wellbeing");
    await expect(page.getByTestId("wellbeing-rules")).toContainText(
      "40–∞ · Driver",
    );

    const form = page.getByTestId("wellbeing-form");
    const type = (label: string, text: string) =>
      form.getByLabel(label, { exact: true }).fill(text);
    await type("Name", "Flu vaccination");
    await form.getByRole("combobox").selectOption("benefit");
    await form.getByLabel(/^Description/).fill("At the clinic");
    await form.getByLabel(/^Departments/).fill("nursing、 pharmacy, ,");
    await form.getByLabel(/^Doses/).fill("2");
    await form.getByRole("button", { name: "Add" }).click();
    await expect(form.getByTestId("action-error")).toBeVisible();
    await expect(form.getByLabel(/^Doses/)).toHaveValue("2");
    refuse = false;
    await form.getByRole("button", { name: "Add" }).click();
    await expect(form.getByLabel("Name", { exact: true })).toHaveValue("");
    await expect(form.getByLabel(/^Doses/)).toHaveValue("1");
    expect(sent).toHaveLength(2);
    expect(
      JSON.parse(sent[1]?.split("wellbeing-entitlements ")[1] ?? "{}"),
    ).toEqual({
      name: "Flu vaccination",
      kind: "benefit",
      description: "At the clinic",
      info_url: null,
      min_age: null,
      max_age: null,
      departments: ["nursing", "pharmacy"],
      doses: 2,
    });

    const close = page.getByRole("button", { name: "Close Eye test" });
    page.once("dialog", (dialog) => void dialog.dismiss());
    await close.click();
    expect(sent).toHaveLength(2);
    page.once("dialog", (dialog) => {
      expect(dialog.message()).toContain("Eye test");
      void dialog.accept();
    });
    await close.click();
    await expect.poll(() => sent[2]).toBe("DELETE /wellbeing-entitlements/w1");
  });
});

test.describe("A leaver's checklist", () => {
  const MOVEMENT = "bbbbbbbb-0000-4000-8000-00000000b002";
  const item = (pid: string, title: string, state: string) => ({
    pid,
    position: 0,
    title,
    category: "admin",
    due_on: "2026-12-30",
    assignee_pid: null,
    assignee_name: null,
    done_on: null,
    done_by: null,
    skipped_reason: null,
    state,
  });

  test("skips with that item's own reason, adds an item, hands one thing over, and is cancelled only when confirmed", async ({
    page,
  }) => {
    await stubSignedIn(page);
    await json(page, `**/api/proxy/movements/${MOVEMENT}`, {
      pid: MOVEMENT,
      kind: "leaver",
      worker_pid: WORKER.pid,
      worker_name: WORKER.display_name,
      department: "engineering",
      job_title: "Engineer",
      organization_ref: WORKER.organization_ref,
      effective_on: "2027-01-31",
      reason: "end_of_contract",
      status: "open",
      notes: null,
      completed_at: null,
      progress: { closed: 0, total: 2, overdue: 0 },
      items: [
        item("i1", "Return the badge", "due_today"),
        item("i2", "Exit interview", "upcoming"),
      ],
    });
    await json(page, `**/api/proxy/movements/${MOVEMENT}/handover`, {
      last_day: "2027-01-31",
      remaining: 1,
      counts: {},
      items: [
        {
          kind: "mentorship",
          subject_pid: "m1",
          label: "Mentors Sam",
          can_reassign: true,
          needs_new_holder: false,
        },
      ],
    });
    await json(page, `**/api/proxy/movements/${MOVEMENT}/handover/actions`, [
      {
        kind: "access",
        subject_pid: "a1",
        label: "organization:x",
        action: "revoked",
        to_worker_pid: null,
        to_worker_name: null,
        note: null,
        performed_by: null,
        performed_at: "2026-12-23T09:00:00Z",
      },
    ]);
    const sent = await writes(
      page,
      /\/api\/proxy\/(movements|movement-items)\//,
      () => ({ json: {} }),
    );
    // In German, a code left untranslated would show.
    await page.goto(`/de-001/movements/${MOVEMENT}`);
    await expect(page.locator("main")).toContainText("Vertragsende");
    await expect(page.locator("main")).not.toContainText("end_of_contract");
    await expect(page.getByTestId("handover-trail")).toContainText("entzogen");

    // The locale chosen above is remembered, so English is named.
    await page.goto(`/en-001/movements/${MOVEMENT}`);
    const row = (title: string) =>
      page.getByTestId("movement-items").getByRole("row", { name: title });
    await expect(row("Return the badge")).toContainText("Due today");
    await row("Return the badge").getByRole("button", { name: "Skip" }).click();
    await page.getByTestId("skip-reason").fill("Badge lost");
    // Another item: the first one's reason is not offered for it.
    await row("Exit interview").getByRole("button", { name: "Skip" }).click();
    await expect(page.getByTestId("skip-reason")).toHaveValue("");
    await page.getByTestId("skip-reason").fill("Declined");
    await row("Exit interview").getByRole("button", { name: "Skip" }).click();
    await expect
      .poll(() => sent)
      .toEqual(['POST /movement-items/i2/skip {"reason":"Declined"}']);
    await expect(page.getByTestId("skip-reason")).toHaveCount(0);

    const add = page
      .locator("form")
      .filter({ has: page.getByRole("button", { name: "Add an item" }) });
    await add.locator("input").first().fill("  Forward the post ");
    await add.locator("input[type=date]").fill("2027-01-15");
    await add.getByRole("button").click();
    await expect
      .poll(() => sent[1])
      .toContain('{"title":"Forward the post","due_on":"2027-01-15"}');
    await expect(add.locator("input").first()).toHaveValue("");

    const held = page.getByTestId("held-items");
    await expect(held.getByRole("button", { name: "Reassign" })).toBeDisabled();
    await held.getByRole("combobox").selectOption(MASKED_WORKER.pid);
    await held.getByRole("button", { name: "Reassign" }).click();
    await expect
      .poll(() => sent[2])
      .toContain(`"subject_pid":"m1","to_worker_pid":"${MASKED_WORKER.pid}"`);
    await held.getByRole("button", { name: "Close" }).click();
    await expect.poll(() => sent[3]).toContain('"subject_pid":"m1"');
    expect(sent[3]).not.toContain("to_worker_pid");

    page.once("dialog", (dialog) => void dialog.dismiss());
    await page.getByTestId("movement-cancel").click();
    expect(sent).toHaveLength(4);
    page.once("dialog", (dialog) => void dialog.accept());
    await page.getByTestId("movement-cancel").click();
    await expect.poll(() => sent[4]).toBe(`POST /movements/${MOVEMENT}/cancel`);
  });

  test("a leaver's record is started from the list, and a refusal keeps the form", async ({
    page,
  }) => {
    await stubSignedIn(page);
    await json(page, "**/api/proxy/movements?limit=500", []);
    let refuse = true;
    const sent = await writes(
      page,
      `**/api/proxy/workers/${WORKER.pid}/movements`,
      () => (refuse ? refused : { json: { pid: MOVEMENT } }),
    );
    await page.goto("/movements");
    await page.locator("summary", { hasText: /start/i }).click();
    await page.getByTestId("movement-person").selectOption(WORKER.pid);
    await page.getByTestId("movement-date").fill("2027-01-31");
    await page.getByTestId("movement-reason").selectOption("retirement");
    await page.getByTestId("movement-start").click();
    await expect(page.getByTestId("error")).toBeVisible();
    await expect(page.getByTestId("movement-date")).toHaveValue("2027-01-31");
    refuse = false;
    await page.getByTestId("movement-start").click();
    await expect(page).toHaveURL(new RegExp(`/movements/${MOVEMENT}$`));
    expect(sent[1]).toContain(
      '{"kind":"leaver","effective_on":"2027-01-31","reason":"retirement"}',
    );
  });
});

test.describe("A worker's record", () => {
  const W = `**/api/proxy/workers/${WORKER.pid}`;

  test("somebody starting is made active, and a refusal is said", async ({
    page,
  }) => {
    await base(page);
    await stubWorkerPage(page);
    let status = "onboarding";
    await page.route(W, (route) =>
      route.fulfill({ json: { ...WORKER, location: null, status } }),
    );
    let refuse = true;
    const sent = await writes(page, `${W}/status`, () => {
      if (refuse) return refused;
      status = "active";
      return { json: { ...WORKER, status } };
    });
    await page.goto(`/workers/${WORKER.pid}`);
    const activate = page.getByRole("button", { name: /active/i });
    await activate.click();
    await expect(page.getByTestId("action-error")).toBeVisible();
    refuse = false;
    await activate.click();
    await expect(activate).toHaveCount(0);
    expect(sent).toEqual([
      `POST /workers/${WORKER.pid}/status {"to":"active"}`,
      `POST /workers/${WORKER.pid}/status {"to":"active"}`,
    ]);
  });

  test("somebody who has left is erased only after a confirmation; a notification is marked read", async ({
    page,
  }) => {
    await base(page);
    await stubWorkerPage(page);
    await json(page, W, {
      ...WORKER,
      location: null,
      status: "terminated",
      terminated_on: "2026-11-30",
    });
    const sent = await writes(
      page,
      /\/api\/proxy\/(workers\/[^/]+\/erase|notifications\/n1\/read)$/,
      () => ({ json: {} }),
    );
    await page.goto(`/workers/${WORKER.pid}`);
    await page.getByTestId("notifications").getByRole("button").click();
    await expect.poll(() => sent).toEqual(["POST /notifications/n1/read"]);
    page.once("dialog", (dialog) => void dialog.dismiss());
    await page.getByTestId("erase").click();
    expect(sent).toHaveLength(1);
    page.once("dialog", (dialog) => void dialog.accept());
    await page.getByTestId("erase").click();
    await expect(page).toHaveURL(/\/workers$/);
    expect(sent[1]).toBe(`POST /workers/${WORKER.pid}/erase`);
  });

  test("HR answers a 360 for a rater, whose scores are not left for the next, and a shared one withholds a small group", async ({
    page,
  }) => {
    await base(page);
    await stubWorkerPage(page);
    const summary = {
      competencies: ["delivery"],
      shared_on: null,
      nominated: 2,
      responded: 0,
    };
    await json(page, `${W}/appraisals`, [
      { ...summary, pid: "a1", status: "collecting" },
      { ...summary, pid: "a2", status: "shared", shared_on: "2026-12-01" },
    ]);
    const rater = (n: number, responded: boolean) => ({
      pid: `n${n}`,
      rater_pid: `r${n}`,
      display_name: `Rater ${n}`,
      group: "peer",
      responded,
    });
    const appraisal = {
      worker_pid: WORKER.pid,
      competencies: ["delivery"],
      shared_on: null,
    };
    await json(page, "**/api/proxy/appraisals/a1", {
      ...appraisal,
      pid: "a1",
      status: "collecting",
      nominations: [rater(1, false), rater(2, false), rater(3, true)],
    });
    await json(page, "**/api/proxy/appraisals/a2", {
      ...appraisal,
      pid: "a2",
      status: "shared",
      nominations: [],
    });
    await json(page, "**/api/proxy/appraisals/a2/report", {
      appraisal: { ...appraisal, pid: "a2" },
      derivation: "Means by group.",
      groups: [
        {
          group: "peer",
          withheld: false,
          competencies: { delivery: { mean: 4.25, count: 4 } },
          comments: ["Clear"],
        },
        { group: "report", withheld: true },
      ],
    });
    const sent = await writes(
      page,
      "**/api/proxy/appraisals/a1/responses",
      () => ({ json: { submitted: true } }),
    );
    await page.goto(`/workers/${WORKER.pid}#appraisals`);
    const panel = page.getByTestId("appraisals");
    await panel.getByRole("button", { name: /collecting/ }).click();
    const who = panel.getByLabel("Respond as");
    // Rater 3 has answered, so only two are offered beside the blank.
    await expect(who.locator("option")).toHaveCount(3);
    await who.selectOption("r1");
    await panel.getByLabel("delivery").selectOption("4");
    await panel.getByLabel("Comment (optional)").fill("Kind");
    await who.selectOption("r2");
    await expect(panel.getByLabel("delivery")).toHaveValue("");
    await expect(panel.getByLabel("Comment (optional)")).toHaveValue("");
    await expect(panel.getByRole("button", { name: "Respond" })).toBeDisabled();
    await panel.getByLabel("delivery").selectOption("5");
    await panel.getByRole("button", { name: "Respond" }).click();
    await expect
      .poll(() => sent)
      .toEqual([
        'POST /appraisals/a1/responses {"rater_pid":"r2","scores":{"delivery":5}}',
      ]);

    await panel.getByRole("button", { name: /shared/ }).click();
    await expect(panel).toContainText("(n=4)");
    await expect(panel).toContainText("“Clear”");
    await expect(panel).toContainText("Withheld below 3 responses");
  });
});

test.describe("Another person's record in the same place", () => {
  test("leaves neither the first one's name and pay nor what was typed for them", async ({
    page,
  }) => {
    const other = "99999999-9999-4999-8999-999999999999";
    await base(page);
    await stubWorkerPage(page);
    await json(page, `**/api/proxy/workers/${WORKER.pid}/dotted-line`, {
      dotted_line_managers: [],
      dotted_line_reports: [],
    });
    let answer = () => {};
    const held = new Promise<void>((resolve) => (answer = resolve));
    await page.route(`**/api/proxy/workers/${other}`, async (route) => {
      await held;
      await route.fulfill({
        json: {
          ...WORKER,
          pid: other,
          display_name: "Another Person",
          location: null,
        },
      });
    });
    await page.goto(`/workers/${WORKER.pid}`);
    await expect(page.getByRole("heading", { level: 1 })).toContainText(
      WORKER.display_name,
    );
    const note = page.getByTestId("dotted-new").getByRole("textbox");
    await note.fill("About the first person");
    // A link on the page, followed by the app itself: the page is the same, and the person is not.
    await page.evaluate((href) => {
      const link = document.createElement("a");
      link.href = href;
      document.querySelector("main")!.append(link);
      link.click();
    }, `/en-001/workers/${other}`);
    await expect(page).toHaveURL(new RegExp(other));
    await expect(page.locator("main")).not.toContainText(WORKER.display_name);
    await expect(page.getByTestId("dotted-new")).toHaveCount(0);
    answer();
    await expect(page.getByRole("heading", { level: 1 })).toContainText(
      "Another Person",
    );
    await expect(note).toHaveValue("");
  });

  test("on the person's own page, another of their records starts every panel again", async ({
    page,
  }) => {
    const second = "77777777-7777-4777-8777-777777777777";
    await base(page);
    await stubWorkerPage(page);
    const mine = (
      pid: string,
      organization_ref: string,
      worker_pid: string,
    ) => ({
      pid,
      person_ref: WORKER.person_ref,
      organization_ref,
      worker_pid,
      employed: true,
      role: "member",
      starts_on: "2026-01-05",
      ends_on: null,
    });
    await json(page, "**/api/proxy/me/organizations", [
      mine("m1", "first", WORKER.pid),
      mine("m2", "second", second),
    ]);
    await json(page, "**/api/proxy/frameworks", []);
    await json(page, /\/api\/proxy\/workers\/[^/]+\/dotted-line$/, {
      dotted_line_managers: [],
      dotted_line_reports: [],
    });
    await page.goto("/me");
    const note = page.getByTestId("dotted-new").getByRole("textbox");
    await note.fill("About the first job");
    await page.getByTestId("record-choice").selectOption(second);
    await expect(note).toHaveValue("");
  });
});

test.describe("The skills catalogue", () => {
  test("links a skill to ESCO, and one already linked is not offered", async ({
    page,
  }) => {
    await stubSignedIn(page);
    const skill = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
    await json(page, "**/api/proxy/skills", [
      { pid: skill, name: "Rust", category: "technical", external_refs: [] },
    ]);
    await json(page, "**/api/proxy/skill-mappings", { note: "", mappings: [] });
    await json(page, "**/api/proxy/skills/category-suggestions", {
      derivation: "",
      suggestions: [],
      unsuggested: 0,
    });
    await page.route("**/api/proxy/esco/skills**", (route) =>
      route.fulfill({
        json: [
          {
            uri: "http://data.europa.eu/esco/skill/1",
            label: "use Rust",
            catalogue_skill_pid: null,
          },
          {
            uri: "http://data.europa.eu/esco/skill/2",
            label: "rust proofing",
            catalogue_skill_pid: "x",
          },
        ],
      }),
    );
    let refuse = false;
    const sent = await writes(
      page,
      new RegExp(`/api/proxy/skills/${skill}`),
      () => (refuse ? refused : { json: {} }),
    );
    await page.goto("/skills");
    const row = page
      .getByTestId("skill-table")
      .getByRole("row", { name: /Rust/ });
    await row.getByRole("button", { name: "Link ESCO" }).click();
    await page.getByLabel("Search ESCO for Rust").press("Enter");
    await expect(row.locator("li")).toHaveCount(2);
    await expect(row.locator("li").nth(1).getByRole("button")).toHaveCount(0);
    await row.locator("li").first().getByRole("button").click();
    await expect
      .poll(() => sent)
      .toEqual([
        `POST /skills/${skill}/refs {"framework_slug":"esco","ref":"http://data.europa.eu/esco/skill/1","label":"use Rust"}`,
      ]);
    await expect(row.locator("li")).toHaveCount(0);

    // A skill in use is not deleted, and the page says so and keeps it.
    refuse = true;
    page.once("dialog", (dialog) => void dialog.accept());
    await row.getByRole("button", { name: "Delete" }).click();
    await expect(page.getByRole("alert")).toBeVisible();
    await expect(row).toBeVisible();
  });
});

test.describe("Continuing professional development", () => {
  test("a requirement is defined, an amount that cannot be read is named, and an entry is verified", async ({
    page,
  }) => {
    await stubSignedIn(page);
    await json(page, "**/api/proxy/skills", []);
    await json(page, "**/api/proxy/cpd/overview", {
      derivation: "",
      headcount: 0,
      requirements: [],
      registrations: { expiring: 0, expired: 0 },
    });
    await json(page, "**/api/proxy/cpd-requirements", []);
    await json(page, /\/api\/proxy\/workers\/[^/]+\/cpd-progress/, {
      derivation: "",
      requirements: [],
      registrations: [],
    });
    await json(page, /\/api\/proxy\/workers\/[^/]+\/cpd-entries/, [
      {
        pid: "c1",
        entry_date: "2026-12-01",
        activity: "Study day",
        category: "structured",
        unit: "hours",
        amount: 6,
        evidence_url: null,
        verified_on: null,
        skill_pid: null,
      },
    ]);
    const sent = await writes(
      page,
      /\/api\/proxy\/(cpd-requirements|cpd-entries\/c1\/verify)$/,
    );
    await page.goto("/cpd");
    await page.getByTestId("cpd-req-name").fill("Annual hours");
    const amount = page.getByTestId("cpd-required");
    const form = page
      .locator("form")
      .filter({ has: page.getByTestId("cpd-req-name") });
    await form.locator("input[type=date]").first().fill("2027-01-01");
    await form.locator("input[type=date]").nth(1).fill("2027-12-31");
    await amount.fill("thirty");
    await page.getByTestId("cpd-req-add").click();
    await expect(page.getByRole("alert")).toContainText("Required");
    expect(sent).toEqual([]);
    await amount.fill("37.5");
    await page.getByTestId("cpd-req-add").click();
    await expect(page.getByTestId("cpd-req-name")).toHaveValue("");
    expect(sent[0]).toContain(
      '"required":37.5,"period_start":"2027-01-01","period_end":"2027-12-31"',
    );

    await page.getByTestId("cpd-worker").selectOption(WORKER.pid);
    await page.getByRole("button", { name: "Verify" }).click();
    await expect.poll(() => sent[1]).toBe("POST /cpd-entries/c1/verify");
  });
});

test.describe("Bargaining", () => {
  test("a recognised body is added, and another organization's are not left under a name that cannot be read", async ({
    page,
  }) => {
    await stubSignedIn(page);
    await page.route("**/api/proxy/recognised-bodies?*", (route) =>
      new URL(route.request().url()).searchParams.get("organization") ===
      WORKER.organization_ref
        ? route.fulfill({
            json: {
              bodies: [
                {
                  pid: "b1",
                  organization_ref: WORKER.organization_ref,
                  name: "Care Union",
                  kind: "union",
                  basis: "voluntary_agreement",
                  recognised_on: "2020-03-01",
                  contact_role: "HR lead",
                  units: 0,
                },
              ],
            },
          })
        : route.fulfill({ status: 500, json: { error: "internal" } }),
    );
    const sent = await writes(page, "**/api/proxy/recognised-bodies");
    await page.goto("/bargaining");
    await expect(page.getByTestId("bg-bodies")).toContainText("Care Union");
    const form = page
      .locator("form")
      .filter({ has: page.locator("input[type=date]") })
      .last();
    await form.locator("input:not([type=date])").first().fill("Site Union");
    await form.locator("input[type=date]").fill("2026-05-01");
    await form.locator("input:not([type=date])").last().fill("Site lead");
    await form.getByRole("button").click();
    await expect.poll(() => sent.length).toBe(1);
    expect(sent[0]).toContain('"name":"Site Union"');
    expect(sent[0]).toContain(
      '"recognised_on":"2026-05-01","contact_role":"Site lead"',
    );

    await page.getByTestId("bg-organization").selectOption({ index: 1 });
    await expect(page.getByTestId("error")).toBeVisible();
    await expect(page.getByText("Care Union")).toHaveCount(0);
  });
});

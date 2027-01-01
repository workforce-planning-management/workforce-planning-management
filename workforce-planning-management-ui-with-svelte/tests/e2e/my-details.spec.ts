// "My details" (WPM-R124–R130, WPM-T215): contact details, time off and a leave request, flexible working, a
// resignation, equality monitoring and workplace health requirements on one screen. The API is stubbed per test;
// the spec checks what the page sends and what it refuses to show. `MY_DETAILS_SHOTS=<dir>` also writes screenshots.

import { useTheme, checkPhonePanel } from "./support";
import { expect, test, type Page } from "@playwright/test";

async function signIn(page: Page) {
  await page.context().addCookies([
    {
      name: "__Host-mxi_session",
      value: "my-details-spec-session",
      domain: "localhost",
      path: "/",
      httpOnly: true,
      secure: true,
      sameSite: "Lax",
    },
  ]);
}

type Sent = { method: string; url: string; body: unknown };

async function stub(
  page: Page,
  options: { equality?: boolean; health?: boolean; resignation?: unknown } = {},
) {
  const sent: Sent[] = [];
  let contact: Record<string, unknown> | null = null;
  let leave = [
    {
      pid: "l1",
      kind: "annual",
      start_on: "2999-01-10",
      end_on: "2999-01-12",
      days: 3,
      status: "requested",
      reason: null,
    },
    {
      pid: "l2",
      kind: "sick",
      start_on: "2026-02-02",
      end_on: "2026-02-03",
      days: 2,
      status: "approved",
      reason: null,
    },
  ];
  let flexible = [
    {
      pid: "f1",
      kind: "hours",
      requested_on: "2026-10-01",
      proposed_start: "2026-12-01",
      proposed_fte_percent: 80,
      status: "counter_proposed",
      decide_by: "2026-10-29",
      overdue: false,
      decided_on: null,
      decision_reason: null,
      decision_note: null,
      counter_note: "Four days a week from January",
      counter_fte_percent: 80,
      trial_until: null,
      can_appeal: false,
      hr_to_apply_fte_percent: null,
    },
    {
      pid: "f2",
      kind: "place_of_work",
      requested_on: "2026-08-01",
      proposed_start: "2026-09-01",
      proposed_fte_percent: null,
      status: "refused",
      decide_by: "2026-09-26",
      overdue: false,
      decided_on: "2026-09-20",
      decision_reason: "other",
      decision_note: null,
      counter_note: null,
      counter_fte_percent: null,
      trial_until: null,
      can_appeal: true,
      hr_to_apply_fte_percent: null,
    },
  ];
  let resignation: unknown = options.resignation ?? null;
  let declarations: Record<string, string> = {
    disability: "prefer_not_to_say",
  };
  const record = (route: import("@playwright/test").Route) => {
    const request = route.request();
    sent.push({
      method: request.method(),
      url: new URL(request.url()).pathname.replace("/api/proxy", ""),
      body: request.method() === "GET" ? null : request.postDataJSON(),
    });
  };
  await page.route("**/api/proxy/**", (route) =>
    route.fulfill({
      status: 404,
      body: JSON.stringify({
        description: "unstubbed: " + route.request().url(),
      }),
    }),
  );
  await page.route("**/api/proxy/me/organizations", (route) =>
    route.fulfill({
      json: [
        {
          pid: "m1",
          organization_ref: "organization:acme",
          worker_pid: "w1",
          employed: true,
        },
      ],
    }),
  );
  await page.route("**/api/proxy/me/organizations/scope", (route) =>
    route.fulfill({ json: ["organization:acme"] }),
  );
  await page.route("**/api/proxy/me/emergency-contacts?worker=w1", (route) =>
    route.fulfill({ json: [] }),
  );
  await page.route("**/api/proxy/me/countries?worker=w1", (route) =>
    route.fulfill({
      json: { deployer_codes: [{ code: "XK", name: "Kosovo" }] },
    }),
  );
  await page.route("**/api/proxy/me/contact-details?worker=w1", (route) => {
    record(route);
    const method = route.request().method();
    if (method === "PUT")
      contact = { ...route.request().postDataJSON(), on_behalf: false };
    if (method === "DELETE") {
      contact = null;
      return route.fulfill({ status: 204, body: "" });
    }
    return route.fulfill({ json: { contact_details: contact } });
  });
  await page.route("**/api/proxy/me/time-off?worker=w1", (route) =>
    route.fulfill({
      json: {
        as_of: "2026-10-21",
        year: 2026,
        balances: [
          {
            kind: "annual",
            year: 2026,
            entitled: 25,
            used: 8,
            taken: 8,
            booked: 3,
            requested: 3,
            remaining: 17,
          },
        ],
        requests: leave,
        history: [
          { year: 2025, absences: [{ kind: "sick", absences: 2, days: 4 }] },
        ],
      },
    }),
  );
  await page.route("**/api/proxy/me/leave-requests?worker=w1", (route) => {
    record(route);
    return route.fulfill({ json: { pid: "l3" } });
  });
  await page.route(
    "**/api/proxy/me/leave-requests/l1/cancel?worker=w1",
    (route) => {
      record(route);
      leave = leave.filter((r) => r.pid !== "l1");
      return route.fulfill({ json: {} });
    },
  );
  await page.route("**/api/proxy/me/flexible-working?worker=w1", (route) => {
    if (route.request().method() === "POST") {
      record(route);
      return route.fulfill({ json: { pid: "f3" } });
    }
    return route.fulfill({ json: flexible });
  });
  await page.route(
    "**/api/proxy/me/flexible-working/*/*?worker=w1",
    (route) => {
      record(route);
      flexible = flexible.filter(
        (r) => !route.request().url().includes(`/${r.pid}/`),
      );
      return route.fulfill({ json: {} });
    },
  );
  await page.route("**/api/proxy/me/resignation?worker=w1", (route) => {
    if (route.request().method() === "POST") {
      record(route);
      resignation = {
        pid: "r1",
        status: "logged",
        logged_on: "2026-10-21",
        proposed_last_day: "2026-12-31",
        agreed_last_day: null,
        reason: "new_role",
        notice_calendar_days: 30,
      };
      return route.fulfill({ json: resignation as object });
    }
    return route.fulfill({ json: { resignation } });
  });
  await page.route(
    "**/api/proxy/me/resignation/withdraw?worker=w1",
    (route) => {
      record(route);
      resignation = null;
      return route.fulfill({ json: {} });
    },
  );
  await page.route("**/api/proxy/me/equality-monitoring**", (route) => {
    const request = route.request();
    if (request.method() === "GET") {
      return route.fulfill({
        json: options.equality
          ? {
              enabled: true,
              lawful_basis: "legitimate interests",
              small_group_floor: 10,
              categories: {
                disability: ["yes", "no", "prefer_not_to_say"],
                age_band: [
                  "under_30",
                  "30_to_49",
                  "50_plus",
                  "prefer_not_to_say",
                ],
              },
              declarations,
              notice: "This is voluntary. Only you can see your answers.",
            }
          : { enabled: false },
      });
    }
    record(route);
    if (request.method() === "PUT")
      declarations = {
        ...declarations,
        ...request.postDataJSON().declarations,
      };
    else if (new URL(request.url()).pathname.endsWith("/disability"))
      delete declarations.disability;
    else declarations = {};
    return route.fulfill({ json: {} });
  });
  await page.route("**/api/proxy/me/health-requirements?worker=w1", (route) =>
    route.fulfill({
      json: options.health
        ? {
            enabled: true,
            requirements: [
              {
                requirement: {
                  pid: "h1",
                  name: "Tetanus",
                  description: "Booster every ten years",
                },
                standing: "due_soon",
                cleared: true,
                recorded_on: "2016-11-01",
                next_due: "2026-11-01",
                reminder: true,
              },
              {
                requirement: {
                  pid: "h2",
                  name: "Hepatitis B",
                  description: null,
                },
                standing: "not_recorded",
                cleared: false,
                recorded_on: null,
                next_due: null,
                reminder: false,
              },
            ],
            notice: "Only occupational health records these.",
          }
        : { enabled: false },
    }),
  );
  return sent;
}

test("a failed read of contact details offers no form, so nothing can be wiped (WPM-R326)", async ({
  page,
}) => {
  await signIn(page);
  const sent = await stub(page);
  let fail = true;
  await page.route("**/api/proxy/me/contact-details?worker=w1", (route) => {
    if (route.request().method() !== "GET") return route.fallback();
    if (fail) return route.fulfill({ status: 500, json: {} });
    return route.fulfill({
      json: { contact_details: { city: "Leeds", on_behalf: false } },
    });
  });
  await page.goto("/en-001/me/details");
  await expect(page.getByTestId("contact-error")).toBeVisible();
  await expect(page.getByTestId("contact-save")).toHaveCount(0);
  fail = false;
  await page.getByTestId("contact-retry").click();
  await expect(page.getByTestId("contact-city")).toHaveValue("Leeds");
  await expect(page.getByTestId("contact-error")).toHaveCount(0);
  await expect(page.getByTestId("contact-save")).toBeVisible();
  expect(sent.filter((s) => s.method === "PUT")).toHaveLength(0);
});

test("someone with two records chooses which one the page is about (WPM-T814)", async ({
  page,
}) => {
  await signIn(page);
  await stub(page);
  await page.route("**/api/proxy/me/organizations", (route) =>
    route.fulfill({
      json: ["w1", "w2"].map((worker_pid, i) => ({
        pid: `m${i}`,
        organization_ref: `organization:${worker_pid}`,
        worker_pid,
        employed: true,
      })),
    }),
  );
  const second: string[] = [];
  await page.route("**/api/proxy/me/**", (route) => {
    const url = new URL(route.request().url());
    if (url.searchParams.get("worker") !== "w2") return route.fallback();
    const name = url.pathname.split("/me/")[1] ?? "";
    second.push(`${route.request().method()} ${name}`);
    if (name === "contact-details")
      return route.fulfill({
        json: { contact_details: { city: "Cardiff", on_behalf: false } },
      });
    url.searchParams.set("worker", "w1");
    return route.fallback({ url: url.toString() });
  });
  await page.goto("/en-001/me/details");
  const choice = page.getByTestId("record-choice");
  await expect(choice).toHaveValue("w1");
  await expect(page.getByTestId("contact-city")).toHaveValue("");
  await page.getByTestId("contact-city").fill("typed for the first");
  expect(second).toEqual([]);

  await choice.selectOption("w2");
  // What was typed for one record is not carried to the other.
  await expect(page.getByTestId("contact-city")).toHaveValue("Cardiff");
  await page.getByTestId("contact-save").click();
  await expect.poll(() => second).toContain("PUT contact-details");
  for (const read of [
    "countries",
    "emergency-contacts",
    "time-off",
    "flexible-working",
    "resignation",
    "equality-monitoring",
    "health-requirements",
  ])
    expect(second).toContain(`GET ${read}`);

  // The profile page's link names the record; one that is not the person's is ignored.
  await page.goto("/en-001/me/details?worker=w2");
  await expect(choice).toHaveValue("w2");
  await page.goto("/en-001/me/details?worker=someone-else");
  await expect(choice).toHaveValue("w1");
});

test("contact details are replaced as a whole and can be removed", async ({
  page,
}) => {
  await signIn(page);
  const sent = await stub(page);
  await page.goto("/en-001/me/details");
  const panel = page.getByTestId("my-contact-details");
  await expect(panel).toBeVisible();
  await expect(page.getByTestId("contact-clear")).toHaveCount(0);
  await page.getByTestId("contact-city").fill("Leeds");
  await page.getByTestId("contact-phone_mobile").fill("+44 7700 900123");
  await page.getByTestId("contact-save").click();
  await expect(page.getByTestId("contact-saved")).toBeVisible();
  const put = sent.find((s) => s.method === "PUT");
  expect(put?.body).toMatchObject({
    city: "Leeds",
    phone_mobile: "+44 7700 900123",
    address_line1: "",
  });
  await page.getByTestId("contact-clear").click();
  await expect(page.getByTestId("contact-clear")).toHaveCount(0);
  await expect(page.getByTestId("contact-city")).toHaveValue("");
});

test("the address follows the country's order and labels, and a country the table lacks gets a free-text block", async ({
  page,
}) => {
  await signIn(page);
  const sent = await stub(page);
  await page.goto("/en-001/me/details");
  const address = page.getByTestId("contact-address");
  const order = async () =>
    address
      .locator("input")
      .evaluateAll((inputs) =>
        inputs.map((i) => i.getAttribute("data-testid")),
      );
  // No country: the neutral order and labels.
  await expect(address).toHaveAttribute("data-mode", "neutral");
  await expect(address.getByText("Postal code")).toBeVisible();
  // Japan: large to small, the postal code first, "Prefecture".
  await page.getByTestId("contact-country").selectOption("JP");
  await expect(address).toHaveAttribute("data-mode", "table");
  expect(await order()).toEqual([
    "contact-postcode",
    "contact-region",
    "contact-city",
    "contact-address_line1",
    "contact-address_line2",
  ]);
  await expect(address.getByText("Prefecture")).toBeVisible();
  // The United States: the city, the state and the ZIP code on one line, last.
  await page.getByTestId("contact-country").selectOption("US");
  expect(await order()).toEqual([
    "contact-address_line1",
    "contact-address_line2",
    "contact-city",
    "contact-region",
    "contact-postcode",
  ]);
  await expect(address.getByText("ZIP code")).toBeVisible();
  await expect(address.getByText("State", { exact: true })).toBeVisible();
  await page.getByTestId("contact-city").fill("Springfield");
  // A country the table lacks: the block, and the city already typed stays in view.
  await page.getByTestId("contact-country").selectOption("NP");
  await expect(address).toHaveAttribute("data-mode", "block");
  await expect(page.getByTestId("contact-address-order")).toContainText(
    "no address order for this country",
  );
  await expect(page.getByTestId("contact-city")).toHaveValue("Springfield");
  await expect(page.getByTestId("contact-postcode")).toHaveCount(0);
  await page
    .getByTestId("contact-address_text")
    .fill("Ward 4\nThamel\nKathmandu 44600");
  await page.getByTestId("contact-save").click();
  await expect(page.getByTestId("contact-saved")).toBeVisible();
  expect(sent.find((s) => s.method === "PUT")?.body).toMatchObject({
    country: "NP",
    city: "Springfield",
    address_text: "Ward 4\nThamel\nKathmandu 44600",
  });
  if (process.env.MY_DETAILS_SHOTS)
    await page.getByTestId("my-contact-details").screenshot({
      path: `${process.env.MY_DETAILS_SHOTS}/address-block.png`,
    });
});

test("a saved number shows its stored digits and its E.164 form, or says there is none", async ({
  page,
}) => {
  await signIn(page);
  await stub(page);
  let body: Record<string, unknown> | null = null;
  await page.route("**/api/proxy/me/contact-details?worker=w1", (route) => {
    if (route.request().method() === "PUT") {
      body = route.request().postDataJSON() as Record<string, unknown>;
      return route.fulfill({
        json: {
          contact_details: {
            ...body,
            phone_mobile_digits: "01012345678",
            phone_mobile_e164: "+821012345678",
            phone_home_digits: "025550100",
            phone_home_e164: null,
            on_behalf: false,
          },
        },
      });
    }
    return route.fulfill({ json: { contact_details: null } });
  });
  await page.goto("/en-001/me/details");
  await expect(page.getByTestId("my-contact-details")).toBeVisible();
  await expect(page.getByTestId("contact-phone_mobile-forms")).toHaveCount(0);
  await page.getByTestId("contact-phone_mobile").fill("٠١٠-١٢٣٤-٥٦٧٨");
  await page.getByTestId("contact-phone_home").fill("02 555 0100");
  await page.getByTestId("contact-save").click();
  await expect(page.getByTestId("contact-saved")).toBeVisible();
  expect(body).toMatchObject({ phone_mobile: "٠١٠-١٢٣٤-٥٦٧٨" });
  // As typed in the box; beside it, what the service derived.
  await expect(page.getByTestId("contact-phone_mobile")).toHaveValue(
    "٠١٠-١٢٣٤-٥٦٧٨",
  );
  await expect(page.getByTestId("contact-phone_mobile-forms")).toContainText(
    "Digits, for search: 01012345678",
  );
  await expect(page.getByTestId("contact-phone_mobile-forms")).toContainText(
    "(E.164): +821012345678",
  );
  await expect(page.getByTestId("contact-phone_home-forms")).toContainText(
    "No international form",
  );
});

test("the country is picked by its name in the page's language and stored as its code, the deployer's codes too", async ({
  page,
}) => {
  await signIn(page);
  const sent = await stub(page);
  await page.goto("/de-001/me/details");
  const picker = page.getByTestId("contact-country");
  await expect(picker).toBeVisible();
  await expect(picker.locator("option[value='DE']")).toHaveText("Deutschland");
  await expect(picker.locator("option[value='JP']")).toHaveText("Japan");
  await expect(picker.locator("option[value='XK']")).toHaveCount(1);
  // Sorted by the German names: Österreich is among the Os, not after Z.
  const codes = await picker
    .locator("option")
    .evaluateAll((o) => o.map((x) => (x as HTMLOptionElement).value));
  expect(codes.indexOf("AT")).toBeGreaterThan(codes.indexOf("NO"));
  expect(codes.indexOf("AT")).toBeLessThan(codes.indexOf("PL"));
  await picker.selectOption("XK");
  await page.getByTestId("contact-save").click();
  await expect(page.getByTestId("contact-saved")).toBeVisible();
  expect(sent.find((s) => s.method === "PUT")?.body).toMatchObject({
    country: "XK",
  });
  await page.goto("/en-001/me/details");
  await expect(
    page.getByTestId("contact-country").locator("option[value='DE']"),
  ).toHaveText("Germany");
  await expect(page.getByTestId("contact-country")).toHaveValue("XK");
});

test("time off: the balance, a cancellable request, and a request without a reason for sick leave", async ({
  page,
}) => {
  await signIn(page);
  const sent = await stub(page);
  await page.goto("/en-001/me/details");
  await expect(page.getByTestId("time-balances")).toContainText("17");
  await expect(page.getByTestId("time-requests")).toContainText("annual");
  page.once("dialog", (d) => d.accept());
  await page.getByTestId("leave-cancel").click();
  await expect(page.getByTestId("leave-cancel")).toHaveCount(0);
  expect(sent.some((s) => s.url === "/me/leave-requests/l1/cancel")).toBe(true);
  await page.getByTestId("leave-kind").selectOption("sick");
  await expect(page.getByTestId("leave-reason")).toHaveCount(0);
  await page.getByTestId("leave-from").fill("2026-11-02");
  await page.getByTestId("leave-to").fill("2026-11-03");
  await page.getByTestId("leave-submit").click();
  await expect
    .poll(() => sent.some((s) => s.url === "/me/leave-requests"))
    .toBe(true);
  expect(sent.find((s) => s.url === "/me/leave-requests")?.body).toEqual({
    kind: "sick",
    start_on: "2026-11-02",
    end_on: "2026-11-03",
  });
});

// WPM-R129, WPM-R326. Editing while the first request is saving must not send the new draft.
test("a refused leave request keeps its key and a late success keeps later edits", async ({
  page,
}) => {
  await signIn(page);
  await stub(page);
  const release = Promise.withResolvers<void>();
  const keys: string[] = [];
  const bodies: unknown[] = [];
  await page.route(
    "**/api/proxy/me/leave-requests?worker=w1",
    async (route) => {
      keys.push(route.request().headers()["idempotency-key"]!);
      bodies.push(route.request().postDataJSON());
      if (keys.length === 1) return route.fulfill({ status: 422, json: {} });
      await release.promise;
      return route.fulfill({ json: { pid: "l3" } });
    },
  );
  await page.goto("/en-001/me/details");
  const send = page.getByTestId("leave-submit");
  const from = page.getByTestId("leave-from");
  const reason = page.getByTestId("leave-reason");
  await from.fill("2027-02-01");
  await page.getByTestId("leave-to").fill("2027-02-08");
  await reason.fill(" Family visit ");
  await send.click();
  await expect(page.getByTestId("time-error")).toContainText(
    "That was not accepted",
  );
  await expect(reason).toHaveValue(" Family visit ");
  await send.click();
  await expect.poll(() => keys.length).toBe(2);
  await from.fill("2027-02-05");
  await reason.fill("Another trip");
  await reason.press("Enter");
  await expect(send).toBeDisabled();
  await expect(page.getByTestId("leave-cancel")).toBeDisabled();
  release.resolve();
  await expect(send).toBeEnabled();
  await expect(from).toHaveValue("2027-02-05");
  await expect(reason).toHaveValue("Another trip");
  expect(keys[0]).toBeTruthy();
  expect(keys).toEqual([keys[0], keys[0]]);
  const body = {
    kind: "annual",
    start_on: "2027-02-01",
    end_on: "2027-02-08",
    reason: "Family visit",
  };
  expect(bodies).toEqual([body, body]);
});

test("cancelling leave asks by date and retry only reads fresh balances", async ({
  page,
}) => {
  await signIn(page);
  const sent = await stub(page);
  await page.goto("/en-001/me/details");
  const cancel = page.getByTestId("leave-cancel");
  const reason = page.getByTestId("leave-reason");
  await reason.fill("Next trip");
  const messages: string[] = [];
  page.on("dialog", async (dialog) => {
    messages.push(dialog.message());
    await (messages.length === 1 ? dialog.dismiss() : dialog.accept());
  });
  await cancel.click();
  expect(messages[0]).toContain("2999");
  const writes = () => sent.filter((s) => s.method !== "GET").map((s) => s.url);
  expect(writes()).toHaveLength(0);
  await page.route(
    "**/api/proxy/me/time-off?worker=w1",
    (route) => route.fulfill({ status: 500 }),
    { times: 1 },
  );
  await cancel.click();
  const retry = page.getByTestId("time-retry");
  await expect(retry).toBeEnabled();
  await expect(page.getByTestId("time-balances")).toHaveCount(0);
  await expect(page.getByTestId("time-requests")).toHaveCount(0);
  await expect(page.getByTestId("time-history")).toHaveCount(0);
  await expect(reason).toHaveValue("Next trip");
  await retry.click();
  await expect(page.getByTestId("time-balances")).toContainText("17");
  await expect(cancel).toHaveCount(0);
  await expect(retry).toHaveCount(0);
  await expect(reason).toHaveValue("Next trip");
  expect(writes()).toEqual(["/me/leave-requests/l1/cancel"]);
});

test("time off shows an unknown balance and never displays a sick leave reason (WPM-R129)", async ({
  page,
}) => {
  await signIn(page);
  await stub(page);
  await page.route("**/api/proxy/me/time-off?worker=w1", (route) =>
    route.fulfill({
      json: {
        as_of: "2026-02-01",
        year: 2026,
        history: [],
        balances: [
          {
            kind: "sick",
            entitled: null,
            taken: 0,
            booked: 1,
            requested: 0,
            remaining: null,
          },
        ],
        requests: [
          {
            pid: "l2",
            kind: "sick",
            start_on: "2026-02-02",
            end_on: "2026-02-02",
            days: 1,
            status: "approved",
            reason: "Never display this",
          },
        ],
      },
    }),
  );
  await page.goto("/en-001/me/details");
  await expect(page.getByTestId("leave-cancel")).toBeVisible();
  await expect(page.getByTestId("time-requests")).not.toContainText(
    "Never display this",
  );
  await expect(
    page.getByTestId("time-balances").locator("td").last(),
  ).toHaveText("unknown");
});

for (const theme of ["light", "dark"] as const) {
  test(`time off distinguishes an empty year from a failed read on a phone, ${theme}`, async ({
    page,
  }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await signIn(page);
    await stub(page);
    await page.goto("/en-001/me/details");
    await useTheme(page, theme);
    await expect(page.getByTestId("time-balances")).toBeVisible();
    await checkPhonePanel(page, "my-time-off", theme);
    const region = page.getByRole("region", { name: "Leave balances" });
    await region.press("ArrowRight");
    await expect
      .poll(() => region.evaluate((node) => node.scrollLeft))
      .toBeGreaterThan(0);
    await page.route("**/api/proxy/me/time-off?worker=w1", (route) =>
      route.fulfill({
        json: {
          as_of: "2026-01-01",
          year: 2026,
          history: [],
          balances: [],
          requests: [],
        },
      }),
    );
    await page.route(
      "**/api/proxy/me/time-off?worker=w1",
      (route) => route.fulfill({ status: 500 }),
      { times: 1 },
    );
    await page.reload();
    await expect(page.getByTestId("time-read-error")).toBeVisible();
    await expect(page.getByTestId("time-requests")).toHaveCount(0);
    await page.getByTestId("time-retry").click();
    await expect(page.getByTestId("time-balances")).toContainText(
      "No allowance",
    );
    await expect(page.getByTestId("time-requests")).toContainText(
      "No requests",
    );
    await expect(page.getByTestId("time-read-error")).toHaveCount(0);
  });
}

test("flexible working: accept a counter-proposal, appeal a refusal, send a new request", async ({
  page,
}) => {
  await signIn(page);
  const sent = await stub(page);
  await page.goto("/en-001/me/details");
  await expect(page.getByTestId("flex-counter")).toContainText(
    "Four days a week",
  );
  await page.getByTestId("flex-accept").click();
  await expect(page.getByTestId("flex-counter")).toHaveCount(0);
  expect(
    sent.find((s) => s.url === "/me/flexible-working/f1/respond")?.body,
  ).toEqual({ response: "accept" });
  await page.getByTestId("flex-appeal").click();
  await page.getByTestId("flex-appeal-note").fill("New evidence");
  await page.getByTestId("flex-appeal-send").click();
  await expect
    .poll(() => sent.some((s) => s.url === "/me/flexible-working/f2/appeal"))
    .toBe(true);
  expect(
    sent.find((s) => s.url === "/me/flexible-working/f2/appeal")?.body,
  ).toEqual({ note: "New evidence" });
  await page.getByTestId("flex-kind").selectOption("days");
  await page.getByTestId("flex-start").fill("2027-01-04");
  await page.getByTestId("flex-fte").fill("60");
  await page.getByTestId("flex-submit").click();
  await expect
    .poll(() =>
      sent.some((s) => s.url === "/me/flexible-working" && s.method === "POST"),
    )
    .toBe(true);
  expect(
    sent.find((s) => s.url === "/me/flexible-working" && s.method === "POST")
      ?.body,
  ).toEqual({
    kind: "days",
    proposed_start: "2027-01-04",
    proposed_fte_percent: 60,
  });
});

test("a resignation needs a second click, and can be taken back", async ({
  page,
}) => {
  await signIn(page);
  const sent = await stub(page);
  await page.goto("/en-001/me/details");
  await page.getByTestId("resign-last-day").fill("2026-12-31");
  await page.getByTestId("resign-reason").selectOption("new_role");
  await page.getByTestId("resign-submit").click();
  await expect(page.getByTestId("resign-confirm-text")).toBeVisible();
  expect(
    sent.some((s) => s.url === "/me/resignation" && s.method === "POST"),
  ).toBe(false);
  await page.getByTestId("resign-submit").click();
  await expect(page.getByTestId("resign-status")).toContainText("31 Dec 2026");
  expect(sent.find((s) => s.url === "/me/resignation")?.body).toEqual({
    proposed_last_day: "2026-12-31",
    reason: "new_role",
  });
  page.once("dialog", (dialog) => void dialog.accept());
  await page.getByTestId("resign-withdraw").click();
  await expect(page.getByTestId("resign-status")).toHaveCount(0);
});

test("equality monitoring and health requirements say so when they are off", async ({
  page,
}) => {
  await signIn(page);
  await stub(page);
  await page.goto("/en-001/me/details");
  await expect(page.getByTestId("equality-off")).toBeVisible();
  await expect(page.getByTestId("health-off")).toBeVisible();
});

test("equality answers are voluntary, changed and taken back one at a time; health shows my own standing", async ({
  page,
}) => {
  await signIn(page);
  const sent = await stub(page, { equality: true, health: true });
  await page.goto("/en-001/me/details");
  await expect(page.getByTestId("equality-notice")).toContainText("voluntary");
  await page.getByTestId("equality-age_band").selectOption("50_plus");
  await page.getByTestId("equality-save").click();
  await expect.poll(() => sent.some((s) => s.method === "PUT")).toBe(true);
  expect(sent.find((s) => s.method === "PUT")?.body).toEqual({
    declarations: { disability: "prefer_not_to_say", age_band: "50_plus" },
  });
  await page.getByTestId("equality-take-back-disability").click();
  await expect
    .poll(() =>
      sent.some((s) => s.url === "/me/equality-monitoring/disability"),
    )
    .toBe(true);
  await expect(page.getByTestId("health-h1")).toContainText("Tetanus");
  await expect(page.getByTestId("health-reminder")).toBeVisible();
  await expect(page.getByTestId("health-h2")).toContainText("not cleared");
});

test("an equality answer set back to unanswered is taken back when saved", async ({
  page,
}) => {
  await signIn(page);
  const sent = await stub(page, { equality: true });
  await page.goto("/en-001/me/details");
  await page.getByTestId("equality-disability").selectOption("");
  await page.getByTestId("equality-save").click();
  await expect
    .poll(() =>
      sent.some(
        (s) =>
          s.url === "/me/equality-monitoring/disability" &&
          s.method === "DELETE",
      ),
    )
    .toBe(true);
});

test("a person with no worker record is told there is nothing to show", async ({
  page,
}) => {
  await signIn(page);
  await stub(page);
  await page.route("**/api/proxy/me/organizations", (route) =>
    route.fulfill({ json: [] }),
  );
  await page.goto("/en-001/me/details");
  await expect(page.getByTestId("no-worker")).toBeVisible();
});

const shots = process.env.MY_DETAILS_SHOTS;
for (const [scheme, size] of [
  ["light", { width: 1280, height: 900 }],
  ["dark", { width: 1280, height: 900 }],
  ["light", { width: 390, height: 844 }],
  ["dark", { width: 390, height: 844 }],
] as const) {
  test(`screenshot ${scheme} ${size.width}`, async ({ page }) => {
    test.skip(!shots, "set MY_DETAILS_SHOTS=<dir> to write screenshots");
    await signIn(page);
    await page.setViewportSize(size);
    await page.emulateMedia({ colorScheme: scheme });
    await stub(page, { equality: true, health: true });
    await page.goto("/en-001/me/details");
    await expect(page.getByTestId("health-h1")).toBeVisible();
    await page.screenshot({
      path: `${shots}/my-details-${scheme}-${size.width}.png`,
      fullPage: true,
    });
  });
}

test("a late save or clear keeps newer contact details and a refusal leaves them editable", async ({
  page,
}) => {
  await signIn(page);
  await stub(page);
  const save = Promise.withResolvers<void>();
  const clear = Promise.withResolvers<void>();
  const writes: string[] = [];
  await page.route(
    "**/api/proxy/me/contact-details?worker=w1",
    async (route) => {
      const method = route.request().method();
      if (method === "GET")
        return route.fulfill({ json: { contact_details: { city: "Leeds" } } });
      writes.push(method);
      if (writes.length === 1 || writes.length === 3)
        return route.fulfill({ status: 500, json: {} });
      await (method === "PUT" ? save : clear).promise;
      return route.fulfill({
        json: {
          contact_details:
            method === "PUT" ? route.request().postDataJSON() : null,
        },
      });
    },
  );
  await page.goto("/en-001/me/details");
  const city = page.getByTestId("contact-city");
  const put = page.getByTestId("contact-save");
  const remove = page.getByTestId("contact-clear");
  const error = page.getByTestId("contact-error");
  await city.fill("Bath");
  await put.click();
  await expect(error).toBeVisible();
  await expect(city).toHaveValue("Bath");
  await put.click();
  await expect.poll(() => writes.length).toBe(2);
  await city.fill("Cardiff");
  await city.press("Enter");
  await expect(remove).toBeDisabled();
  save.resolve();
  await expect(put).toBeEnabled();
  await expect(city).toHaveValue("Cardiff");
  await expect(page.getByTestId("contact-saved")).toHaveCount(0);
  await remove.click();
  await expect(error).toBeVisible();
  await expect(city).toHaveValue("Cardiff");
  await remove.click();
  await expect.poll(() => writes.length).toBe(4);
  await city.fill("York");
  clear.resolve();
  await expect(remove).toHaveCount(0);
  await expect(city).toHaveValue("York");
  await expect(error).toHaveCount(0);
  expect(writes).toEqual(["PUT", "PUT", "DELETE", "DELETE"]);
});

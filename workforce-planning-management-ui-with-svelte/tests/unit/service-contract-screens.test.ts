// What the screens say about the figures the service can no longer give: a withheld plan, an unknown internal capacity or floor
// conflict, the organization's slack threshold, lever differences between versions, a paused subscription and ending a
// temporary cover (WPM-R258, R259, R260, R261, R291, R326; WPM-D300 to WPM-D303).
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import Signals from "../../src/lib/components/AllocationSignalsPanel.svelte";
import InternalFirstPanel from "../../src/lib/components/InternalFirstPanel.svelte";
import PlannedVsActual from "../../src/lib/components/PlannedVsActual.svelte";
import Covers from "../../src/lib/components/PositionTemporaryCovers.svelte";
import Versions from "../../src/lib/components/planning/ScenarioVersionsPanel.svelte";
import { appliedLever, leverDifference } from "../../src/lib/scenario-levers";
import Webhooks from "../../src/routes/webhooks/+page.svelte";

beforeEach(() =>
  vi.useFakeTimers({ toFake: ["Date"], now: new Date("2026-12-31T12:00:00Z") }),
);
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

type Asked = { method: string; url: string; body: unknown };

/** Answer each request by the first pattern that matches "METHOD url"; a number is a refusal with that status. */
function service(routes: Array<[RegExp, unknown]>) {
  const asked: Asked[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init?: RequestInit) => {
      const method = init?.method ?? "GET";
      asked.push({
        method,
        url: String(url),
        body: init?.body ? JSON.parse(String(init.body)) : null,
      });
      const route = routes.find(([p]) => p.test(`${method} ${String(url)}`));
      const answer = route?.[1] ?? [];
      return typeof answer === "number"
        ? Response.json({ title: "no" }, { status: answer })
        : Response.json(answer);
    }),
  );
  return asked;
}

describe("planned versus actual", () => {
  const month = {
    month: "2026-12-01",
    planned_fte_centi: null,
    actual_fte_centi: 120,
    variance_fte_centi: null,
    status: "withheld",
    actual_source: "pool_owner",
    recorded_at: "2026-12-30T00:00:00Z",
    age_days: 1,
  };

  it("says a plan is withheld, which is not none", async () => {
    service([
      [
        /planned-vs-actual/,
        {
          organization_ref: "a",
          as_of: "2026-12-31",
          from: "2026-12-01",
          months: 1,
          planned_basis: "confirmed_allocations",
          series: [
            {
              pool_pid: "p",
              pool_name: "Nurses",
              source_ref: "programme:x",
              planned_basis: "confirmed_allocations",
              months: [month],
              cumulative: {
                planned_fte_centi: null,
                planned_for_known_months_fte_centi: null,
                actual_fte_centi: 120,
                variance_fte_centi: null,
                known_months: 1,
                unknown_months: 0,
                complete: true,
              },
            },
          ],
        },
      ],
    ]);
    render(PlannedVsActual, { org: "a", pools: [] });
    const row = await waitFor(() => screen.getByTestId("pva-row-p-0"));
    expect(row.textContent).toContain("Withheld");
    expect(row.textContent).not.toContain("0.00");
    expect(screen.getByTestId("pva-withheld-note").textContent).toContain(
      "not zero",
    );
  });
});

describe("internal-first", () => {
  const answer = (standing: string, total: number | null) => ({
    organization_ref: "a",
    month: "2027-01-01",
    slack_threshold_bp: 8000,
    check: {
      kind: "partner_request",
      requested_fte_centi: 100,
      standing,
      total_matching_slack_centi: total,
      matching_pools: [],
      reason_required: false,
    },
    advisory: "",
  });
  const decision = {
    pid: "d1",
    organization_ref: "a",
    request_kind: "partner_request",
    month: "2027-01-01",
    requested_fte_centi: 100,
    matched_slack_centi: null,
    slack_threshold_bp: null,
    decision: "proceed",
    reason: null,
    decided_at: "2026-12-30T00:00:00Z",
  };

  const check = async (standing: string, total: number | null) => {
    service([
      [/internal-first\?/, answer(standing, total)],
      [/decisions/, [decision]],
    ]);
    render(InternalFirstPanel, {
      org: "a",
      pools: [{ pid: "p", name: "Nurses" }],
    });
    await fireEvent.change(screen.getByTestId("if-pool"), {
      target: { value: "p" },
    });
    await fireEvent.input(screen.getByTestId("if-month"), {
      target: { value: "2027-01" },
    });
    await fireEvent.submit(screen.getByTestId("internal-first-check-form"));
    return waitFor(() => screen.getByTestId("if-check-result"));
  };

  it("does not say there is no matching slack when that is not known", async () => {
    const result = await check("unknown", null);
    expect(result.textContent).toContain("not known");
    expect(result.textContent).not.toContain("No matching internal slack");
    const row = await waitFor(() => screen.getByTestId("if-decision-row-0"));
    expect(row.textContent).toContain("unknown");
  });

  it("says there is none when every pool was looked at", async () => {
    const result = await check("no_slack", 0);
    expect(result.textContent).toContain("No matching internal slack");
  });
});

describe("allocation signals", () => {
  const report = {
    organization_ref: "a",
    from: "2027-01-01",
    months: ["2027-01-01"],
    slack_threshold_bp: 7500,
    pools: [],
    critical_conflicts: [
      {
        pool_pid: "p",
        pool_name: "Nurses",
        month: "2027-01-01",
        service_ref: "service:ward",
        minimum_fte_centi: 200,
        claims: [{ claim_pid: "c", source_ref: "programme:x", fte_centi: 100 }],
        combined_fte_centi: 100,
        standing: "unknown",
        shortfall_centi: null,
      },
    ],
    reallocation_suggestions: [],
    advisory: "",
  };

  it("says why a conflict's shortfall is not known", async () => {
    service([[/signals/, report]]);
    render(Signals, { org: "a" });
    const row = await waitFor(() =>
      screen.getByTestId("signal-conflict-row-0"),
    );
    expect(row.textContent).toContain("Not known: a partner has not answered");
  });

  it("saves the organization's threshold and keeps its work limit", async () => {
    const asked = service([
      [/signals/, report],
      [
        /capacity\/settings/,
        {
          organization_ref: "a",
          wip_limit: 3,
          allocation_tracked: true,
          slack_threshold_bp: 7500,
        },
      ],
    ]);
    render(Signals, { org: "a" });
    await waitFor(() => screen.getByTestId("signals-threshold-form"));
    await fireEvent.input(screen.getByTestId("signals-threshold-percent"), {
      target: { value: "62.5" },
    });
    await fireEvent.submit(screen.getByTestId("signals-threshold-form"));
    await waitFor(() =>
      expect(asked.filter((a) => a.url.includes("/signals"))).toHaveLength(2),
    );
    expect(asked.find((a) => a.method === "PUT")?.body).toEqual({
      organization_ref: "a",
      wip_limit: 3,
      slack_threshold_bp: 6250,
    });
  });

  it("refuses a threshold that is not between 0.01 and 100", async () => {
    const asked = service([[/signals/, report]]);
    render(Signals, { org: "a" });
    await waitFor(() => screen.getByTestId("signals-threshold-form"));
    await fireEvent.input(screen.getByTestId("signals-threshold-percent"), {
      target: { value: "0" },
    });
    await fireEvent.submit(screen.getByTestId("signals-threshold-form"));
    await waitFor(() => screen.getByTestId("signals-threshold-bad"));
    expect(asked.some((a) => a.method === "PUT")).toBe(false);
  });
});

describe("lever differences", () => {
  const freeze = {
    scope: { scope: "all" },
    from_month: "2027-04-01",
    until_month: null,
  };
  const loss = (unit: string) => ({
    scope: { scope: "unit", name: unit },
    from_month: "2027-04-01",
    loss_fte_centi: 100,
    label: "Strike",
  });

  it("names what only one side has, down to the scope", () => {
    const found = leverDifference(
      { hiring_freezes: [freeze], shortages: [loss("Ward")] },
      {
        hiring_freezes: [{ ...freeze, until_month: undefined }],
        shortages: [loss("Theatre")],
      },
    );
    expect(found.added).toHaveLength(1);
    expect(found.added[0]).toContain("Theatre");
    expect(found.removed[0]).toContain("Ward");
    expect(found.order).toBe(false);
  });

  it("says a changed priority order of the same length", () => {
    expect(
      leverDifference(
        { priority_order: ["a", "b"] },
        { priority_order: ["b", "a"] },
      ),
    ).toEqual({ added: [], removed: [], order: true });
  });

  it("puts a lever that could not act in words", () => {
    expect(
      appliedLever(
        "hiring_freeze:unit:HR:from:2027-04-01:until:open (not applied: it matches no demand line)",
      ),
    ).toMatch(/^Hiring freeze \(unit HR\).*matches no demand line/);
    expect(
      appliedLever(
        "recruitment_lag:unknown (no lag is set for a line that needs hires, and the observed time to fill is not read, so none of them lands on time)",
      ),
    ).toContain("none of those hires lands on time");
    expect(
      appliedLever("priority_order:count:2 (not applied: new reason)"),
    ).toContain("new reason");
  });

  const version = (pid: string, over: Record<string, unknown>) => ({
    pid,
    plan_pid: "p1",
    plan_name: "Base",
    version_number: pid === "v1" ? 1 : 2,
    parent_plan_pid: null,
    parent_version_number: null,
    published_by: "x",
    published_on: "2026-12-01",
    levers: {},
    levers_applied: [],
    levers_not_applied: [],
    total_target_headcount: 10,
    headcount_delta_vs_first: 0,
    total_unmet_centi: 100,
    unmet_centi_delta_vs_first: 0,
    ...over,
  });

  it("shows how each compared version differs from the first", async () => {
    const row = (pid: string, n: number) => ({
      pid,
      plan_pid: "p1",
      organization_ref: "o",
      version_number: n,
      state: "published",
      levers: {},
      forecast_snapshot: {
        total_target_headcount: 10,
        total_unmet_centi: null,
        unknown_line_count: 2,
      },
      published_by: "x",
      published_on: "2026-12-01",
    });
    service([
      [
        /versions\/compare/,
        {
          count: 3,
          versions: [
            version("v1", {}),
            version("v2", {
              levers: { hiring_freezes: [freeze] },
              total_target_headcount: 12,
              headcount_delta_vs_first: 2,
              total_unmet_centi: null,
              unmet_centi_delta_vs_first: null,
            }),
          ],
        },
      ],
      [/versions$/, [row("v1", 1), row("v2", 2)]],
    ]);
    render(Versions, { planPid: "p1", planName: "Base", planStatus: "draft" });
    const listed = await waitFor(() =>
      screen.getByTestId("scenario-version-row-0"),
    );
    expect(listed.textContent).toContain("unknown");
    expect(listed.textContent).toContain("cannot be worked out: 2");
    await fireEvent.click(screen.getByTestId("scenario-pick-0"));
    await fireEvent.click(screen.getByTestId("scenario-pick-1"));
    await fireEvent.click(screen.getByTestId("scenario-compare-submit"));
    const second = await waitFor(() =>
      screen.getByTestId("scenario-compare-diff-1"),
    );
    expect(second.textContent).toContain("+2");
    expect(second.textContent).toContain("Unmet FTE: unknown");
    expect(second.textContent).toContain("Only in this version: Hiring freeze");
    expect(screen.getByTestId("scenario-compare-diff-0").textContent).toContain(
      "The first chosen",
    );
  });

  it("reads the plan again when it changed under the writer", async () => {
    const asked = service([
      [/PUT .*levers/, 409],
      [
        /versions$/,
        [
          {
            pid: "d",
            version_number: 1,
            state: "draft",
            levers: {},
            forecast_snapshot: null,
          },
        ],
      ],
    ]);
    render(Versions, { planPid: "p1", planName: "Base", planStatus: "draft" });
    await waitFor(() => screen.getByTestId("scenario-levers-form"));
    await fireEvent.submit(screen.getByTestId("scenario-levers-form"));
    await waitFor(() =>
      expect(
        asked.filter((a) => a.method === "GET" && a.url.endsWith("/versions")),
      ).toHaveLength(2),
    );
  });
});

describe("temporary covers", () => {
  const cover = (over: Record<string, unknown> = {}) => ({
    pid: "c1",
    category: "acting_up",
    substantive_position_pid: null,
    starts_on: "2026-10-01",
    ends_on: "2026-11-30",
    actual_ended_on: null,
    end_plan: "return",
    ...over,
  });
  const list = (covers: unknown[]) => ({
    position_pid: "s1",
    covers,
    summary: {},
  });

  it("records the end of a cover, asked first", async () => {
    const asked = service([
      [/POST .*temporary-covers\/c1\/end/, {}],
      [/positions\/s1\/temporary-covers/, list([cover()])],
    ]);
    const confirm = vi.fn(() => true);
    vi.stubGlobal("confirm", confirm);
    render(Covers, { pid: "s1", title: "P1" });
    const row = await waitFor(() => screen.getByTestId("cover-c1"));
    expect(row.textContent).toContain("Not recorded as ended");
    await fireEvent.click(screen.getByTestId("cover-end-c1"));
    await fireEvent.input(screen.getByTestId("cover-ended-on"), {
      target: { value: "2026-12-01" },
    });
    await fireEvent.change(screen.getByTestId("cover-end-plan"), {
      target: { value: "recruit" },
    });
    await fireEvent.submit(screen.getByTestId("cover-end-form"));
    await waitFor(() =>
      expect(asked.filter((a) => a.method === "GET")).toHaveLength(2),
    );
    expect(confirm).toHaveBeenCalledOnce();
    expect(asked.find((a) => a.method === "POST")).toMatchObject({
      url: "/api/proxy/temporary-covers/c1/end",
      body: { actual_ended_on: "2026-12-01", end_plan: "recruit" },
    });
  });

  it("refuses a day before the start or after today", async () => {
    const asked = service([[/temporary-covers/, list([cover()])]]);
    render(Covers, { pid: "s1", title: "P1" });
    await fireEvent.click(
      await waitFor(() => screen.getByTestId("cover-end-c1")),
    );
    for (const day of ["2026-09-30", "2027-01-01"]) {
      await fireEvent.input(screen.getByTestId("cover-ended-on"), {
        target: { value: day },
      });
      await fireEvent.submit(screen.getByTestId("cover-end-form"));
      await waitFor(() => screen.getByTestId("cover-bad-date"));
    }
    expect(asked.some((a) => a.method === "POST")).toBe(false);
  });

  it("says a failed read and hides only from a caller it refuses", async () => {
    service([
      [/positions\/s1\//, 500],
      [/positions\/s2\//, 403],
    ]);
    render(Covers, { pid: "s1", title: "P1" });
    await waitFor(() => screen.getByTestId("covers-error"));
    expect(screen.queryByTestId("covers-none")).toBeNull();
    const other = render(Covers, { pid: "s2", title: "P2" });
    // Saying nothing has no state to wait on: the refused read is given time to land.
    // eslint-disable-next-line no-restricted-syntax
    await new Promise((done) => setTimeout(done, 20));
    expect(other.container.textContent?.trim()).toBe("");
  });
});

describe("a paused webhook subscription", () => {
  it("offers no replay and says why", async () => {
    service([
      [
        /deliveries/,
        [
          {
            pid: "d1",
            kind: "k",
            urn: "urn:x",
            status: "given_up",
            attempts: 1,
            last_status: null,
            last_error: null,
            replay_of: null,
            created_at: "2026-12-30T00:00:00Z",
            delivered_at: null,
          },
        ],
      ],
      [
        /webhook-subscriptions/,
        {
          subscriptions: [
            {
              pid: "A",
              name: "A",
              url: "https://hooks.example.org",
              active: false,
              secret_set: true,
              deliveries: {
                pending: 0,
                delivered: 0,
                rejected: 0,
                given_up: 1,
              },
            },
          ],
        },
      ],
    ]);
    render(Webhooks);
    await waitFor(() => screen.getByTestId("delivery-d1"));
    screen.getByTestId("replay-paused");
    await fireEvent.click(screen.getByTestId("select-all-given-up"));
    expect(
      (screen.getByTestId("replay-selected") as HTMLButtonElement).disabled,
    ).toBe(true);
  });
});

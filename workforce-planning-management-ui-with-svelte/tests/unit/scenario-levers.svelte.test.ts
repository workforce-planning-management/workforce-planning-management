// The scenario panel (WPM-R261, WPM-T881): saving levers keeps the ones the form does not edit, levers are read out in words,
// two versions from two plans can be compared, publishing asks first, and a failed read is never shown as "no versions".
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";

import Panel from "../../src/lib/components/planning/ScenarioVersionsPanel.svelte";
import { appliedLever, leverLines } from "../../src/lib/scenario-levers";

afterEach(() => vi.unstubAllGlobals());

const LEVERS = {
  budget: { kind: "change_percent", from_month: "2027-04-01", delta_bp: -500 },
  hiring_freezes: [
    { scope: { scope: "unit", name: "Finance" }, from_month: "2027-04-01" },
    {
      scope: { scope: "all" },
      from_month: "2027-06-01",
      until_month: "2027-09-01",
    },
  ],
  shortages: [],
  recruitment_lags: [
    { scope: { scope: "role", name: "Nurse" }, lag_months: 6 },
  ],
  priority_order: ["a", "b"],
};

function version(over: Record<string, unknown> = {}) {
  return {
    pid: "v1",
    plan_pid: "p1",
    organization_ref: "o",
    parent_plan_pid: null,
    parent_version_number: null,
    version_number: 1,
    state: "draft",
    levers: LEVERS,
    forecast_snapshot: null,
    published_by: null,
    published_on: null,
    published_at: null,
    ...over,
  };
}

/** Every versions read answers `rows` (by plan); each write is recorded. */
function service(rows: Record<string, unknown[] | number>) {
  const writes: Array<{ method: string; url: string; body: unknown }> = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init?: RequestInit) => {
      if (init?.method && init.method !== "GET") {
        writes.push({
          method: init.method,
          url: String(url),
          body: init.body ? JSON.parse(String(init.body)) : null,
        });
        return Response.json({});
      }
      const plan =
        /workforce-plans\/([^/]+)\/versions/.exec(String(url))?.[1] ?? "";
      const answer = rows[plan] ?? [];
      return typeof answer === "number"
        ? Response.json({ title: "no" }, { status: answer })
        : Response.json(answer);
    }),
  );
  return writes;
}

const panel = (planPid = "p1", planName = "Base") =>
  render(Panel, { planPid, planName, planStatus: "draft" });

describe("saving scenario levers", () => {
  it("sends every saved lever back when nothing was changed", async () => {
    const writes = service({ p1: [version()] });
    panel();
    await waitFor(() => screen.getByTestId("scenario-levers-form"));
    await fireEvent.submit(screen.getByTestId("scenario-levers-form"));
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]!.body).toEqual(LEVERS);
  });

  it("fills the form from the draft and replaces only what was changed", async () => {
    const writes = service({ p1: [version()] });
    panel();
    await waitFor(() => screen.getByTestId("scenario-levers-form"));
    const freeze = screen.getByTestId(
      "scenario-freeze-from",
    ) as HTMLInputElement;
    expect(freeze.value).toBe("2027-06");
    await fireEvent.input(freeze, { target: { value: "2027-07" } });
    await fireEvent.input(screen.getByTestId("scenario-lag-months"), {
      target: { value: "3" },
    });
    await fireEvent.submit(screen.getByTestId("scenario-levers-form"));
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]!.body).toEqual({
      ...LEVERS,
      hiring_freezes: [
        LEVERS.hiring_freezes[0],
        {
          scope: { scope: "all" },
          from_month: "2027-07-01",
          until_month: "2027-09-01",
        },
      ],
      recruitment_lags: [
        LEVERS.recruitment_lags[0],
        { scope: { scope: "default" }, lag_months: 3 },
      ],
    });
  });

  it("shows what is saved, in words", async () => {
    service({ p1: [version()] });
    panel();
    const saved = await waitFor(() =>
      screen.getByTestId("scenario-saved-levers"),
    );
    for (const words of [
      "Budget change of -5%",
      "unit Finance",
      "role Nurse",
      "priority order: 2",
    ])
      expect(saved.textContent).toContain(words);
  });

  it("is not offered until the draft has been read", async () => {
    service({ p1: 500 });
    panel();
    await waitFor(() => screen.getByTestId("scenario-versions-error"));
    expect(screen.queryByTestId("scenario-levers-form")).toBeNull();
  });
});

describe("versions", () => {
  const published = (pid: string, plan: string, n = 1) =>
    version({
      pid,
      plan_pid: plan,
      version_number: n,
      state: "published",
      levers: {},
    });

  it("offers to compare one version of each of two plans, and names both", async () => {
    service({ p1: [published("v1", "p1")], p2: [published("v2", "p2")] });
    // The page keeps the picks and draws a new panel for each plan.
    const kept = $state({
      picked: [] as Array<{ pid: string; planName: string; version: number }>,
    });
    const open = (planPid: string, planName: string) =>
      render(Panel, {
        planPid,
        planName,
        planStatus: "draft",
        get picked() {
          return kept.picked;
        },
        set picked(next) {
          kept.picked = next;
        },
      });
    const base = open("p1", "Base");
    await fireEvent.click(
      await waitFor(() => screen.getByTestId("scenario-pick-0")),
    );
    base.unmount();
    open("p2", "Freeze");
    await fireEvent.click(
      await waitFor(() => screen.getByTestId("scenario-pick-0")),
    );
    expect(screen.getByTestId("scenario-compare-submit")).toBeTruthy();
    const picked = screen.getByTestId("scenario-picked").textContent ?? "";
    expect(picked).toContain("Base");
    expect(picked).toContain("Freeze");
  });

  it("says why a fifth version was not taken", async () => {
    service({ p1: [1, 2, 3, 4, 5].map((n) => published(`v${n}`, "p1", n)) });
    panel();
    await waitFor(() => screen.getByTestId("scenario-pick-4"));
    for (const i of [0, 1, 2, 3, 4])
      await fireEvent.click(screen.getByTestId(`scenario-pick-${i}`));
    expect(
      (screen.getByTestId("scenario-pick-4") as HTMLInputElement).checked,
    ).toBe(false);
    expect(screen.getByTestId("scenario-pick-limit").textContent).toContain(
      "At most four",
    );
  });

  it("asks before publishing, and publishes nothing when the answer is no", async () => {
    const writes = service({ p1: [version()] });
    const ask = vi.fn(() => false);
    vi.stubGlobal("confirm", ask);
    panel();
    await fireEvent.click(
      await waitFor(() => screen.getByTestId("scenario-publish-version")),
    );
    expect(ask).toHaveBeenCalledWith(
      expect.stringContaining("cannot be changed"),
    );
    expect(writes).toEqual([]);
  });

  it("says a failed read failed, rather than that there are no versions", async () => {
    service({ p1: 404 });
    panel();
    await waitFor(() => screen.getByTestId("scenario-versions-error"));
    expect(screen.queryByTestId("scenario-versions-none")).toBeNull();
    expect(screen.getByTestId("scenario-versions-retry")).toBeTruthy();
  });

  it("says unknown for a total the forecast could not work out, and names what it did not apply", async () => {
    service({
      p1: [
        version({
          state: "published",
          forecast_snapshot: {
            total_target_headcount: 5,
            total_unmet_centi: null,
            levers_not_applied: ["budget_freeze:from:2027-01-01"],
          },
        }),
      ],
    });
    panel();
    const row = await waitFor(() =>
      screen.getByTestId("scenario-version-row-0"),
    );
    expect(row.textContent).toContain("unknown");
    expect(row.textContent).toContain("Budget frozen from");
  });
});

describe("lever codes", () => {
  it.each([
    [
      "budget_change_bp:-500:from:2027-04-01",
      "Budget change of -5% from Apr 2027",
    ],
    [
      "budget_change_minor:150000:GBP:from:2027-04-01",
      "Budget change of +£1,500.00 from Apr 2027",
    ],
    ["budget_freeze:from:2027-04-01", "Budget frozen from Apr 2027"],
    [
      "hiring_freeze:all:from:2027-01-01:until:open",
      "Hiring freeze (everyone) from Jan 2027, with no end",
    ],
    [
      "hiring_freeze:unit:A: B:from:2027-01-01:until:2027-03-01",
      "Hiring freeze (unit A: B) from Jan 2027 to Mar 2027",
    ],
    [
      "shortage:Winter: flu:loss_centi:250:from:2027-01-01",
      "Shortage “Winter: flu”: 2.50 FTE lost from Jan 2027",
    ],
    [
      "recruitment_lag:default:months:unknown",
      "Recruitment lag (all other roles): not recorded",
    ],
    [
      "recruitment_lag:role:Nurse:months:6",
      "Recruitment lag (role Nurse), in months: 6",
    ],
    ["priority_order:count:3", "Objectives in the priority order: 3"],
    ["something_new:1", "something_new:1"],
  ])("%s", (code, words) => {
    expect(appliedLever(code)).toBe(words);
  });

  it("reads a change of amount and a shortage from the saved levers", () => {
    expect(
      leverLines({
        budget: {
          kind: "change_amount",
          from_month: "2027-04-01",
          delta_minor: -100,
          currency: "GBP",
        },
        shortages: [
          {
            scope: { scope: "all" },
            from_month: "2027-01-01",
            loss_fte_centi: 100,
            label: "Flu",
          },
        ],
      }),
    ).toEqual([
      "Budget change of -£1.00 from Apr 2027",
      "Shortage “Flu” (everyone): 1.00 FTE lost from Jan 2027, with no end",
    ]);
  });
});

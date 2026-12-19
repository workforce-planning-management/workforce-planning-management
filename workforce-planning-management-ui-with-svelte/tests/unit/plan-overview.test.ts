// @vitest-environment node
// The planning screen's headcount column and timeline, from the list or from one read per plan (WPM-T722).
import { describe, expect, it } from "vitest";
import {
  listCarriesLines,
  overviewFromList,
  overviewFromReads,
  type PlanLine,
  type PlanRow,
} from "../../src/lib/plan-overview";

const line = (pid: string, headcount: number): PlanLine => ({
  pid,
  department: "theatres",
  job_title: null,
  target_on: "2026-06-01",
  target_headcount: headcount,
});
const row = (pid: string, rest: Partial<PlanRow> = {}): PlanRow => ({
  pid,
  name: `Plan ${pid}`,
  horizon_start: "2026-01-01",
  horizon_end: "2026-12-31",
  ...rest,
});

describe("whether the list carries the lines", () => {
  it("does when every plan has a total, null included, and its lines", () => {
    expect(
      listCarriesLines([
        row("a", {
          target_headcount_total: 5,
          demand_line_items: [line("l1", 5)],
        }),
        row("b", { target_headcount_total: null, demand_line_items: [] }),
      ]),
    ).toBe(true);
    expect(listCarriesLines([])).toBe(true);
  });

  it("does not for an older service, or when either part is missing from any plan", () => {
    expect(listCarriesLines([row("a")])).toBe(false);
    expect(listCarriesLines([row("a", { target_headcount_total: 5 })])).toBe(
      false,
    );
    expect(listCarriesLines([row("a", { demand_line_items: [] })])).toBe(false);
    expect(
      listCarriesLines([
        row("a", { target_headcount_total: 5, demand_line_items: [] }),
        row("b"),
      ]),
    ).toBe(false);
  });
});

describe("the overview from the list", () => {
  it("takes the service's total, and keeps a plan with no lines as no figure, not 0", () => {
    const overview = overviewFromList([
      row("a", {
        target_headcount_total: 7,
        demand_line_items: [line("l1", 3), line("l2", 4)],
      }),
      row("b", { target_headcount_total: null, demand_line_items: [] }),
      row("c", {
        target_headcount_total: 0,
        demand_line_items: [line("l3", 0)],
      }),
    ]);
    expect(overview.totals).toEqual({ a: 7, b: null, c: 0 });
    expect(overview.unread).toEqual([]);
    expect(overview.timeline.map((p) => [p.pid, p.lines.length])).toEqual([
      ["a", 2],
      ["b", 0],
      ["c", 1],
    ]);
  });

  it("does not show a total that is not a whole count", () => {
    const overview = overviewFromList([
      row("a", { target_headcount_total: "7" as never, demand_line_items: [] }),
      row("b", { target_headcount_total: -1, demand_line_items: [] }),
      row("c", { target_headcount_total: 1.5, demand_line_items: [] }),
    ]);
    expect(overview.totals).toEqual({ a: null, b: null, c: null });
  });
});

describe("the overview from one read per plan", () => {
  it("sums the lines, names a plan that could not be read, and gives it no figure", () => {
    const a = row("a");
    const b = row("b");
    const c = row("c");
    const overview = overviewFromReads([
      {
        item: a,
        value: { ...a, demand_lines: [line("l1", 3), line("l2", 4)] },
      },
      { item: b, value: null },
      { item: c, value: { ...c, demand_lines: [] } },
    ]);
    expect(overview.totals).toEqual({ a: 7, b: null, c: null });
    expect(overview.unread).toEqual(["Plan b"]);
    expect(overview.timeline.map((p) => p.pid)).toEqual(["a", "c"]);
  });

  it("an empty list is an empty overview", () => {
    expect(overviewFromReads([])).toEqual({
      totals: {},
      timeline: [],
      unread: [],
    });
  });
});

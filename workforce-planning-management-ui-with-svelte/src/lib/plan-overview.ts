// What the planning screen shows about every plan in its list: the planned headcount and the timeline (WPM-T722). The
// service gives both with the list (`?include=demand_lines`); a service from before that gives neither, and the screen
// reads each plan instead. Either way the figures are worked out here, and a plan with no lines, or one that could not be
// read, has no headcount: a dash on the page, never 0.

import type { Joined } from "#lib/batch.js";

export interface PlanLine {
  pid: string;
  department: string;
  job_title: string | null;
  target_on: string;
  target_headcount: number;
}

export interface PlanRow {
  pid: string;
  name: string;
  horizon_start: string;
  horizon_end: string;
  /** The sum of the lines' target headcount; null for a plan with no lines. Absent from an older service. */
  target_headcount_total?: number | null;
  /** The plan's lines, when asked for with `include=demand_lines`. Absent from an older service. */
  demand_line_items?: PlanLine[];
}

export interface PlanOverview {
  /** Planned headcount by plan pid; null where it is not known or the plan has no lines. */
  totals: Record<string, number | null>;
  /** The plans that go on the timeline, in the list's order, each with its lines. */
  timeline: Array<{
    pid: string;
    name: string;
    horizon_start: string;
    horizon_end: string;
    lines: PlanLine[];
  }>;
  /** Names of the plans that could not be read: not on the timeline, their headcount not known. */
  unread: string[];
}

const count = (value: unknown): number | null =>
  typeof value === "number" && Number.isInteger(value) && value >= 0
    ? value
    : null;

/** Whether the list carries the totals and the lines for every plan, so no plan needs a read of its own. */
export function listCarriesLines(rows: readonly PlanRow[]): boolean {
  return rows.every(
    (row) =>
      "target_headcount_total" in row && Array.isArray(row.demand_line_items),
  );
}

/** The overview from a list that carries the totals and the lines. */
export function overviewFromList(rows: readonly PlanRow[]): PlanOverview {
  return {
    totals: Object.fromEntries(
      rows.map((row) => [row.pid, count(row.target_headcount_total)]),
    ),
    timeline: rows.map((row) => ({
      pid: row.pid,
      name: row.name,
      horizon_start: row.horizon_start,
      horizon_end: row.horizon_end,
      lines: row.demand_line_items ?? [],
    })),
    unread: [],
  };
}

/** The overview from one read per plan (an older service); a plan whose read failed is named. */
export function overviewFromReads(
  reads: ReadonlyArray<Joined<PlanRow, PlanRow & { demand_lines: PlanLine[] }>>,
): PlanOverview {
  const overview: PlanOverview = { totals: {}, timeline: [], unread: [] };
  for (const { item, value } of reads) {
    if (value === null) {
      overview.totals[item.pid] = null;
      overview.unread.push(item.name);
      continue;
    }
    const lines = value.demand_lines;
    // As the service's own total: no lines is no figure, not a sum of nothing.
    overview.totals[item.pid] =
      lines.length === 0
        ? null
        : lines.reduce((sum, line) => sum + line.target_headcount, 0);
    overview.timeline.push({
      pid: value.pid,
      name: value.name,
      horizon_start: value.horizon_start,
      horizon_end: value.horizon_end,
      lines,
    });
  }
  return overview;
}

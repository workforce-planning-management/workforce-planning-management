// Pure summaries for the read-only planning overview page (`/planning-overview`, WPM-R266, WPM-T573).
// Never turns an unknown or withheld figure into zero.

import type { CapacityView, CostCentre } from "#lib/api/wpm.js";

export interface EstablishmentFteSummary {
  /** Sum of held FTE (in centi-FTE) across all cost centres, or `null` when unknown/withheld/empty. */
  heldCenti: number | null;
  /** Sum of vacant FTE (in centi-FTE) across all cost centres, or `null` when unknown/withheld/empty. */
  vacantCenti: number | null;
  /** True when at least one cost centre had a withheld or unknown figure. */
  hasIncomplete: boolean;
}

export function summarizeEstablishmentFte(
  centres: readonly CostCentre[],
): EstablishmentFteSummary {
  if (centres.length === 0) {
    return { heldCenti: null, vacantCenti: null, hasIncomplete: false };
  }
  let held = 0;
  let vacant = 0;
  let heldComplete = true;
  let vacantComplete = true;
  for (const c of centres) {
    if (c.held.status === "known") held += c.held.percent;
    else heldComplete = false;
    if (c.vacant.status === "known") vacant += c.vacant.percent;
    else vacantComplete = false;
  }
  return {
    heldCenti: heldComplete ? held : null,
    vacantCenti: vacantComplete ? vacant : null,
    hasIncomplete: !heldComplete || !vacantComplete,
  };
}

export interface PoolWindowCounts {
  totalPools: number;
  over: number;
  slack: number;
  belowFloor: number;
  /** Pools with a service floor that could not be checked in some month: not counted as met. */
  floorUnknown: number;
  unknown: number;
}

/** Count distinct pools whose next-3-month cells reach `over`, `slack`, `below_floor`, or `unknown`, or have a floor not checked. */
export function summarizeNextThreeMonths(
  pools: CapacityView["pools"],
): PoolWindowCounts {
  let over = 0;
  let slack = 0;
  let belowFloor = 0;
  let floorUnknown = 0;
  let unknown = 0;
  for (const pool of pools) {
    const window = pool.cells.slice(0, 3);
    const statuses = new Set<string>(window.map((m) => m.status));
    if (statuses.has("over")) over += 1;
    if (statuses.has("slack")) slack += 1;
    if (
      statuses.has("below_floor") ||
      window.some((m) => m.below_floor === true)
    ) {
      belowFloor += 1;
    }
    if (statuses.has("unknown")) unknown += 1;
    if (window.some((m) => m.floor_unknown === true)) floorUnknown += 1;
  }
  return {
    totalPools: pools.length,
    over,
    slack,
    belowFloor,
    floorUnknown,
    unknown,
  };
}

export interface PlanGapSummary {
  /** Sum of department headcount gaps when every department's gap is known; `null` when empty or any is unknown. */
  totalGap: number | null;
  unknownDepartments: number;
}

export function summarizePlanGap(
  departments: ReadonlyArray<{ headcount_gap: number | null }>,
): PlanGapSummary {
  if (departments.length === 0) {
    return { totalGap: null, unknownDepartments: 0 };
  }
  let sum = 0;
  let unknownDepartments = 0;
  for (const d of departments) {
    if (d.headcount_gap === null) unknownDepartments += 1;
    else sum += d.headcount_gap;
  }
  return {
    totalGap: unknownDepartments === 0 ? sum : null,
    unknownDepartments,
  };
}

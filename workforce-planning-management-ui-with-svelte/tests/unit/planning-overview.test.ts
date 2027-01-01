// @vitest-environment node
import { describe, expect, it } from "vitest";
import {
  summarizeEstablishmentFte,
  summarizeNextThreeMonths,
  summarizePlanGap,
} from "../../src/lib/planning-overview";
import type { CapacityView, CostCentre } from "../../src/lib/api/wpm";

const centre = (
  held: CostCentre["held"],
  vacant: CostCentre["vacant"],
): CostCentre => ({
  cost_centre: "CC1",
  positions: 5,
  budgeted: { status: "known", percent: 500 },
  held,
  vacant,
  over: { status: "known", percent: 0 },
  frozen_vacant: { status: "known", percent: 0 },
});

describe("planning-overview pure summaries", () => {
  it("sums known establishment FTE and refuses to treat withheld/unknown as zero", () => {
    expect(summarizeEstablishmentFte([])).toEqual({
      heldCenti: null,
      vacantCenti: null,
      hasIncomplete: false,
    });
    expect(
      summarizeEstablishmentFte([
        centre(
          { status: "known", percent: 350 },
          { status: "known", percent: 150 },
        ),
        centre(
          { status: "known", percent: 200 },
          { status: "known", percent: 50 },
        ),
      ]),
    ).toEqual({ heldCenti: 550, vacantCenti: 200, hasIncomplete: false });
    expect(
      summarizeEstablishmentFte([
        centre({ status: "known", percent: 350 }, { status: "withheld" }),
      ]),
    ).toEqual({ heldCenti: 350, vacantCenti: null, hasIncomplete: true });
    expect(
      summarizeEstablishmentFte([
        centre({ status: "unknown" }, { status: "known", percent: 100 }),
      ]),
    ).toEqual({ heldCenti: null, vacantCenti: 100, hasIncomplete: true });
  });

  it("counts distinct pools reaching over, slack, below_floor, and unknown in next 3 months only", () => {
    const cell = (status: string, belowFloor?: boolean) => ({
      month: "2026-11-01",
      supply_centi: 100,
      demand_centi: 100,
      proposed_centi: 0,
      own_balance_centi: 0,
      firm_partner_centi: 0,
      remaining_shortfall_centi: 0,
      partners: [],
      below_floor: belowFloor,
      status:
        status as CapacityView["pools"][number]["cells"][number]["status"],
    });
    const pools: CapacityView["pools"] = [
      {
        pid: "p1",
        name: "P1",
        operations_reservation_bp: 0,
        members: 4,
        over_months: 2,
        unknown_months: 1,
        over_total_centi: 100,
        cells: [
          cell("over"),
          cell("over"),
          cell("fits", true),
          cell("unknown"),
        ],
      },
      {
        pid: "p2",
        name: "P2",
        operations_reservation_bp: 0,
        members: 4,
        over_months: 0,
        unknown_months: 1,
        over_total_centi: 0,
        cells: [cell("slack"), cell("below_floor"), cell("unknown")],
      },
    ];
    expect(summarizeNextThreeMonths(pools)).toEqual({
      floorUnknown: 0,
      totalPools: 2,
      over: 1,
      slack: 1,
      belowFloor: 2,
      unknown: 1,
    });
  });

  it("sums active plan gaps only when every department gap is known", () => {
    expect(summarizePlanGap([])).toEqual({
      totalGap: null,
      unknownDepartments: 0,
    });
    expect(
      summarizePlanGap([{ headcount_gap: 4 }, { headcount_gap: -1 }]),
    ).toEqual({ totalGap: 3, unknownDepartments: 0 });
    expect(
      summarizePlanGap([{ headcount_gap: 4 }, { headcount_gap: null }]),
    ).toEqual({ totalGap: null, unknownDepartments: 1 });
  });
});

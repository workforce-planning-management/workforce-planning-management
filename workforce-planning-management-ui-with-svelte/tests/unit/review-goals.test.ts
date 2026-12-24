// The review picker tells one review from another by its cycle and period, not by status alone (WPM-T824).

import { render, screen } from "@testing-library/svelte";
import { expect, it } from "vitest";

import CapacityHeatmap from "../../src/lib/components/CapacityHeatmap.svelte";
import ReviewGoals from "../../src/lib/components/ReviewGoals.svelte";

it("names the cycle and the period of each review", () => {
  const review = (pid: string, cycle_name: string, year: number) => ({
    pid,
    cycle_pid: `c-${pid}`,
    cycle_name,
    period_start: `${year}-01-01`,
    period_end: `${year}-12-31`,
    worker_pid: "w1",
    reviewer_ref: "worker:w2",
    status: "shared",
    rating: null,
    content: null,
  });
  render(ReviewGoals, {
    reviews: [
      review("r1", "Annual review", 2025),
      review("r2", "Annual review", 2026),
    ],
  });
  const shown = screen.getAllByRole("option").map((o) => o.textContent ?? "");
  expect(shown.filter((text) => text.includes("Annual review"))).toHaveLength(
    2,
  );
  expect(shown.some((text) => text.includes("2025"))).toBe(true);
  expect(new Set(shown).size).toBe(shown.length);
});

it("a demand that is not known is a question mark, never 0 (WPM-D141)", () => {
  const cell = {
    month: "2027-01-01",
    supply_centi: 800,
    demand_centi: 0,
    status: "unknown" as const,
  };
  const pool = { over_months: 0, unknown_months: 1, cells: [cell] };
  render(CapacityHeatmap, {
    months: ["2027-01-01"],
    pools: [
      { ...pool, name: "Linked", demand_known: false },
      { ...pool, name: "Own", demand_known: true },
    ],
  });
  const cells = screen.getAllByTestId("heat-cell").map((c) => c.textContent);
  expect(cells[0]).toContain("8.00 / ?");
  expect(cells[1]).toContain("8.00 / 0.00");
});

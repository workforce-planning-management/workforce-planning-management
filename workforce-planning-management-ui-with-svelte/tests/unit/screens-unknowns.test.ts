// An unknown is never shown as none or as met (WPM-R259, WPM-R267, WPM-T883), and one organization's figures are never left on
// screen under another.
import { render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, expect, it, vi } from "vitest";

import Signals from "../../src/lib/components/AllocationSignalsPanel.svelte";
import Heatmap from "../../src/lib/components/CapacityHeatmap.svelte";
import { summarizeNextThreeMonths } from "../../src/lib/planning-overview";

afterEach(() => vi.unstubAllGlobals());

const signals = (statuses: Array<[string, number | null]>) => ({
  organization_ref: "a",
  from: null,
  months: statuses.map((_, i) => `2027-0${i + 1}-01`),
  slack_threshold_bp: 8000,
  pools: [
    {
      pool_pid: "p",
      pool_name: "Nurses",
      cells: statuses.map(([status, free], i) => ({
        month: `2027-0${i + 1}-01`,
        status,
        free_fte_centi: free,
      })),
    },
  ],
  critical_conflicts: [],
  reallocation_suggestions: [],
  advisory: "",
});

const answering = (body: unknown) =>
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => Response.json(body)),
  );

it("does not say there is no slack when a month is unknown", async () => {
  answering(signals([["unknown", null]]));
  render(Signals, { org: "a" });
  await waitFor(() => screen.getByTestId("signals-threshold"));
  expect(screen.queryByTestId("signals-no-slack")).toBeNull();
  expect(screen.getByTestId("signals-unknown").textContent).toContain("1");
});

it("lists the slack it knows and still counts what it does not", async () => {
  answering(
    signals([
      ["slack", 200],
      ["unknown", null],
      ["unknown", null],
    ]),
  );
  render(Signals, { org: "a" });
  await waitFor(() => screen.getByTestId("signals-slack-table"));
  expect(screen.getByTestId("signals-unknown").textContent).toContain("2");
});

it("says there is no slack when every month is known", async () => {
  answering(signals([["fits", 0]]));
  render(Signals, { org: "a" });
  await waitFor(() => screen.getByTestId("signals-no-slack"));
  expect(screen.queryByTestId("signals-unknown")).toBeNull();
});

it("takes one organization's signals down while the next's are being read", async () => {
  answering(signals([["slack", 200]]));
  const view = render(Signals, { org: "a" });
  await waitFor(() => screen.getByTestId("signals-slack-table"));
  vi.stubGlobal(
    "fetch",
    vi.fn(() => new Promise<Response>(() => {})),
  );
  await view.rerender({ org: "b" });
  expect(screen.queryByTestId("signals-slack-table")).toBeNull();
});

it("marks a month whose service floor could not be checked", () => {
  const cell = (month: string, floor_unknown: boolean) => ({
    month,
    supply_centi: 100,
    demand_centi: 50,
    status: "fits" as const,
    floor_unknown,
  });
  render(Heatmap, {
    months: ["2027-01-01", "2027-02-01"],
    pools: [
      {
        name: "Nurses",
        over_months: 0,
        unknown_months: 0,
        cells: [cell("2027-01-01", true), cell("2027-02-01", false)],
      },
    ],
  });
  expect(screen.getAllByTestId("cell-floor-unknown")).toHaveLength(1);
});

it("counts pools whose floor could not be checked apart from those below it", () => {
  const counts = summarizeNextThreeMonths([
    { cells: [{ status: "fits", floor_unknown: true }] },
    { cells: [{ status: "fits", below_floor: true }] },
  ] as never);
  expect(counts).toMatchObject({ belowFloor: 1, floorUnknown: 1 });
});

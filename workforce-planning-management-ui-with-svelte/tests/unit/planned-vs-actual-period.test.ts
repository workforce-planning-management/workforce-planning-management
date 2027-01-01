// Planned versus actual (WPM-R260, WPM-T882): the months shown include the ones already worked, a record is what was typed and
// is the pool owner's, and one organization's figures are never left on screen under another.
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import PlannedVsActual from "../../src/lib/components/PlannedVsActual.svelte";

beforeEach(() =>
  vi.useFakeTimers({ toFake: ["Date"], now: new Date("2026-12-31T12:00:00Z") }),
);
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

const report = (org: string, pool: string) => ({
  organization_ref: org,
  as_of: "2026-12-31",
  from: "2026-01-01",
  months: 12,
  planned_basis: "active_claim",
  series: [
    {
      pool_pid: pool,
      pool_name: pool,
      source_ref: "programme:x",
      planned_basis: "active_claim",
      months: [],
      cumulative: {
        planned_fte_centi: 0,
        planned_for_known_months_fte_centi: 0,
        actual_fte_centi: null,
        variance_fte_centi: null,
        known_months: 0,
        unknown_months: 12,
        complete: false,
      },
    },
  ],
});

function service() {
  const reads: URLSearchParams[] = [];
  const writes: unknown[] = [];
  let hold = false;
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init?: RequestInit) => {
      if (init?.method === "PUT") {
        writes.push(JSON.parse(String(init.body)));
        return Response.json({});
      }
      const query = new URL(String(url), "http://x").searchParams;
      reads.push(query);
      if (hold) return new Promise<Response>(() => {});
      return Response.json(report(query.get("organization")!, "Nurses"));
    }),
  );
  return { reads, writes, hold: () => (hold = true) };
}

const pools = [{ pid: "p", name: "Nurses" }];

it("asks for the twelve months ending with this one, not the twelve ahead", async () => {
  const { reads } = service();
  render(PlannedVsActual, { org: "a", pools });
  await waitFor(() => expect(reads).toHaveLength(1));
  expect(reads[0]!.get("from")).toBe("2026-01-01");
  expect(reads[0]!.get("months")).toBe("12");
});

it("asks for the months chosen, and says so when they cannot be asked for", async () => {
  const { reads } = service();
  render(PlannedVsActual, { org: "a", pools });
  await waitFor(() => expect(reads).toHaveLength(1));
  await fireEvent.input(screen.getByTestId("pva-from"), {
    target: { value: "2026-11" },
  });
  await waitFor(() => expect(reads.at(-1)!.get("from")).toBe("2026-11-01"));
  expect(reads.at(-1)!.get("months")).toBe("2");
  await fireEvent.input(screen.getByTestId("pva-from"), {
    target: { value: "2027-02" },
  });
  await waitFor(() => screen.getByTestId("pva-bad-period"));
});

it("starts blank, sends the first of the month, and records a typed figure as the pool owner's", async () => {
  const { writes } = service();
  render(PlannedVsActual, { org: "a", pools });
  expect((screen.getByTestId("actual-fte") as HTMLInputElement).value).toBe("");
  expect(screen.queryByTestId("actual-source")).toBeNull();
  await fireEvent.change(screen.getByTestId("actual-pool"), {
    target: { value: "p" },
  });
  await fireEvent.input(screen.getByTestId("actual-source-ref"), {
    target: { value: "programme:x" },
  });
  await fireEvent.input(screen.getByTestId("actual-month"), {
    target: { value: "2026-11" },
  });
  await fireEvent.input(screen.getByTestId("actual-fte"), {
    target: { value: "1.5" },
  });
  await fireEvent.submit(screen.getByTestId("record-actual-form"));
  await waitFor(() => expect(writes).toHaveLength(1));
  expect(writes[0]).toEqual({
    pool_pid: "p",
    source_ref: "programme:x",
    month: "2026-11-01",
    actual_fte_centi: 150,
    source: "pool_owner",
  });
});

it("takes the first organization's figures down while the second's are being read", async () => {
  const { hold } = service();
  const view = render(PlannedVsActual, { org: "a", pools });
  await waitFor(() => screen.getByTestId("pva-series-Nurses"));
  await fireEvent.input(screen.getByTestId("actual-fte"), {
    target: { value: "2" },
  });
  hold();
  await view.rerender({ org: "b", pools });
  expect(screen.queryByTestId("pva-series-Nurses")).toBeNull();
  expect((screen.getByTestId("actual-fte") as HTMLInputElement).value).toBe("");
});

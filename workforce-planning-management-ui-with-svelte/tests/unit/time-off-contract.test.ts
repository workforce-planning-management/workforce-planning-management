// "My time off", read from the same file as both mobile apps and the service's own test (WPM-T794, WPM-D275).

import { readFileSync } from "node:fs";
import { cleanup, render, screen, within } from "@testing-library/svelte";
import { afterEach, expect, it, vi } from "vitest";

import { api } from "./api-stub";
import TimeOffPanel from "../../src/lib/components/me/TimeOffPanel.svelte";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const contract: unknown = JSON.parse(
  readFileSync(
    "../workforce-planning-management-service-with-rust/tests/contracts/mobile/time-off.json",
    "utf8",
  ),
);

it("shows what the service answers, and an allowance that is not recorded as unknown", async () => {
  // jsdom has no layout. The phone tests exercise real resizing and keyboard scrolling.
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe = vi.fn();
      unobserve = vi.fn();
      disconnect = vi.fn();
    },
  );
  api({ "GET /me/time-off?worker=w1": contract });
  render(TimeOffPanel, { workerPid: "w1" });
  const [, ...rows] = within(
    await screen.findByTestId("time-balances"),
  ).getAllByRole("row");
  const cells = rows.map((row) =>
    within(row)
      .getAllByRole("cell")
      .map((cell) => cell.textContent?.trim()),
  );
  expect(cells).toEqual([
    ["annual", "25", "5", "0", "3", "20"],
    ["sick", "unknown", "2", "0", "0", "unknown"],
    ["unpaid", "unknown", "2", "0", "0", "unknown"],
  ]);
});

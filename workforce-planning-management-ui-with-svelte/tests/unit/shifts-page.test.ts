// @vitest-environment node
// The shift board's read (WPM-T710): a window and a page, on the exact proxy path, and the "more" flag from the Link header.

import { afterEach, describe, expect, it, vi } from "vitest";
import { listShiftsPage } from "../../src/lib/api/wpm";

function stub(link?: string) {
  const calls: string[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string | URL) => {
      calls.push(String(url));
      return new Response("[]", {
        status: 200,
        headers: {
          "content-type": "application/json",
          ...(link ? { link } : {}),
        },
      });
    }),
  );
  return calls;
}

describe("listShiftsPage", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("asks for the window, the department, the page size and the cursor", async () => {
    const calls = stub();
    await listShiftsPage({ from: "2026-12-10", limit: 500 });
    await listShiftsPage({
      from: "2026-12-10",
      to: "2026-12-31",
      department: "support",
      limit: 500,
      cursor: "C1",
    });
    await listShiftsPage({ to: "2026-12-31" });
    await listShiftsPage();
    expect(calls).toEqual([
      "/api/proxy/shifts?from=2026-12-10&limit=500",
      "/api/proxy/shifts?from=2026-12-10&to=2026-12-31&department=support&limit=500&cursor=C1",
      "/api/proxy/shifts?to=2026-12-31",
      "/api/proxy/shifts",
    ]);
  });

  it("says more follow only while the service's Link header names a next page", async () => {
    stub('</api/shifts?from=2026-12-10&limit=500&cursor=C2>; rel="next"');
    const first = await listShiftsPage({ from: "2026-12-10", limit: 500 });
    expect(first.items).toEqual([]);
    expect(first.next).toBe("C2");
    stub();
    const last = await listShiftsPage({ from: "2026-12-10", limit: 500 });
    expect(last.next).toBeNull();
  });
});

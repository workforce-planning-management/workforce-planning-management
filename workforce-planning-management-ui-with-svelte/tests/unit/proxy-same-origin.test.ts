// @vitest-environment node
// The proxy refuses a state-changing request that does not prove it is from this site (WPM-R299, WPM-D238),
// before it exchanges a token or forwards anything, and logs the method and path only.

import { afterEach, describe, expect, it, vi } from "vitest";

import {
  DELETE,
  GET,
  POST,
} from "../../src/routes/api/proxy/[...path]/+server";

function run(
  handler: typeof POST,
  init: RequestInit & { headers?: Record<string, string> },
  sid: string | null = "sid-origin",
) {
  const calls: string[] = [];
  const fetchStub = (async (url: string | URL) => {
    calls.push(String(url));
    return Response.json({ token: "x" });
  }) as typeof fetch;
  const url = "https://wpm.example/api/proxy/workers/1";
  const result = handler({
    request: new Request(url, init),
    params: { path: "workers/1" },
    url: new URL(url),
    locals: { sessionId: sid },
    fetch: fetchStub,
    getClientAddress: () => "203.0.113.9",
  } as never);
  return { calls, result };
}

afterEach(() => vi.restoreAllMocks());

describe("a session cookie alone is not enough to change data", () => {
  it("a cross-site POST with the session is refused, and nothing is exchanged or forwarded", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    const { calls, result } = run(POST, {
      method: "POST",
      headers: {
        "sec-fetch-site": "cross-site",
        "content-type": "application/json",
        "x-request-id": "req-test-1",
      },
      body: "{}",
    });
    const response = await result;
    expect(response.status).toBe(403);
    expect(response.headers.get("x-request-id")).toBe("req-test-1");
    expect(await response.json()).toEqual({ error: "not_same_origin" });
    expect(calls).toEqual([]);
    expect(warn).toHaveBeenCalledWith(
      "proxy refused req-test-1 POST /api/proxy/workers/{}: not_same_origin",
    );
  });

  it("a DELETE with no Fetch Metadata and a foreign Origin is refused", async () => {
    const { calls, result } = run(DELETE, {
      method: "DELETE",
      headers: { origin: "https://evil.example" },
    });
    expect((await result).status).toBe(403);
    expect(calls).toEqual([]);
  });

  it("a same-origin POST whose body is not JSON is refused with 415 before it is forwarded", async () => {
    vi.spyOn(console, "warn").mockImplementation(() => {});
    const { calls, result } = run(POST, {
      method: "POST",
      headers: {
        "sec-fetch-site": "same-origin",
        "content-type": "text/plain",
      },
      body: "a=b",
    });
    const response = await result;
    expect(response.status).toBe(415);
    expect(calls).toEqual([]);
  });

  it("a same-origin DELETE with no body is forwarded", async () => {
    const { calls, result } = run(DELETE, {
      method: "DELETE",
      headers: { "sec-fetch-site": "same-origin" },
    });
    await result;
    expect(calls.some((u) => u.endsWith("/api/workers/1"))).toBe(true);
  });

  it("a GET is never refused for its origin", async () => {
    const { calls, result } = run(GET, {
      headers: { "sec-fetch-site": "cross-site" },
    });
    await result;
    expect(calls.some((u) => u.endsWith("/api/workers/1"))).toBe(true);
  });

  it("the demo session obeys the same rule", async () => {
    const { calls, result } = run(
      POST,
      {
        method: "POST",
        headers: { "sec-fetch-site": "cross-site" },
        body: "{}",
      },
      "demo:test-session",
    );
    expect((await result).status).toBe(403);
    expect(calls).toEqual([]);
  });
});

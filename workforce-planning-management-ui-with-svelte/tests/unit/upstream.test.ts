// @vitest-environment node
// A call from this server to the services behind it is a plain server call (WPM-T752): which requests those are, and
// that the hook sends them without SvelteKit's additions.

import { afterEach, describe, expect, it, vi } from "vitest";

import { isUpstream } from "../../src/lib/server/upstream";

vi.mock("#lib/server/config.js", () => ({
  WORKFORCE_PLANNING_MANAGEMENT_API_URL: "http://api:1241",
  AUTH_API_URL: "https://auth.example",
  WORKFORCE_PLANNING_MANAGEMENT_DEMO_API_URL: "",
}));

afterEach(() => vi.unstubAllGlobals());

describe("isUpstream", () => {
  const bases = ["http://api:1241", "https://auth.example/", ""];

  it("matches a configured service by origin, whatever the path", () => {
    expect(isUpstream("http://api:1241/api/workers?limit=5", bases)).toBe(true);
    expect(isUpstream("https://auth.example/api/auth/token", bases)).toBe(true);
  });

  it("does not match another port, scheme or a look-alike host", () => {
    expect(isUpstream("http://api:1242/api/workers", bases)).toBe(false);
    expect(isUpstream("https://api:1241/api/workers", bases)).toBe(false);
    expect(isUpstream("https://auth.example.evil.test/x", bases)).toBe(false);
    expect(isUpstream("https://sub.auth.example/x", bases)).toBe(false);
  });

  it("matches nothing for a blank, missing or unreadable address", () => {
    expect(isUpstream("http://api:1241/x", ["", null, undefined])).toBe(false);
    expect(isUpstream("http://api:1241/x", ["not a url"])).toBe(false);
    expect(isUpstream("not a url", bases)).toBe(false);
    expect(isUpstream("file:///etc/passwd", ["file:///etc"])).toBe(false);
  });
});

describe("handleFetch", () => {
  it("sends a call to a service with the platform fetch, as it was given", async () => {
    const platform = vi.fn(async () => new Response("ok"));
    vi.stubGlobal("fetch", platform);
    const sveltekit = vi.fn(async () => new Response("sveltekit"));
    const { handleFetch } = await import("../../src/hooks.server");
    const request = new Request("http://api:1241/api/announcements", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: "{}",
    });
    const response = await handleFetch({
      request,
      fetch: sveltekit as unknown as typeof fetch,
      event: {} as never,
    });
    expect(await response.text()).toBe("ok");
    expect(sveltekit).not.toHaveBeenCalled();
    expect(platform).toHaveBeenCalledTimes(1);
    const sent = (platform.mock.calls[0] as unknown as [Request])[0];
    expect(sent).toBe(request);
    expect(sent.headers.has("origin")).toBe(false);
    expect(sent.headers.has("cookie")).toBe(false);
  });

  it("leaves any other request to SvelteKit", async () => {
    const platform = vi.fn(async () => new Response("platform"));
    vi.stubGlobal("fetch", platform);
    const sveltekit = vi.fn(async () => new Response("sveltekit"));
    const { handleFetch } = await import("../../src/hooks.server");
    const response = await handleFetch({
      request: new Request("https://elsewhere.example/thing"),
      fetch: sveltekit as unknown as typeof fetch,
      event: {} as never,
    });
    expect(await response.text()).toBe("sveltekit");
    expect(platform).not.toHaveBeenCalled();
  });
});

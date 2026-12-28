// @vitest-environment node
// WPM-T803: the page hook itself runs on the server, outside Playwright's browser coverage.
import { expect, it, vi } from "vitest";
import { handle } from "../../src/hooks.server";
import { SESSION_COOKIE } from "../../src/lib/server/session";

vi.mock("#lib/server/config.js", () => ({
  WORKFORCE_PLANNING_MANAGEMENT_API_URL: "http://api:1241",
  AUTH_API_URL: "https://auth.example",
  WORKFORCE_PLANNING_MANAGEMENT_DEMO_API_URL: "",
}));

async function visit(
  path: string,
  options: {
    method?: string;
    cookies?: Record<string, string>;
    response?: Response;
  } = {},
) {
  const url = new URL("https://site.example" + path);
  const set = vi.fn();
  const locals = {};
  const response = await handle({
    event: {
      url,
      request: new Request(url, {
        method: options.method,
        headers: { "accept-language": "cy, en;q=0.5" },
      }),
      locals,
      cookies: { get: (name: string) => options.cookies?.[name], set },
    } as never,
    resolve: async (_, config) => {
      if (options.response) return options.response;
      const html = '<html lang="en" dir="%dir%"><head></head></html>';
      return new Response(
        await config?.transformPageChunk?.({ html, done: true }),
      );
    },
  });
  return { response, set, locals };
}

it("uses the remembered locale for a signed-in visit, retaining the query and keeping the redirect private", async () => {
  const { response, set, locals } = await visit("/me/details?worker=w1", {
    cookies: { "wpm-locale": "de-001", [SESSION_COOKIE]: "example" },
  });
  expect(response.status).toBe(302);
  expect(response.headers.get("location")).toBe("/de-001/me/details?worker=w1");
  expect(response.headers.get("cache-control")).toBe("no-store");
  expect(locals).toMatchObject({ sessionId: "example" });
  expect(set).not.toHaveBeenCalled();
});

it("negotiates an unprefixed HEAD and lets the browser choose at the root with a fallback without scripts", async () => {
  const head = await visit("/workers", { method: "HEAD" });
  expect(head.response.headers.get("location")).toBe("/cy-001/workers");
  const { response } = await visit("/");
  expect(response.status).toBe(200);
  expect(await response.text()).toContain(
    '<noscript><meta http-equiv="refresh" content="0;url=/cy-001"></noscript>',
  );
});

it("renders a right-to-left page and remembers the explicit locale", async () => {
  const { response, set } = await visit("/ar-001/me");
  expect(await response.text()).toContain('lang="ar-001" dir="rtl"');
  expect(set).toHaveBeenCalledWith(
    "wpm-locale",
    "ar-001",
    expect.objectContaining({ path: "/", sameSite: "lax" }),
  );
});

it.each([
  ["/api/proxy/me", "GET"],
  ["/logo.svg", "GET"],
  ["/signin", "POST"],
])(
  "leaves %s for the endpoint, preserving an immutable redirect",
  async (path, method) => {
    const target = "https://site.example/en-001";
    const { response, set } = await visit(path, {
      method,
      response: Response.redirect(target, 303),
    });
    expect(response.status).toBe(303);
    expect(response.headers.get("location")).toBe(target);
    expect(response.headers.get("x-frame-options")).toBe("DENY");
    expect(set).not.toHaveBeenCalled();
  },
);

// @vitest-environment node
// BFF auth client (WPM-specific locale magic-link and SSO helpers over axa-sveltekit-bff).
import { describe, expect, it, vi } from "vitest";
import {
  exchangeToken,
  requestMagicLink,
  signout,
  ssoStartUrl,
  verifyMagicLink,
  verifySso,
} from "../../src/lib/server/auth";

describe("server auth client", () => {
  it("builds the SSO start URL with return_url", () => {
    const url = new URL(ssoStartUrl("https://app.example/verify/sso"));
    expect(url.pathname).toBe("/api/auth/sso/start");
    expect(url.searchParams.get("return_url")).toBe(
      "https://app.example/verify/sso",
    );
  });

  it("sends locale when requesting a magic link with a locale, and delegates otherwise", async () => {
    const calls: Array<{ url: string; body?: string }> = [];
    const fetchFn = vi.fn(
      async (input: RequestInfo | URL, init?: RequestInit) => {
        calls.push({
          url: String(input),
          body: init?.body as string | undefined,
        });
        return new Response(null, { status: 200 });
      },
    ) as unknown as typeof fetch;

    expect(
      await requestMagicLink(
        fetchFn,
        "a@example.org",
        "https://app/verify",
        "cy-001",
      ),
    ).toBe(true);
    expect(
      await requestMagicLink(fetchFn, "a@example.org", "https://app/verify"),
    ).toBe(true);

    expect(JSON.parse(calls[0]!.body!)).toEqual({
      email: "a@example.org",
      locale: "cy-001",
      return_url: "https://app/verify",
    });
    expect(JSON.parse(calls[1]!.body!)).toEqual({
      email: "a@example.org",
      return_url: "https://app/verify",
    });
  });

  it("forwards verifyMagicLink, verifySso, exchangeToken, and signout", async () => {
    const fetchFn = vi.fn(async (input: RequestInfo | URL) => {
      const url = String(input);
      if (url.includes("/api/auth/token")) {
        return new Response(JSON.stringify({ token: "v4.public.tok" }), {
          status: 200,
          headers: { "content-type": "application/json" },
        });
      }
      return new Response(null, { status: 200 });
    }) as unknown as typeof fetch;

    expect((await verifyMagicLink(fetchFn, "tok1")).status).toBe(200);
    expect((await verifySso(fetchFn, "code1")).status).toBe(200);
    expect(await exchangeToken(fetchFn, "sid1", "csrf1")).toBe("v4.public.tok");
    await signout(fetchFn, "sid1", "csrf1");
    const urls = fetchFn.mock.calls.map(([input]) => String(input));
    expect(
      urls.some((u) => u.includes("/api/auth/sso/callback?code=code1")),
    ).toBe(true);
    expect(urls.some((u) => u.includes("/api/auth/token"))).toBe(true);
  });
});

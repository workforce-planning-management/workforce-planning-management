// Sign-in end to end against an authentication service that does what the real one does: it mints a CSRF token beside the session
// and refuses a session exchange that does not echo it in `x-csrf-token` (the real service answers 403). Every request to it here
// goes through the hook, so the cookies the verify routes keep are the ones the proxy and sign-out read (WPM-T880).
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { handle } from "../../src/hooks.server";
import { markSigninBegun } from "../../src/lib/server/signin-state";
import { load as verifyMagic } from "../../src/routes/verify/+page.server";
import { load as verifySsoCode } from "../../src/routes/verify/sso/+page.server";
import { GET } from "../../src/routes/api/proxy/[...path]/+server";
import { POST as signOut } from "../../src/routes/signout/+server";
import { tokens } from "../../src/lib/server/token-cache";

function paseto(exp: Date): string {
  const message = Buffer.from(JSON.stringify({ exp: exp.toISOString() }));
  return `v4.public.${Buffer.concat([message, Buffer.alloc(64, 1)]).toString("base64url")}`;
}

function world(options: { csrf: string | null } = { csrf: "csrf777" }) {
  const seen: string[] = [];
  const fetchStub = (async (url: string | URL, init?: RequestInit) => {
    const u = String(url);
    const headers = new Headers(init?.headers);
    if (u.includes("/api/auth/magic-link/") || u.includes("/sso/callback")) {
      const set = new Headers();
      set.append(
        "set-cookie",
        "__Host-mxi_session=sid777; Path=/; Secure; HttpOnly",
      );
      if (options.csrf)
        set.append(
          "set-cookie",
          `__Host-mxi_csrf=${options.csrf}; Path=/; Secure`,
        );
      return new Response(null, { status: 200, headers: set });
    }
    if (u.endsWith("/api/auth/token")) {
      const ok = !options.csrf || headers.get("x-csrf-token") === options.csrf;
      seen.push(`exchange:${ok ? 200 : 403}`);
      return ok
        ? Response.json({ token: paseto(new Date(Date.now() + 600_000)) })
        : Response.json(
            { error: "missing or invalid CSRF token" },
            { status: 403 },
          );
    }
    if (u.endsWith("/api/auth/signout")) {
      seen.push("revoked");
      return new Response(null, { status: 204 });
    }
    const bearer = headers.get("authorization");
    seen.push(bearer ? "api:bearer" : "api:anonymous");
    return Response.json([], { status: bearer ? 200 : 401 });
  }) as typeof fetch;
  return { seen, fetchStub };
}

function jar() {
  const values = new Map<string, string>();
  return {
    values,
    cookies: {
      get: (name: string) => values.get(name),
      set: (name: string, value: string) => void values.set(name, value),
      delete: (name: string) => void values.delete(name),
    },
  };
}

/** What the hook puts in `locals` for a request carrying these cookies. */
async function localsFor(cookies: ReturnType<typeof jar>["cookies"], url: URL) {
  const locals = {} as App.Locals;
  await handle({
    event: { url, cookies, locals, request: new Request(url) },
    resolve: async () => new Response(""),
  } as never);
  return locals;
}

async function proxyCall(
  fetchStub: typeof fetch,
  cookies: ReturnType<typeof jar>["cookies"],
) {
  const url = new URL("https://wpm.example.org/api/proxy/workers");
  return GET({
    request: new Request(url),
    params: { path: "workers" },
    url,
    locals: await localsFor(cookies, url),
    fetch: fetchStub,
    getClientAddress: () => "203.0.113.9",
  } as never);
}

async function leave(
  fetchStub: typeof fetch,
  cookies: ReturnType<typeof jar>["cookies"],
) {
  const url = new URL("https://wpm.example.org/signout");
  const locals = await localsFor(cookies, url);
  await expect(
    signOut({
      request: new Request(url, {
        method: "POST",
        headers: { "sec-fetch-site": "same-origin" },
      }),
      locals,
      cookies,
      fetch: fetchStub,
      url,
    } as never),
  ).rejects.toMatchObject({ status: 303 });
}

beforeEach(() => tokens.forget("sid777"));
afterEach(() => vi.unstubAllEnvs());

describe.each([
  ["magic link", verifyMagic, "https://wpm.example.org/verify?token=abc"],
  [
    "single sign-on",
    verifySsoCode,
    "https://wpm.example.org/verify/sso?code=abc",
  ],
] as const)("a session opened by %s", (_name, load, address) => {
  it("reaches the API with a bearer, and sign-out revokes it upstream and forgets both cookies", async () => {
    const { seen, fetchStub } = world();
    const { values, cookies } = jar();
    markSigninBegun(cookies as never, new URL(address)); // this browser asked
    await expect(
      load({ url: new URL(address), fetch: fetchStub, cookies } as never),
    ).rejects.toMatchObject({ status: 303 });

    expect((await proxyCall(fetchStub, cookies)).status).toBe(200);
    expect(seen).toEqual(["exchange:200", "api:bearer"]);

    seen.length = 0;
    await leave(fetchStub, cookies);
    expect(seen).toEqual(["exchange:200", "revoked"]);
    expect([...values.keys()].filter((k) => k !== "wpm-locale")).toEqual([]);
  });
});

it("keeps the token from the browser's scripts", async () => {
  const { fetchStub } = world();
  const set: Array<[string, string, Record<string, unknown>]> = [];
  await expect(
    verifyMagic({
      url: new URL("https://wpm.example.org/verify?token=abc"),
      fetch: fetchStub,
      cookies: {
        get: () => "1", // this browser asked
        set: (...a: (typeof set)[number]) => void set.push(a),
        delete: () => {},
      },
    } as never),
  ).rejects.toMatchObject({ status: 303 });
  expect(set.find(([name]) => name === "__Host-mxi_csrf")).toEqual([
    "__Host-mxi_csrf",
    "csrf777",
    { path: "/", httpOnly: true, secure: true, sameSite: "lax" },
  ]);
});

it("works over plain http on this machine, where the host-locked cookies are refused", async () => {
  vi.stubEnv("APP_ENV", "local");
  const { seen, fetchStub } = world();
  const { values, cookies } = jar();
  markSigninBegun(cookies as never, new URL("http://localhost:5173/signin"));
  await expect(
    verifyMagic({
      url: new URL("http://localhost:5173/verify?token=abc"),
      fetch: fetchStub,
      cookies,
    } as never),
  ).rejects.toMatchObject({ status: 303 });
  expect([...values.keys()]).toEqual(["mxi_session", "mxi_csrf"]);
  const url = new URL("http://localhost:5173/api/proxy/workers");
  const locals = await localsFor(cookies, url);
  expect(locals.csrfToken).toBe("csrf777");
  const res = await GET({
    request: new Request(url),
    params: { path: "workers" },
    url,
    locals,
    fetch: fetchStub,
    getClientAddress: () => "127.0.0.1",
  } as never);
  expect(res.status).toBe(200);
  expect(seen).toEqual(["exchange:200", "api:bearer"]);
});

it("drops a token left from an earlier session when the new one has none", async () => {
  const { fetchStub } = world({ csrf: null });
  const { values, cookies } = jar();
  values.set("__Host-mxi_csrf", "stale");
  markSigninBegun(cookies as never, new URL("https://wpm.example.org/signin"));
  await expect(
    verifyMagic({
      url: new URL("https://wpm.example.org/verify?token=abc"),
      fetch: fetchStub,
      cookies,
    } as never),
  ).rejects.toMatchObject({ status: 303 });
  expect([...values.keys()]).toEqual(["__Host-mxi_session"]);
});

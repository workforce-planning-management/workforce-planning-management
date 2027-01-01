// @vitest-environment node
// The authentication service gives each session a CSRF value at sign-in and wants it back in `X-CSRF-Token` on every call
// made with the session cookie. This server keeps the value in an httpOnly cookie beside the session, sends it on the
// token exchange (for the proxy and for sign-out), and forgets it with the session.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { handle } from "../../src/hooks.server";
import { markSigninBegun } from "../../src/lib/server/signin-state";
import { GET } from "../../src/routes/api/proxy/[...path]/+server";
import { POST as signOut } from "../../src/routes/signout/+server";
import { load as verify } from "../../src/routes/verify/+page.server";
import { load as verifySso } from "../../src/routes/verify/sso/+page.server";
import { tokens } from "../../src/lib/server/token-cache";

function token(exp: Date): string {
  const message = Buffer.from(JSON.stringify({ exp: exp.toISOString() }));
  return `v4.public.${Buffer.concat([message, Buffer.alloc(64, 1)]).toString("base64url")}`;
}

/** Stands in for the authentication service, which refuses an exchange without the session's CSRF value, and the API. */
function upstream(withCsrf = true) {
  const seen = {
    exchanges: [] as (string | null)[],
    signouts: [] as (string | null)[],
    bearers: [] as (string | null)[],
  };
  const fetchStub = (async (url: string | URL, init?: RequestInit) => {
    const u = String(url);
    const headers = new Headers(init?.headers);
    if (u.endsWith("/api/auth/token")) {
      const sent = headers.get("x-csrf-token");
      seen.exchanges.push(sent);
      if (withCsrf && sent !== "csrf-1")
        return Response.json({ error: "csrf" }, { status: 403 });
      return Response.json({ token: token(new Date(Date.now() + 600_000)) });
    }
    if (u.endsWith("/api/auth/signout")) {
      seen.signouts.push(headers.get("authorization"));
      return new Response(null, { status: 204 });
    }
    if (u.includes("/api/auth/")) {
      const cookies = new Headers();
      cookies.append(
        "set-cookie",
        "__Host-mxi_session=sid-csrf; Path=/; Secure; HttpOnly",
      );
      if (withCsrf)
        cookies.append("set-cookie", "__Host-mxi_csrf=csrf-1; Path=/; Secure");
      return new Response(null, { status: 200, headers: cookies });
    }
    seen.bearers.push(headers.get("authorization"));
    return Response.json([]);
  }) as typeof fetch;
  return { seen, fetchStub };
}

function jar() {
  const values = new Map<string, string>();
  const options = new Map<string, Record<string, unknown>>();
  return {
    values,
    options,
    get: (name: string) => values.get(name),
    set: (name: string, value: string, given: Record<string, unknown>) => {
      values.set(name, value);
      options.set(name, given);
    },
    delete: (name: string) => {
      values.delete(name);
    },
  };
}

/** The locals the hook makes of the cookies a request carries. */
async function localsFor(cookies: ReturnType<typeof jar>) {
  const locals = {} as App.Locals;
  const url = new URL("https://app.example/api/proxy/workers");
  await handle({
    event: { cookies, url, locals, request: new Request(url) },
    resolve: async () => new Response(),
  } as never);
  return locals;
}

async function signIn(
  load: typeof verify | typeof verifySso,
  path: string,
  cookies: ReturnType<typeof jar>,
  fetchStub: typeof fetch,
) {
  const url = new URL(`https://app.example${path}`);
  markSigninBegun(cookies as never, url); // this browser asked to sign in
  await expect(
    Promise.resolve(load({ url, fetch: fetchStub, cookies } as never)),
  ).rejects.toMatchObject({ status: 303 });
}

function read(locals: App.Locals, fetchStub: typeof fetch, path = "workers") {
  const url = new URL(`https://app.example/api/proxy/${path}`);
  return GET({
    request: new Request(url),
    params: { path },
    url,
    locals,
    fetch: fetchStub,
    getClientAddress: () => "203.0.113.9",
  } as never);
}

function leave(
  locals: App.Locals,
  cookies: ReturnType<typeof jar>,
  fetchStub: typeof fetch,
) {
  const url = new URL("https://app.example/signout");
  return Promise.resolve(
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
  );
}

beforeEach(() => {
  tokens.forget("sid-csrf");
  // The test run resolves SvelteKit's browser build, whose `redirect` asks for the page's origin.
  vi.stubGlobal("window", { location: new URL("https://app.example/") });
});
afterEach(() => {
  vi.unstubAllEnvs();
  vi.unstubAllGlobals();
});

describe.each([
  ["the sign-in link", verify, "/verify?token=t"],
  ["single sign-on", verifySso, "/verify/sso?code=c"],
])("a session started by %s", (_name, load, path) => {
  it("keeps the CSRF value out of the page's reach and sends it on the exchange", async () => {
    const { seen, fetchStub } = upstream();
    const cookies = jar();
    await signIn(load, path, cookies, fetchStub);
    expect(cookies.values.get("__Host-mxi_csrf")).toBe("csrf-1");
    expect(cookies.options.get("__Host-mxi_csrf")).toMatchObject({
      httpOnly: true,
      secure: true,
      path: "/",
    });

    const response = await read(await localsFor(cookies), fetchStub);
    expect(response.status).toBe(200);
    expect(seen.exchanges).toEqual(["csrf-1"]);
    expect(seen.bearers[0]).toMatch(/^Bearer v4\.public\./);
  });

  it("is revoked upstream on sign-out, and both cookies are forgotten", async () => {
    const { seen, fetchStub } = upstream();
    const cookies = jar();
    await signIn(load, path, cookies, fetchStub);
    await expect(
      leave(await localsFor(cookies), cookies, fetchStub),
    ).rejects.toMatchObject({ status: 303 });
    expect(seen.signouts).toHaveLength(1);
    expect(seen.signouts[0]).toMatch(/^Bearer v4\.public\./);
    expect([...cookies.values.keys()]).not.toContain("__Host-mxi_session");
    expect([...cookies.values.keys()]).not.toContain("__Host-mxi_csrf");
  });
});

describe("a session with no CSRF value", () => {
  it("sends no header and is revoked all the same", async () => {
    const { seen, fetchStub } = upstream(false);
    const cookies = jar();
    await signIn(verify, "/verify?token=t", cookies, fetchStub);
    await expect(
      leave(await localsFor(cookies), cookies, fetchStub),
    ).rejects.toMatchObject({ status: 303 });
    expect(seen.exchanges).toEqual([null]);
    expect(seen.signouts).toHaveLength(1);
  });
});

describe("on plain http on this machine", () => {
  it("keeps the CSRF value in the cookie that is not Secure, as the session", async () => {
    vi.stubEnv("APP_ENV", "local");
    const { seen, fetchStub } = upstream();
    const cookies = jar();
    const url = new URL("http://127.0.0.1:3000/verify?token=t");
    markSigninBegun(cookies as never, url);
    await expect(
      Promise.resolve(verify({ url, fetch: fetchStub, cookies } as never)),
    ).rejects.toMatchObject({ status: 303 });
    expect(cookies.options.get("mxi_csrf")).toMatchObject({
      httpOnly: true,
      secure: false,
    });
    const locals = {} as App.Locals;
    await handle({
      event: { cookies, url, locals, request: new Request(url) },
      resolve: async () => new Response(),
    } as never);
    expect(locals.csrfToken).toBe("csrf-1");
    await expect(
      Promise.resolve(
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
      ),
    ).rejects.toMatchObject({ status: 303 });
    expect(seen.signouts).toHaveLength(1);
    expect(cookies.values.size).toBeLessThanOrEqual(1); // only the remembered locale, if any
  });
});

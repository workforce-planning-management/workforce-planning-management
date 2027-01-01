// @vitest-environment node
// The proxy exchanges a session once for a page's worth of calls, forgets the token when the API refuses
// it, and sign-out forgets it too (WPM-T264).

import { beforeEach, describe, expect, it } from "vitest";

import { GET } from "../../src/routes/api/proxy/[...path]/+server";
import { POST as signOut } from "../../src/routes/signout/+server";
import { tokens } from "../../src/lib/server/token-cache";

function token(exp: Date): string {
  const message = Buffer.from(JSON.stringify({ exp: exp.toISOString() }));
  return `v4.public.${Buffer.concat([message, Buffer.alloc(64, 1)]).toString("base64url")}`;
}

/** A fetch standing in for the authentication service and the API; it records what it was asked. */
function upstream(apiStatus = 200) {
  const seen = { exchanges: 0, bearers: [] as (string | null)[], signouts: 0 };
  const fetchStub = (async (url: string | URL, init?: RequestInit) => {
    const u = String(url);
    if (u.endsWith("/api/auth/token")) {
      seen.exchanges += 1;
      return Response.json({ token: token(new Date(Date.now() + 600_000)) });
    }
    if (u.endsWith("/api/auth/signout")) {
      seen.signouts += 1;
      return new Response(null, { status: 204 });
    }
    seen.bearers.push(new Headers(init?.headers).get("authorization"));
    return Response.json([], { status: apiStatus });
  }) as typeof fetch;
  return { seen, fetchStub };
}

function call(fetchStub: typeof fetch, sid: string, path = "workers") {
  const [routePath] = path.split("?");
  return GET({
    request: new Request(`http://app/api/proxy/${path}`),
    params: { path: routePath },
    url: new URL(`http://app/api/proxy/${path}`),
    locals: { sessionId: sid },
    fetch: fetchStub,
    getClientAddress: () => "203.0.113.9",
  } as never);
}

beforeEach(() => {
  tokens.forget("sid-1");
  tokens.forget("sid-2");
});

describe("the proxy and the token cache", () => {
  it("one page load of twenty calls exchanges once and sends the same bearer on each", async () => {
    const { seen, fetchStub } = upstream();
    await Promise.all(
      Array.from({ length: 20 }, (_, i) =>
        call(fetchStub, "sid-1", `workers?n=${i}`),
      ),
    );
    expect(seen.exchanges).toBe(1);
    expect(seen.bearers).toHaveLength(20);
    expect(new Set(seen.bearers).size).toBe(1);
    expect(seen.bearers[0]).toMatch(/^Bearer v4\.public\./);
  });

  it("a token the API refuses is exchanged again on the next call", async () => {
    const refused = upstream(401);
    await call(refused.fetchStub, "sid-2");
    await call(refused.fetchStub, "sid-2");
    expect(refused.seen.exchanges).toBe(2);
  });

  it("sign-out forgets the token", async () => {
    const { seen, fetchStub } = upstream();
    await call(fetchStub, "sid-1");
    expect(tokens.size).toBeGreaterThan(0);
    const cookies = { delete() {}, set() {}, get: () => undefined };
    await signOut({
      request: new Request("http://app/signout", {
        method: "POST",
        headers: { "sec-fetch-site": "same-origin" },
      }),
      locals: { sessionId: "sid-1" },
      cookies,
      fetch: fetchStub,
      url: new URL("http://app/signout"),
    } as never).catch(() => undefined); // it redirects by throwing
    const before = seen.exchanges;
    await call(fetchStub, "sid-1");
    expect(seen.exchanges).toBeGreaterThan(before);
  });
});

describe("the proxy's answer", () => {
  it("keeps the name a file is offered under", async () => {
    const { fetchStub } = upstream();
    const named = (async (url: string | URL, init?: RequestInit) => {
      const answer = await fetchStub(url, init);
      if (String(url).includes("/api/auth/")) return answer;
      return new Response("a,b\n", {
        headers: {
          "content-type": "text/csv",
          "content-disposition": 'attachment; filename="pay-gap.csv"',
        },
      });
    }) as typeof fetch;
    const answer = await call(named, "sid-1", "pay-gap/export");
    expect(answer.headers.get("content-disposition")).toBe(
      'attachment; filename="pay-gap.csv"',
    );
  });
});

describe("a sign-in service that cannot answer", () => {
  const exchangeAnswers = (status: number) => {
    const bearers: (string | null)[] = [];
    const fetchStub = (async (url: string | URL, init?: RequestInit) => {
      if (String(url).endsWith("/api/auth/token")) {
        return new Response(null, { status });
      }
      bearers.push(new Headers(init?.headers).get("authorization"));
      return Response.json([], { status: 401 });
    }) as typeof fetch;
    return { bearers, fetchStub };
  };

  it("is a failure of the service, not a sign-out", async () => {
    for (const status of [400, 404, 429, 500, 503]) {
      tokens.forget("sid-1");
      const { bearers, fetchStub } = exchangeAnswers(status);
      expect((await call(fetchStub, "sid-1")).status, String(status)).toBe(502);
      expect(bearers, String(status)).toHaveLength(0);
    }
  });

  it("is told apart from a session it refuses", async () => {
    for (const status of [401, 403]) {
      tokens.forget("sid-1");
      const { bearers, fetchStub } = exchangeAnswers(status);
      expect((await call(fetchStub, "sid-1")).status).toBe(401);
      expect(bearers).toEqual([null]);
    }
  });
});

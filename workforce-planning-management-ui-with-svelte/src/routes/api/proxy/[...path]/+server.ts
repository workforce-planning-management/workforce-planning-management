// BFF reverse proxy for workforce-planning-management API calls.
//
// The browser calls this same-origin proxy; the server forwards to the
// workforce-planning-management service. No token ever lives in browser JS: when a
// session cookie is present (WPM-T18 magic-link flow), the server
// exchanges it for a short-lived PASETO and injects the bearer here.
// The service enforces authentication by default (WPM-D52); only a service
// started with `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH=0` (a demo) accepts the unauthenticated
// forward, and then the exchange is simply not needed.
//
// `WORKFORCE_PLANNING_MANAGEMENT_API_URL` is the service ROOT (`http://localhost:1241`); the service
// serves its API under `/api/`, so `/api/proxy/workers` goes to `<root>/api/workers`.

import type { RequestHandler } from "./$types";
import { readBoundedBody } from "axa-sveltekit-bff";
import {
  WORKFORCE_PLANNING_MANAGEMENT_API_URL,
  WORKFORCE_PLANNING_MANAGEMENT_DEMO_API_URL,
  WORKFORCE_PLANNING_MANAGEMENT_PUBLIC_URL,
} from "#lib/server/config.js";

/** Maximum request body buffered by the BFF proxy (2 MiB, matching the API's JSON body limit). */
const MAX_PROXY_BODY_BYTES = 2 * 1024 * 1024;
import { demoMemberships, isDemoSession } from "#lib/server/demo.js";
import { exchangeToken } from "#lib/server/auth.js";
import { tokens } from "#lib/server/token-cache.js";
import {
  forwardHeaders,
  isSafeApiPath,
  redactProxyPath,
  safeUpstreamUrl,
} from "#lib/server/proxy.js";
import { checkBodyType, checkSameOrigin } from "#lib/server/same-origin.js";

function requestIdOf(headers: Headers): string {
  const incoming = headers.get("x-request-id");
  if (
    incoming &&
    incoming.length <= 128 &&
    /^[A-Za-z0-9\-_@]+$/.test(incoming)
  ) {
    return incoming;
  }
  return globalThis.crypto?.randomUUID?.() ?? "unknown";
}

function refuse(
  verdict: { status: number; code: string },
  requestId: string,
  method: string,
  path: string,
): Response {
  console.warn(
    `proxy refused ${requestId} ${method} ${redactProxyPath(path)}: ${verdict.code}`,
  );
  return new Response(JSON.stringify({ error: verdict.code }), {
    status: verdict.status,
    headers: {
      "content-type": "application/json",
      "x-request-id": requestId,
    },
  });
}

/** The service behind this one, or the one that signs people in, could not be reached or read. */
function unavailable(requestId: string): Response {
  return new Response(JSON.stringify({ error: "upstream_unavailable" }), {
    status: 502,
    headers: {
      "content-type": "application/json",
      "x-request-id": requestId,
    },
  });
}

const proxy: RequestHandler = async ({
  request,
  params,
  url,
  locals,
  fetch,
  getClientAddress,
}) => {
  const requestId = requestIdOf(request.headers);
  // A state-changing request must come from this site's own pages (WPM-R299). Before anything else, the demo path
  // included. The refusal logs the request id, method, and redacted path only, never a header.
  const origin = checkSameOrigin(
    request.method,
    request.headers,
    WORKFORCE_PLANNING_MANAGEMENT_PUBLIC_URL || url.origin,
  );
  if (!origin.ok)
    return refuse(origin, requestId, request.method, url.pathname);
  // Validate the path before buffering the body so bad paths cost neither memory nor a token exchange (WPM-T248).
  if (!isSafeApiPath(params.path)) {
    return new Response(JSON.stringify({ error: "bad_path" }), {
      status: 400,
      headers: {
        "content-type": "application/json",
        "x-request-id": requestId,
      },
    });
  }
  // The body is read once, bounded to MAX_PROXY_BODY_BYTES, so an oversized or wrong-type body costs no token exchange.
  let body: Uint8Array<ArrayBuffer> | null = null;
  if (request.method !== "GET" && request.method !== "HEAD") {
    body = await readBoundedBody(request, MAX_PROXY_BODY_BYTES);
    if (body === null) {
      return refuse(
        { status: 413, code: "payload_too_large" },
        requestId,
        request.method,
        url.pathname,
      );
    }
    const type = checkBodyType(
      request.headers.get("content-type"),
      body.byteLength,
    );
    if (!type.ok) return refuse(type, requestId, request.method, url.pathname);
  }
  // A demo session goes to the demo service (fictitious data, no authentication) and nowhere else; with
  // no demo configured it opens nothing.
  const demo = isDemoSession(locals.sessionId);
  if (demo && !WORKFORCE_PLANNING_MANAGEMENT_DEMO_API_URL) {
    return new Response(JSON.stringify({ error: "no_demo" }), {
      status: 401,
      headers: { "content-type": "application/json" },
    });
  }
  // Nothing at the authentication service says who the demo user is, so the memberships are made up here.
  if (
    demo &&
    request.method === "GET" &&
    (params.path === "me/organizations" ||
      params.path === "me/organizations/scope")
  ) {
    let memberships: Awaited<ReturnType<typeof demoMemberships>>;
    try {
      memberships = await demoMemberships(
        fetch,
        WORKFORCE_PLANNING_MANAGEMENT_DEMO_API_URL,
      );
    } catch {
      return unavailable(requestId);
    }
    return Response.json(
      params.path === "me/organizations"
        ? memberships
        : [...new Set(memberships.map((m) => m.organization_ref))],
    );
  }
  const base = demo
    ? WORKFORCE_PLANNING_MANAGEMENT_DEMO_API_URL
    : WORKFORCE_PLANNING_MANAGEMENT_API_URL;
  const target = safeUpstreamUrl(base, params.path, url.search);
  if (!target) {
    return new Response(JSON.stringify({ error: "bad_path" }), {
      status: 400,
      headers: {
        "content-type": "application/json",
        "x-request-id": requestId,
      },
    });
  }

  // Session → short-lived PASETO, server-side only (WPM-T18). Only the allow-listed headers go with it: never the
  // browser's cookie, its own authorization or its x-forwarded-for (WPM-T248); a plain idempotency key does (WPM-R132).
  // One exchange serves every call of a page until shortly before the token expires (WPM-T264).
  const sid = locals.sessionId && !demo ? locals.sessionId : null;
  let token: string | null;
  try {
    token = sid
      ? await tokens.get(sid, () =>
          exchangeToken(fetch, sid, locals.csrfToken ?? undefined),
        )
      : null;
  } catch {
    return unavailable(requestId);
  }
  let clientAddress: string | null = null;
  try {
    clientAddress = getClientAddress();
  } catch {
    // Some adapters and tests cannot say; the API then sees this server as the caller.
  }
  const headers = forwardHeaders(request.headers, { token, clientAddress });

  const init: RequestInit = { method: request.method, headers };
  if (body !== null) init.body = body;

  let upstream: Response;
  try {
    upstream = await fetch(target, init);
  } catch {
    return unavailable(requestId);
  }
  // A token the API refused is not kept: the next call exchanges again.
  if (upstream.status === 401 && sid) tokens.forget(sid);

  const responseHeaders = new Headers();
  for (const name of [
    "content-type",
    // The name a file is offered under: without it a download is saved as the last part of the address.
    "content-disposition",
    "etag",
    "payroll-revision",
    "idempotent-replayed",
    // The next page's signed cursor (WPM-T478). Its target is the service's path; the UI reads only its `cursor`.
    "link",
  ]) {
    const value = upstream.headers.get(name);
    if (value) responseHeaders.set(name, value);
  }
  return new Response(upstream.body, {
    status: upstream.status,
    headers: responseHeaders,
  });
};

export const GET = proxy;
export const POST = proxy;
export const PUT = proxy;
export const PATCH = proxy;
export const DELETE = proxy;

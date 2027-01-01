import type { Handle, HandleFetch } from "@sveltejs/kit/hooks";

// BFF entry point: read the httpOnly session cookie on every request
// and expose the opaque session id to server endpoints via `locals`.
// The browser never reads the cookie; only the SvelteKit server does,
// and only the server talks to the services (WPM-T18, per
// `agents/share/authentication-sessions.md`).
import { readCsrfToken, readSessionId } from "#lib/server/session.js";
import {
  AUTH_API_URL,
  WORKFORCE_PLANNING_MANAGEMENT_API_URL,
  WORKFORCE_PLANNING_MANAGEMENT_DEMO_API_URL,
} from "#lib/server/config.js";
import { isUpstream } from "#lib/server/upstream.js";
import { securityHeaders } from "#lib/security-headers.js";
import {
  isRtl,
  localePath,
  negotiateLocale,
  normaliseLocale,
  splitLocale,
} from "#lib/locales.js";

/** Cookie remembering the last locale, to pick one for an unprefixed visit. */
const LOCALE_COOKIE = "wpm-locale";

/** Paths that are never locale-prefixed: the BFF proxy, build assets, the
 *  CMS, and the server-only endpoints the identity flow redirects through. */
const UNPREFIXED = [
  "/api/",
  "/_app/",
  "/assets/",
  "/signin/sso",
  "/signout",
  "/verify",
];

function isUnprefixed(pathname: string): boolean {
  return (
    UNPREFIXED.some((p) => pathname.startsWith(p)) ||
    /\.[A-Za-z0-9]+$/.test(pathname)
  );
}

export const handle: Handle = async ({ event, resolve }) => {
  event.locals.sessionId = readSessionId(event.cookies, event.url);
  event.locals.csrfToken = readCsrfToken(event.cookies, event.url);

  const { pathname, search } = event.url;
  const { locale } = splitLocale(pathname);
  const pageRequest =
    event.request.method === "GET" || event.request.method === "HEAD";

  const remembered = normaliseLocale(event.cookies.get(LOCALE_COOKIE));
  const acceptLanguage = event.request.headers.get("accept-language");
  // A bare `/` with no remembered locale is left to the browser: the root
  // layout redirects by `navigator.languages` (see `routes/+layout.ts`).
  // Everything else unprefixed is sent to the remembered or negotiated locale.
  const browserDecides = pathname === "/" && remembered === null;
  if (!locale && pageRequest && !isUnprefixed(pathname) && !browserDecides) {
    const preferred = remembered ?? negotiateLocale(acceptLanguage);
    // Collapse repeated leading slashes so `//evil.example` stays a same-origin path.
    const safePath = pathname.replace(/^\/+/, "/");
    return withSecurityHeaders(
      new Response(null, {
        status: 302,
        headers: { location: `${localePath(preferred, safePath)}${search}` },
      }),
      securityHeaders(
        event.url,
        event.request.headers.get("x-forwarded-proto"),
        Boolean(event.locals.sessionId),
      ),
    );
  }
  if (locale) {
    event.cookies.set(LOCALE_COOKIE, locale, {
      path: "/",
      maxAge: 60 * 60 * 24 * 365,
      sameSite: "lax",
      httpOnly: false,
    });
  }

  const response = await resolve(event, {
    transformPageChunk: ({ html }) =>
      locale
        ? html
            .replace('lang="en"', `lang="${locale}"`)
            .replace("%dir%", isRtl(locale) ? "rtl" : "ltr")
        : html.replace("%dir%", "ltr").replace(
            "</head>",
            // Without JavaScript the browser cannot decide: the server's
            // `Accept-Language` pick is the fallback.
            browserDecides
              ? `<noscript><meta http-equiv="refresh" content="0;url=${localePath(negotiateLocale(acceptLanguage), "/")}"></noscript></head>`
              : "</head>",
          ),
  });
  return withSecurityHeaders(
    response,
    securityHeaders(
      event.url,
      event.request.headers.get("x-forwarded-proto"),
      Boolean(event.locals.sessionId),
    ),
  );
};

/**
 * A call from this server to the API or the authentication service goes out as a plain server call: no `Origin` naming
 * this site and none of the visitor's cookies, which SvelteKit's own `fetch` would add (WPM-T752, `upstream.ts`). Any
 * other request is left to SvelteKit.
 */
export const handleFetch: HandleFetch = ({ request, fetch }) =>
  isUpstream(request.url, [
    WORKFORCE_PLANNING_MANAGEMENT_API_URL,
    AUTH_API_URL,
    WORKFORCE_PLANNING_MANAGEMENT_DEMO_API_URL,
  ])
    ? globalThis.fetch(request)
    : fetch(request);

/** Add `headers` to `response`; a response whose headers are immutable (one
 *  passed straight through from `fetch`) is copied first. */
function withSecurityHeaders(
  response: Response,
  headers: Record<string, string>,
): Response {
  const apply = (target: Response) => {
    for (const [name, value] of Object.entries(headers)) {
      target.headers.set(name, value);
    }
    return target;
  };
  try {
    return apply(response);
  } catch {
    return apply(new Response(response.body, response));
  }
}

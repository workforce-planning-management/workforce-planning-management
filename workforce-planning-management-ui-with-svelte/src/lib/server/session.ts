// BFF server-side session helpers (never imported by browser code).
//
// The durable session lives in the authentication service; the browser
// holds only an opaque session id in the httpOnly `__Host-mxi_session`
// cookie (see `agents/share/authentication-sessions.md` §6). The SvelteKit
// server reads/sets that cookie and exchanges it for short-lived PASETO
// tokens server-side — the browser never sees a token.

import {
  CSRF_COOKIE as BFF_CSRF_COOKIE,
  SESSION_COOKIE as BFF_SESSION_COOKIE,
  cookieFromResponse,
  parseCookie,
} from "axa-sveltekit-bff";

/** The httpOnly session cookie name (host-locked via the `__Host-` prefix). */
export const SESSION_COOKIE: typeof BFF_SESSION_COOKIE = "__Host-mxi_session";

/**
 * The session's CSRF token, which the authentication service issues beside the session id and demands back, in
 * `x-csrf-token`, on every session exchange (WPM-T880). The service leaves its own copy readable; here it is kept
 * httpOnly, because only this server ever sends it.
 */
export const CSRF_COOKIE: typeof BFF_CSRF_COOKIE = "__Host-mxi_csrf";

/** Cookie attributes for `cookies.set` — httpOnly, Secure, host-locked. */
export const SESSION_COOKIE_OPTIONS = {
  path: "/",
  httpOnly: true,
  secure: true,
  sameSite: "lax",
} as const;

/** Extract `__Host-mxi_session` from a single `Set-Cookie` header line. */
export function parseSessionId(setCookie: string): string | null {
  return parseCookie(setCookie, SESSION_COOKIE);
}

/** Find the session id across all `Set-Cookie` lines of an upstream
 *  response (uses `getSetCookie()` where available). */
export function sessionIdFromResponse(response: Response): string | null {
  return cookieFromResponse(response, SESSION_COOKIE);
}

// ─── Plain http on this machine ─────────────────────────────────────────────
// `__Host-` needs `Secure`, and a `Secure` cookie set over `http://localhost` is kept by Chromium and
// Firefox but refused by Safari (WebKit), so on a local trial in Safari a sign-in appeared to do nothing:
// the server set the cookie, the browser dropped it, and the next page sent the visitor back to sign in.
// Only for a plain-http address on this machine, the session therefore also travels in a cookie without the
// prefix and without `Secure`. Anywhere else the host-locked cookie is the only one that counts, and a
// cookie of the other name is ignored.

/** The session cookie used on plain http on this machine. */
export const SESSION_COOKIE_LOCAL = "mxi_session";

/** The CSRF token's cookie on plain http on this machine. */
export const CSRF_COOKIE_LOCAL = "mxi_csrf";

/** The environments that may use the cookie that is not `Secure` on plain http (WPM-T688): named, never "anything but production". */
const LOCAL_ENVIRONMENTS = ["local", "development", "demo", "test"];

/**
 * Whether `url` is plain http on this machine **in an environment that says it is one** (`APP_ENV` is `local`, `development`, `demo` or
 * `test`), and not behind an https public address. An unset or other `APP_ENV` (`staging`, `production`) never gets the cookie that is not
 * `Secure`, even on a loopback address, so a deployment behind a local proxy with the variable forgotten fails closed.
 */
export function isLocalHttp(
  url: URL,
  options?: { appEnv?: string; publicUrl?: string },
): boolean {
  const appEnv = (options?.appEnv ?? globalThis.process?.env?.APP_ENV ?? "")
    .trim()
    .toLowerCase();
  if (!LOCAL_ENVIRONMENTS.includes(appEnv)) return false;
  const publicUrl = (
    options?.publicUrl ??
    globalThis.process?.env?.WORKFORCE_PLANNING_MANAGEMENT_PUBLIC_URL ??
    ""
  )
    .trim()
    .toLowerCase();
  if (publicUrl.startsWith("https://")) return false;
  return (
    url.protocol === "http:" &&
    ["localhost", "127.0.0.1", "[::1]"].includes(url.hostname)
  );
}

type CookieJar = {
  get(name: string): string | undefined;
  set(name: string, value: string, options: Record<string, unknown>): void;
  delete(name: string, options: Record<string, unknown>): void;
};

/** The session id the request carries, from the cookie that counts for its address. */
export function readSessionId(cookies: CookieJar, url: URL): string | null {
  const name = isLocalHttp(url) ? SESSION_COOKIE_LOCAL : SESSION_COOKIE;
  return cookies.get(name) ?? cookies.get(SESSION_COOKIE) ?? null;
}

/** The CSRF token the request carries, or `null`: a session opened without one sends none. */
export function readCsrfToken(cookies: CookieJar, url: URL): string | null {
  const name = isLocalHttp(url) ? CSRF_COOKIE_LOCAL : CSRF_COOKIE;
  return cookies.get(name) ?? cookies.get(CSRF_COOKIE) ?? null;
}

/**
 * Store a session id and its CSRF token, in the cookies that suit the address. A session without a token drops any
 * token kept from an earlier one.
 */
export function setSessionCookie(
  cookies: CookieJar,
  url: URL,
  id: string,
  csrfToken: string | null = null,
): void {
  const local = isLocalHttp(url);
  const options = local
    ? ({
        path: "/",
        httpOnly: true,
        secure: false,
        sameSite: "lax",
      } as const)
    : SESSION_COOKIE_OPTIONS;
  cookies.set(local ? SESSION_COOKIE_LOCAL : SESSION_COOKIE, id, options);
  const csrfName = local ? CSRF_COOKIE_LOCAL : CSRF_COOKIE;
  if (csrfToken) cookies.set(csrfName, csrfToken, options);
  else cookies.delete(csrfName, options);
}

/** Forget the session and its CSRF token, whichever cookies hold them. */
export function clearSessionCookie(cookies: CookieJar, url: URL): void {
  cookies.delete(SESSION_COOKIE, SESSION_COOKIE_OPTIONS);
  cookies.delete(CSRF_COOKIE, SESSION_COOKIE_OPTIONS);
  if (isLocalHttp(url)) {
    cookies.delete(SESSION_COOKIE_LOCAL, { path: "/" });
    cookies.delete(CSRF_COOKIE_LOCAL, { path: "/" });
  }
}

/** The CSRF token an upstream sign-in response set, if it set one. */
export function csrfTokenFromResponse(response: Response): string | null {
  return cookieFromResponse(response, CSRF_COOKIE);
}

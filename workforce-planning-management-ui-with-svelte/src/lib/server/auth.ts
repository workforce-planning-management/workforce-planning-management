// BFF server-side calls to the authentication service (never bundled into
// the browser). The SvelteKit server holds the session cookie and does all
// token handling here; the browser never sees an access token.
//
// Core auth-service calls and timeouts come from `axa-sveltekit-bff`; WPM
// adds optional `locale` on magic-link requests and its `/api/auth/sso/*`
// federation routes.

import {
  AUTH_PATIENCE_MS,
  AuthUnavailable,
  LINK_PATIENCE_MS,
  createAuthClient,
  within,
} from "axa-sveltekit-bff";
import { AUTH_API_URL } from "./config";
import { SESSION_COOKIE } from "./session";

export { AUTH_PATIENCE_MS, AuthUnavailable, LINK_PATIENCE_MS };

type FetchFn = typeof fetch;

const client = createAuthClient(() => AUTH_API_URL, {
  sessionCookie: SESSION_COOKIE,
});

/** Consume a magic-link token; returns the raw upstream response so the
 *  caller can read the `Set-Cookie` that establishes the session. */
export function verifyMagicLink(
  fetchFn: FetchFn,
  token: string,
): Promise<Response> {
  return client.verifyMagicLink(fetchFn, token);
}

/** Request a magic link for an existing account, telling the auth service
 *  to return to THIS app's `/verify` (per-app login). */
export async function requestMagicLink(
  fetchFn: FetchFn,
  email: string,
  returnUrl: string,
  locale?: string,
): Promise<boolean> {
  if (!locale) {
    return client.requestMagicLink(fetchFn, email, returnUrl);
  }
  const base = AUTH_API_URL.replace(/\/+$/, "");
  return within(LINK_PATIENCE_MS, async (signal) => {
    const res = await fetchFn(`${base}/api/auth/magic-link`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ email, locale, return_url: returnUrl }),
      signal,
    });
    return res.ok;
  });
}

/** Build the authentication service's SSO (Keycloak) start URL, telling it
 *  to return to THIS app's `/verify/sso` — same per-app `return_url`
 *  convention as {@link requestMagicLink}. WPM never talks to Keycloak
 *  directly; only the authentication service does. */
export function ssoStartUrl(returnUrl: string): string {
  const url = new URL(`${AUTH_API_URL}/api/auth/sso/start`);
  url.searchParams.set("return_url", returnUrl);
  return url.toString();
}

/** Exchange an SSO callback `code` for a session; returns the raw upstream
 *  response so the caller can read the `Set-Cookie`, mirroring
 *  {@link verifyMagicLink}. */
export function verifySso(fetchFn: FetchFn, code: string): Promise<Response> {
  const base = AUTH_API_URL.replace(/\/+$/, "");
  return within(LINK_PATIENCE_MS, (signal) =>
    fetchFn(`${base}/api/auth/sso/callback?code=${encodeURIComponent(code)}`, {
      signal,
    }),
  );
}

/** Exchange the opaque session id for a short-lived PASETO (server-to-
 *  server; sends the session as a `Cookie` header). `null` only when the
 *  service refuses the session (401 or 403): any other failed answer says
 *  nothing about who is signed in, and throws {@link AuthUnavailable}. */
export function exchangeToken(
  fetchFn: FetchFn,
  sid: string,
  csrf?: string | null,
): Promise<string | null> {
  const refusalsOnly: FetchFn = async (input, init) => {
    const res = await fetchFn(input, init);
    if (!res.ok && res.status !== 401 && res.status !== 403) {
      throw new AuthUnavailable(`it answered ${res.status}`, res.status);
    }
    return res;
  };
  return client.exchangeToken(refusalsOnly, sid, csrf);
}

/** Revoke the session server-side (best-effort) before the cookie clear. */
export function signout(
  fetchFn: FetchFn,
  sid: string,
  csrf?: string | null,
): Promise<void> {
  return client.signout(fetchFn, sid, csrf);
}

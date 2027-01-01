// SSO login entry point (BFF, Keycloak via the authentication service).
// A GET here has no page of its own — it immediately redirects to the
// authentication service's SSO start endpoint, which owns the whole
// Keycloak exchange; only it, never this app, talks to the identity
// provider directly. Mirrors the magic-link flow's `return_url`
// convention (`../+page.server.ts`): the authentication service brings
// the browser back to THIS app's own `/verify/sso`.

import type { RequestHandler } from "./$types";
import { ssoStartUrl } from "#lib/server/auth.js";
import { markSigninBegun } from "#lib/server/signin-state.js";
import { WORKFORCE_PLANNING_MANAGEMENT_PUBLIC_URL } from "#lib/server/config.js";

// SvelteKit's `redirect()` refuses an external address (the authentication service is another origin),
// so the 303 is returned as a plain response.
export const GET: RequestHandler = ({ url, cookies }) => {
  // Not a session: only that this browser began a sign-in, so its return is taken at once (WPM-D314).
  markSigninBegun(cookies, url);
  const origin = (
    WORKFORCE_PLANNING_MANAGEMENT_PUBLIC_URL || url.origin
  ).replace(/\/+$/, "");
  return new Response(null, {
    status: 303,
    headers: { location: ssoStartUrl(`${origin}/verify/sso`) },
  });
};

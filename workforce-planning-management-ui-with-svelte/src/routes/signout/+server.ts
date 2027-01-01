// Sign-out (BFF, WPM-T18): best-effort server-side session revocation
// at the authentication service, then clear the httpOnly cookie and
// send the browser home.

import type { RequestHandler } from "./$types";
import { redirect } from "@sveltejs/kit";
import { signout } from "#lib/server/auth.js";
import { WORKFORCE_PLANNING_MANAGEMENT_PUBLIC_URL } from "#lib/server/config.js";
import { tokens } from "#lib/server/token-cache.js";
import { isDemoSession } from "#lib/server/demo.js";
import { checkSameOrigin } from "#lib/server/same-origin.js";
import { clearSessionCookie } from "#lib/server/session.js";

export const POST: RequestHandler = async ({
  request,
  locals,
  cookies,
  fetch,
  url,
}) => {
  const verdict = checkSameOrigin(
    request.method,
    request.headers,
    WORKFORCE_PLANNING_MANAGEMENT_PUBLIC_URL || url.origin,
  );
  if (!verdict.ok) {
    return new Response(JSON.stringify({ error: verdict.code }), {
      status: verdict.status,
      headers: { "content-type": "application/json" },
    });
  }
  if (locals.sessionId && !isDemoSession(locals.sessionId)) {
    // Evict cached token immediately so concurrent requests cannot reuse it during upstream sign-out.
    tokens.forget(locals.sessionId);
    // Best effort: whatever the authentication service does, the visitor leaves.
    try {
      await signout(fetch, locals.sessionId, locals.csrfToken ?? undefined);
    } catch {
      // The cookie below is cleared regardless.
    }
  }
  clearSessionCookie(cookies, url);
  redirect(303, "/");
};

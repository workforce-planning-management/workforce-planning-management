// BFF verify flow (server-side; the credential never reaches the
// browser, WPM-T18). The emailed magic link lands at `/verify?token=…`;
// the SvelteKit server exchanges the single-use token at the
// authentication service and re-hosts the resulting opaque session id
// as an httpOnly cookie on THIS origin, then redirects home. No access
// token is ever exposed to client JS, localStorage, or a URL fragment.

import type { Actions, PageServerLoad } from "./$types";
import { redirect, type Cookies } from "@sveltejs/kit";
import {
  setSessionCookie,
  sessionIdFromResponse,
  csrfTokenFromResponse,
} from "#lib/server/session.js";
import { verifyMagicLink } from "#lib/server/auth.js";
import { endpointTitle } from "#lib/title.js";
import {
  forgetSigninBegun,
  signinBegunHere,
} from "#lib/server/signin-state.js";

// `page.data.title` convention (see `../+layout.svelte`): mirrors this
// route's own <svelte:head><title> so SharePicker gets the right title
// without reading the DOM.

/** Spend the single-use token and take up the session it opens. */
async function finish(
  url: URL,
  fetch: typeof globalThis.fetch,
  cookies: Cookies,
  token: string,
) {
  // A network-level failure (the authentication service unreachable,
  // timed out, DNS failure, connection reset, …) is a different failure
  // mode from a token the service actively rejected: `fetch` throws
  // rather than resolving with a non-ok `Response`. Uncaught, that
  // propagates out of `load` and SvelteKit renders its generic 500
  // error page instead of this route's own friendly UI — the same class
  // of bug place-front-end's T-26 found and fixed, ported here. Caught
  // so the visitor sees an honest "try again" message instead, distinct
  // from "this link is invalid or has expired" (which would misattribute
  // the problem to the token when the real cause is the service being
  // unreachable).
  let upstream: Response;
  try {
    upstream = await verifyMagicLink(fetch, token);
  } catch {
    return { error: "serviceUnavailable" as const };
  }
  if (!upstream.ok) {
    return {
      error: "invalidToken" as const,
      title: await endpointTitle("titles.verify", url),
    };
  }
  const sid = sessionIdFromResponse(upstream);
  if (!sid) {
    return {
      error: "noSession" as const,
      title: await endpointTitle("titles.verify", url),
    };
  }
  setSessionCookie(cookies, url, sid, csrfTokenFromResponse(upstream));
  forgetSigninBegun(cookies, url);
  redirect(303, "/");
}

export const load: PageServerLoad = async ({ url, fetch, cookies }) => {
  const token = url.searchParams.get("token");
  if (!token) {
    return {
      error: "missingToken" as const,
      title: await endpointTitle("titles.verify", url),
    };
  }
  // A browser that did not ask to sign in is asked first, and nothing is spent until it says so (WPM-R299, WPM-D314).
  if (!signinBegunHere(cookies, url)) {
    return {
      confirm: true as const,
      title: await endpointTitle("titles.verify", url),
    };
  }
  return finish(url, fetch, cookies, token);
};

// The form on that question. SvelteKit refuses a form posted from another origin, so only this page's button reaches it.
export const actions: Actions = {
  default: async ({ url, fetch, cookies }) => {
    const token = url.searchParams.get("token");
    if (!token) return { error: "missingToken" as const };
    return finish(url, fetch, cookies, token);
  },
};

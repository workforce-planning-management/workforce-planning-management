// SSO callback (BFF, Keycloak via the authentication service). The
// browser lands here once the authentication service has completed the
// Keycloak exchange; `code` is a single-use grant it issued — this app
// never sees a Keycloak token. Mirrors `../+page.server.ts` (the
// sibling magic-link flow) exactly: same session-cookie handoff,
// different front door.

import type { Actions, PageServerLoad } from "./$types";
import { redirect, type Cookies } from "@sveltejs/kit";
import {
  setSessionCookie,
  sessionIdFromResponse,
  csrfTokenFromResponse,
} from "#lib/server/session.js";
import { verifySso } from "#lib/server/auth.js";
import { endpointTitle } from "#lib/title.js";
import {
  forgetSigninBegun,
  signinBegunHere,
} from "#lib/server/signin-state.js";

// `page.data.title` convention (see `../../+layout.svelte`): mirrors this
// route's own <svelte:head><title> so SharePicker gets the right title
// without reading the DOM.

/** Spend the single-use code and take up the session it opens. */
async function finish(
  url: URL,
  fetch: typeof globalThis.fetch,
  cookies: Cookies,
  code: string,
) {
  // See `../+page.server.ts` for why a network-level failure is caught
  // separately from an upstream-rejected code.
  let upstream: Response;
  try {
    upstream = await verifySso(fetch, code);
  } catch {
    return { error: "serviceUnavailable" as const };
  }
  if (!upstream.ok) {
    return {
      error: "invalidToken" as const,
      title: await endpointTitle("titles.verifySso", url),
    };
  }
  const sid = sessionIdFromResponse(upstream);
  if (!sid) {
    return {
      error: "noSession" as const,
      title: await endpointTitle("titles.verifySso", url),
    };
  }
  setSessionCookie(cookies, url, sid, csrfTokenFromResponse(upstream));
  forgetSigninBegun(cookies, url);
  redirect(303, "/");
}

export const load: PageServerLoad = async ({ url, fetch, cookies }) => {
  const code = url.searchParams.get("code");
  if (!code) {
    return {
      error: "missingToken" as const,
      title: await endpointTitle("titles.verifySso", url),
    };
  }
  // A browser that did not ask to sign in is asked first, and nothing is spent until it says so (WPM-R299, WPM-D314).
  if (!signinBegunHere(cookies, url)) {
    return {
      confirm: true as const,
      title: await endpointTitle("titles.verifySso", url),
    };
  }
  return finish(url, fetch, cookies, code);
};

// The form on that question. SvelteKit refuses a form posted from another origin, so only this page's button reaches it.
export const actions: Actions = {
  default: async ({ url, fetch, cookies }) => {
    const code = url.searchParams.get("code");
    if (!code) return { error: "missingToken" as const };
    return finish(url, fetch, cookies, code);
  },
};

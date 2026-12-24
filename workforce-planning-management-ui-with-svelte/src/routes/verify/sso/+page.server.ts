// SSO callback (BFF, Keycloak via the authentication service). The
// browser lands here once the authentication service has completed the
// Keycloak exchange; `code` is a single-use grant it issued — this app
// never sees a Keycloak token. Mirrors `../+page.server.ts` (the
// sibling magic-link flow) exactly: same session-cookie handoff,
// different front door.

import type { PageServerLoad } from "./$types";
import { redirect } from "@sveltejs/kit";
import {
  setSessionCookie,
  sessionIdFromResponse,
} from "#lib/server/session.js";
import { verifySso } from "#lib/server/auth.js";
import { endpointTitle } from "#lib/title.js";

// `page.data.title` convention (see `../../+layout.svelte`): mirrors this
// route's own <svelte:head><title> so SharePicker gets the right title
// without reading the DOM.

export const load: PageServerLoad = async ({ url, fetch, cookies }) => {
  const code = url.searchParams.get("code");
  if (!code) {
    return {
      error: "missingToken" as const,
      title: await endpointTitle("titles.verifySso", url),
    };
  }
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
  setSessionCookie(cookies, url, sid);
  redirect(303, "/");
};

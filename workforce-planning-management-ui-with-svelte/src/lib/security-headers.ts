// Security response headers for every page and BFF response (WPM-R73).
//
// Baseline headers and HTTPS detection come from `axa-sveltekit-bff`;
// WPM layers its 2-year HSTS, `/admin` popup COOP, `/api/` sandbox CSP,
// and authenticated `Cache-Control: no-store` rules on top.
// The page content security policy itself comes from `kit.csp` in `vite.config.ts`.

import { SECURITY_HEADERS, isHttps } from "axa-sveltekit-bff";

const BASELINE_LOWERCASE: Readonly<Record<string, string>> = Object.fromEntries(
  Object.entries(SECURITY_HEADERS).map(([k, v]) => [k.toLowerCase(), v]),
);

/** The headers to add to a response for `url`. `forwardedProto` is the
 *  `x-forwarded-proto` request header a TLS-terminating proxy sets.
 *  When `hasSession` is true, responses are marked `Cache-Control: no-store`. */
export function securityHeaders(
  url: URL,
  forwardedProto: string | null,
  hasSession = false,
): Record<string, string> {
  const headers: Record<string, string> = { ...BASELINE_LOWERCASE };
  if (isHttps(url, forwardedProto)) {
    headers["strict-transport-security"] =
      "max-age=63072000; includeSubDomains";
  }
  // The content manager signs in through a popup, and `same-origin` severs the
  // popup's link back to the opener; `same-origin-allow-popups` keeps that
  // working while still isolating everything else.
  if (/(^|\/)admin(\/|$)/.test(url.pathname)) {
    headers["cross-origin-opener-policy"] = "same-origin-allow-popups";
  }
  // The BFF proxy carries personal data and serves raw upstream responses: never cache and never allow script execution.
  if (url.pathname.startsWith("/api/")) {
    headers["cache-control"] = "no-store";
    headers["content-security-policy"] =
      "default-src 'none'; frame-ancestors 'none'; sandbox";
  }
  // Authentication callbacks, SvelteKit data endpoints, and authenticated pages must not be cached by shared caches.
  if (
    hasSession ||
    url.pathname.endsWith("/__data.json") ||
    /(^|\/)(verify|signin|signout)(\/|$)/.test(url.pathname)
  ) {
    headers["cache-control"] = "no-store";
  }
  return headers;
}

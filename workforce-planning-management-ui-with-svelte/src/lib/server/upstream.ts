/**
 * Which outgoing requests are this server's own calls to the services behind it (WPM-T752).
 *
 * SvelteKit's server-side `fetch` treats a call made while answering a page as if the browser had made it: it adds an
 * `Origin` header naming this site to every request that is not a `GET` or `HEAD`, and may pass the visitor's cookies to a
 * host under this site's name. Neither belongs on a call from this server to the API or the authentication service. The
 * API reads an `Origin` as a browser's and refuses one it does not list, so every save was refused wherever the two
 * addresses differ and the API allows no browser origin, as in the container demo. The proof that a request is this
 * site's own is made here, before anything is forwarded (`same-origin.ts`); what goes upstream is a plain server call.
 */

/** The origin of `url`, or `null` when it does not parse or is not http(s). */
function originOf(url: string): string | null {
  try {
    const parsed = new URL(url);
    if (parsed.protocol !== "http:" && parsed.protocol !== "https:")
      return null;
    return parsed.origin;
  } catch {
    return null;
  }
}

/**
 * Whether `requestUrl` goes to one of the configured service addresses. Compared by origin (scheme, host and port), so a
 * look-alike host or another port on the same host is not a service. A blank or unreadable address matches nothing.
 */
export function isUpstream(
  requestUrl: string,
  bases: readonly (string | null | undefined)[],
): boolean {
  const target = originOf(requestUrl);
  if (target === null) return false;
  return bases.some((base) => {
    if (!base) return false;
    return originOf(base) === target;
  });
}

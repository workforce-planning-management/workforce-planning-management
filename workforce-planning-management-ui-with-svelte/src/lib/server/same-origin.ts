// Proof that a state-changing request came from this site's own pages (WPM-R299, WPM-D238).
//
// The session cookie is `SameSite=Lax`, which is a second layer only: a host on the same site is not the same
// origin, and some browsers send no Fetch Metadata. So the API proxy asks for proof. Pure: no framework, no clock.

/** What the check decides. A refusal carries the status and a code that names no header value. */
export type OriginVerdict =
  | { ok: true }
  | {
      ok: false;
      status: 403 | 415;
      code: "not_same_origin" | "unsupported_media_type";
    };

const SAFE_METHODS = new Set(["GET", "HEAD"]);

/** The origin of an address, or null when it is not one (`null`, a path, garbage). */
function originOf(value: string | null): string | null {
  if (value === null) return null;
  try {
    const { origin } = new URL(value);
    return origin === "null" ? null : origin;
  } catch {
    return null;
  }
}

/**
 * Whether a request may change something. `GET` and `HEAD` always pass (they change nothing). Any other method needs
 * `Sec-Fetch-Site: same-origin`; where the browser sends no Fetch Metadata, an `Origin` equal to `ownOrigin`. Both
 * missing is a refusal: a script that is not a browser calls the API with a bearer token, not this proxy.
 */
export function checkSameOrigin(
  method: string,
  headers: Headers,
  ownOrigin: string,
): OriginVerdict {
  if (SAFE_METHODS.has(method.toUpperCase())) return { ok: true };
  const fetchSite = headers.get("sec-fetch-site");
  const refuse: OriginVerdict = {
    ok: false,
    status: 403,
    code: "not_same_origin",
  };
  if (fetchSite !== null)
    return fetchSite === "same-origin" ? { ok: true } : refuse;
  const own = originOf(ownOrigin);
  const origin = originOf(headers.get("origin"));
  return own !== null && origin === own ? { ok: true } : refuse;
}

/** A body must be JSON; an empty body needs no type. A parameter such as `; charset=utf-8` is fine. */
export function checkBodyType(
  contentType: string | null,
  bodyLength: number,
): OriginVerdict {
  if (bodyLength === 0) return { ok: true };
  const type = (contentType ?? "").split(";")[0]?.trim().toLowerCase();
  return type === "application/json"
    ? { ok: true }
    : { ok: false, status: 415, code: "unsupported_media_type" };
}

// What the API proxy passes on (WPM-T248): an allow-list of request headers, and only paths under `/api/`.

import { isIdempotencyKey } from "#lib/idempotency.js";

/** The browser's request headers the API may see. Everything else stays here. */
const FORWARDED = ["accept", "content-type", "if-none-match"] as const;

/**
 * The headers to send to the API for a browser request: the allow-list, a plain idempotency key, the API version,
 * the caller's address as this server sees it, and the bearer only if `token` is given. A browser's own
 * `authorization`, cookie or `x-forwarded-for` is never passed on.
 */
export function forwardHeaders(
  incoming: Headers,
  options: { token?: string | null; clientAddress?: string | null } = {},
): Headers {
  const headers = new Headers();
  for (const name of FORWARDED) {
    const value = incoming.get(name);
    if (value !== null) headers.set(name, value);
  }
  const key = incoming.get("idempotency-key");
  if (key !== null && isIdempotencyKey(key))
    headers.set("idempotency-key", key);
  headers.set("accepts-version", "1.0");
  if (options.clientAddress)
    headers.set("x-forwarded-for", options.clientAddress);
  if (options.token) headers.set("authorization", `Bearer ${options.token}`);
  return headers;
}

function hasControlChar(value: string): boolean {
  for (let i = 0; i < value.length; i += 1) {
    const code = value.charCodeAt(i);
    if (code <= 0x1f || code === 0x7f) return true;
  }
  return false;
}

/** Whether a proxied path stays under `/api/`: no empty, `.` or `..` segment, no backslash, and no `?`, `#`, `%`, or control characters. */
export function isSafeApiPath(path: string): boolean {
  if (/[\\?#%]/.test(path) || hasControlChar(path)) return false;
  return path
    .split("/")
    .every((segment) => segment !== "" && segment !== "." && segment !== "..");
}

/**
 * Build the upstream API URL for a validated `path`, re-encoding each segment and
 * verifying the resolved URL remains under `<base>/api/`. Returns `null` if unsafe.
 */
export function safeUpstreamUrl(
  base: string,
  path: string,
  search: string,
): string | null {
  if (!isSafeApiPath(path)) return null;
  try {
    const root = new URL(base.trim().replace(/\/+$/, "") + "/api/");
    const encoded = path
      .split("/")
      .map((s) => encodeURIComponent(s))
      .join("/");
    const resolved = new URL(encoded + search, root);
    if (
      resolved.origin !== root.origin ||
      !resolved.pathname.startsWith(root.pathname)
    ) {
      return null;
    }
    return resolved.toString();
  } catch {
    return null;
  }
}

/** Redact non-plain-word path segments (UUIDs, numbers, URNs) before logging (WPM-R122, WPM-R299). */
export function redactProxyPath(pathname: string): string {
  const plain = (segment: string) =>
    segment.length <= 40 && /^[a-z][a-z-]*$/.test(segment);
  const parts = pathname
    .split("/")
    .filter((s) => s.length > 0)
    .map((s) => (plain(s) ? s : "{}"));
  return `/${parts.join("/")}`;
}

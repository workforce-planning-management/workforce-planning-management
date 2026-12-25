// Minimal typed fetch wrapper over the BFF proxy.

import { API_BASE_URL } from "#lib/config.js";
import { Actions } from "./actions";

/** Error carrying the upstream status + parsed body, for page handling. */
export class ApiError extends Error {
  status: number;
  body: unknown;
  constructor(status: number, body: unknown) {
    // RFC 9457: `detail` says what went wrong this time (WPM-R238).
    const detail =
      typeof body === "object" && body !== null && "detail" in body
        ? String((body as { detail: unknown }).detail)
        : `API error ${status}`;
    super(detail);
    this.status = status;
    this.body = body;
  }
}

/** Methods that do not change anything, so need no idempotency key. */
const SAFE_METHODS = new Set(["GET", "HEAD", "OPTIONS"]);

/**
 * Money crosses JSON as a number. Every `*_minor` value must therefore stay
 * within JavaScript's exact-integer range on writes and reads (WPM-D206).
 */
export function assertExactMinorUnits(value: unknown): void {
  if (Array.isArray(value)) {
    value.forEach(assertExactMinorUnits);
    return;
  }
  if (typeof value !== "object" || value === null) return;
  for (const [key, item] of Object.entries(value)) {
    if (key.endsWith("_minor") && item !== null && !exactMinor(item)) {
      throw new RangeError(`${key} is outside the exact JSON integer range`);
    }
    assertExactMinorUnits(item);
  }
}

/**
 * A `*_minor` value is a safe integer, or (as the service's boundary allows) a typed wrapper of one, such as
 * `{ "status": "shown", "value": 123 }` for an aggregate that may be withheld: then every number inside it must be a
 * safe integer.
 */
function exactMinor(item: unknown): boolean {
  if (typeof item === "number") return Number.isSafeInteger(item);
  if (typeof item === "object" && item !== null) return exactWithin(item);
  return false;
}

/** Inside a wrapper: a number must be a safe integer; anything else is checked for numbers in turn. */
function exactWithin(inner: unknown): boolean {
  if (typeof inner === "number") return Number.isSafeInteger(inner);
  if (Array.isArray(inner)) return inner.every(exactWithin);
  if (typeof inner === "object" && inner !== null)
    return Object.values(inner).every(exactWithin);
  return true;
}

/**
 * A fresh key for one user action (WPM-R132): a random UUID, or, where
 * `crypto.randomUUID` is missing (an insecure context), 128 random bits in
 * hexadecimal. The key names the *action*, not the request, so a retry of
 * the same action must pass the same key back in.
 */
export function newIdempotencyKey(): string {
  const c = globalThis.crypto;
  if (typeof c?.randomUUID === "function") return c.randomUUID();
  const bytes = new Uint8Array(16);
  c.getRandomValues(bytes);
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}

/** The writes of this browser tab. The server keeps none: it would share one person's keys and answers with another's. */
export const actions = new Actions(newIdempotencyKey);

interface Init {
  method?: string;
  body?: unknown;
  fetch?: typeof fetch;
  idempotencyKey?: string;
}

/**
 * One request. In the browser, a write with no key of its own is an action done once: a second press while it is under way shares its
 * answer, and pressing again after a failure repeats it under its first key (WPM-T778).
 */
function send<T>(
  path: string,
  init?: Init,
): Promise<{ parsed: T; response: Response }> {
  const method = (init?.method ?? "GET").toUpperCase();
  if (
    SAFE_METHODS.has(method) ||
    init?.idempotencyKey !== undefined ||
    init?.fetch !== undefined ||
    typeof document === "undefined"
  )
    return request<T>(path, init);
  const action = [method, path, JSON.stringify(init?.body)].join("\n");
  return actions.once(action, (idempotencyKey) =>
    request<T>(path, { ...init, idempotencyKey }),
  );
}

/** The one request: the parsed body and the response, for a caller that wants its headers. */
async function request<T>(
  path: string,
  init?: Init,
): Promise<{ parsed: T; response: Response }> {
  const doFetch = init?.fetch ?? fetch;
  const url = `${API_BASE_URL}${path}`;
  const method = (init?.method ?? "GET").toUpperCase();
  const headers: Record<string, string> = {};
  if (init?.body !== undefined) headers["content-type"] = "application/json";
  if (!SAFE_METHODS.has(method)) {
    headers["idempotency-key"] = init?.idempotencyKey ?? newIdempotencyKey();
  }
  if (init?.body !== undefined) assertExactMinorUnits(init.body);
  const response = await doFetch(url, {
    method,
    headers,
    body: init?.body !== undefined ? JSON.stringify(init.body) : undefined,
  });
  const text = await response.text();
  let parsed: unknown = null;
  if (text) {
    try {
      parsed = JSON.parse(text);
    } catch {
      if (!response.ok) throw new ApiError(response.status, null);
      throw new SyntaxError("API returned non-JSON response");
    }
  }
  if (!response.ok) throw new ApiError(response.status, parsed);
  assertExactMinorUnits(parsed);
  return { parsed: parsed as T, response };
}

/**
 * Perform one JSON request against the proxy; throws [`ApiError`] on non-2xx.
 *
 * A request that changes something (anything but GET, HEAD and OPTIONS) is
 * sent with an `Idempotency-Key` header so that a repeat of the same action
 * (a double click, a retry after a dropped connection) can be recognised.
 * In the browser the same request again is taken as that repeat (see [`Actions`]);
 * pass `idempotencyKey` to say so yourself.
 */
export async function api<T>(
  path: string,
  init?: Parameters<typeof send>[1],
): Promise<T> {
  return (await send<T>(path, init)).parsed;
}

/**
 * One page of a collection (WPM-T478): its rows, and the cursor of the next page from the service's `Link: <...>;
 * rel="next"`, or `null` on the last page. There is no total: a total would count rows the caller may not see.
 */
export type Page<T> = {
  items: T[];
  /** The signed `cursor` to send for the next page, opaque to the UI; `null` when no more rows follow. */
  next: string | null;
};

/** The `cursor` of a `Link` header's `rel="next"` target, or `null` when there is none. */
export function nextCursor(link: string | null): string | null {
  if (!link) return null;
  // Each link is `<target>` then its parameters up to the next `<`; a target may hold commas (`?fields=a,b`).
  for (const [, target = "", params = ""] of link.matchAll(
    /<([^>]*)>([^<]*)/g,
  )) {
    if (!/;\s*rel\s*=\s*"?next"?(?=[\s;,]|$)/.test(params)) continue;
    const query = target.split("?")[1] ?? "";
    const cursor = new URLSearchParams(query).get("cursor");
    if (cursor) return cursor;
  }
  return null;
}

/** Keep a response header alongside the exact representation it describes. */
export async function apiWithHeader<T>(
  path: string,
  name: string,
  init?: { fetch?: typeof fetch },
) {
  const { parsed, response } = await send<T>(path, init);
  return { body: parsed, header: response.headers.get(name) };
}

/** A GET of a paged answer whose body is not a bare list: the body and the next page's cursor. */
export async function apiBodyPage<B>(
  path: string,
  init?: { fetch?: typeof fetch },
): Promise<{ body: B; next: string | null }> {
  const { parsed, response } = await send<B>(path, init);
  return { body: parsed, next: nextCursor(response.headers.get("link")) };
}

/** A GET of a paged list: the rows and the next page's cursor. */
export async function apiPage<T>(
  path: string,
  init?: { fetch?: typeof fetch },
): Promise<Page<T>> {
  const { parsed, response } = await send<T[]>(path, init);
  return { items: parsed, next: nextCursor(response.headers.get("link")) };
}

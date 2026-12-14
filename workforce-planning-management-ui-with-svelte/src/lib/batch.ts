// One read for many items, joined back to the list it answers (WPM-T722). The screen holds a list (plans, surveys,
// cutovers) and asks once for what it shows about all of them. The answer is joined to the list by pid, in the list's
// order. An item the answer leaves out is not known: `null`, never an empty or a zero figure.

import { ApiError } from "#lib/api/client.js";

/** An item with what was read for it; `null` where nothing was, which is "not known". */
export type Joined<T, R> = { item: T; value: R | null };

/**
 * Each item of `items`, in order, with the entry of `answers` that carries its pid. Entries for something not in the
 * list are left out; an entry that is not an object, or names no pid, is not read; the first of two entries for one pid
 * is the one kept.
 */
export function joinByPid<T, R>(
  items: readonly T[],
  answers: readonly R[] | null | undefined,
  itemPid: (item: T) => string,
  answerPid: (answer: R) => unknown,
): Joined<T, R>[] {
  const byPid = new Map<string, R>();
  for (const answer of Array.isArray(answers) ? answers : []) {
    if (typeof answer !== "object" || answer === null) continue;
    let pid: unknown;
    try {
      pid = answerPid(answer);
    } catch {
      continue;
    }
    if (typeof pid === "string" && pid !== "" && !byPid.has(pid))
      byPid.set(pid, answer);
  }
  return items.map((item) => ({
    item,
    value: byPid.get(itemPid(item)) ?? null,
  }));
}

/**
 * Whether a failed read says the route is not there: a service from before the batch reads answers 404, or 405 where
 * the path is taken for another route's (`/cutovers/readiness` reads as `/cutovers/{pid}`, which has no GET). Then the
 * screen falls back to one bounded read per item. Any other failure is a failure, and is shown.
 */
export function routeMissing(cause: unknown): boolean {
  return (
    cause instanceof ApiError && (cause.status === 404 || cause.status === 405)
  );
}

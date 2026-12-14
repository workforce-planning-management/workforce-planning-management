// Reads for a list of items, a few at a time (WPM-T722). Where a screen must still ask once per item, it asks for at
// most `limit` at once, keeps the answers in the items' order, and keeps each failure beside its item: a read that failed
// is said to have failed, never dropped as though the item were not there.

/** How many per-item reads a screen has in flight at once. */
export const READ_LIMIT = 4;

/**
 * Run `work` for every item, at most `limit` at a time. Resolves, never rejects, with one settled result per item, in
 * the items' order. A `limit` that is not a whole number of at least one is read as one.
 */
export async function settleBounded<T, R>(
  items: readonly T[],
  work: (item: T, index: number) => Promise<R>,
  limit: number = READ_LIMIT,
): Promise<PromiseSettledResult<R>[]> {
  const out = new Array<PromiseSettledResult<R>>(items.length);
  const lanes = Math.min(
    items.length,
    Number.isInteger(limit) && limit >= 1 ? limit : 1,
  );
  let next = 0;
  const lane = async () => {
    while (next < items.length) {
      const index = next++;
      try {
        // `work` may throw before it returns a promise; that is a failed read of this item too.
        out[index] = {
          status: "fulfilled",
          value: await work(items[index] as T, index),
        };
      } catch (reason) {
        out[index] = { status: "rejected", reason };
      }
    }
  };
  await Promise.all(Array.from({ length: lanes }, lane));
  return out;
}

/** Each item with what was read for it; `null` where the read failed, which is "not known", never "none". */
export async function readEach<T, R>(
  items: readonly T[],
  work: (item: T, index: number) => Promise<R>,
  limit: number = READ_LIMIT,
): Promise<Array<{ item: T; value: R | null }>> {
  const settled = await settleBounded(items, work, limit);
  return items.map((item, i) => {
    const result = settled[i];
    return {
      item,
      value: result?.status === "fulfilled" ? result.value : null,
    };
  });
}

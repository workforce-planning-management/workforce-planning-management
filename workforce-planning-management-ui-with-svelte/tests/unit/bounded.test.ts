// @vitest-environment node
// Per-item reads, a few at a time (WPM-T722).
import { describe, expect, it } from "vitest";
import { READ_LIMIT, readEach, settleBounded } from "../../src/lib/bounded";

/** Work that records how many calls were in flight at once, and finishes in a scrambled order. */
function tracked() {
  const state = { running: 0, most: 0, started: [] as number[] };
  const work = async (n: number) => {
    state.started.push(n);
    state.running += 1;
    state.most = Math.max(state.most, state.running);
    // No timer: a different number of turns for each item, so the reads overlap and finish out of order.
    for (let turn = 0; turn < (7 - (n % 7)) * 3; turn++)
      await Promise.resolve();
    state.running -= 1;
    if (n % 5 === 3) throw new Error(`no ${n}`);
    return n * 10;
  };
  return { state, work };
}

describe("bounded reads", () => {
  it("answers an empty list with an empty list, and starts nothing", async () => {
    const { state, work } = tracked();
    expect(await settleBounded([], work)).toEqual([]);
    expect(state.started).toEqual([]);
  });

  it("never has more than the limit in flight, and reads every item once", async () => {
    const { state, work } = tracked();
    const items = Array.from({ length: 23 }, (_, i) => i);
    const out = await settleBounded(items, work);
    expect(READ_LIMIT).toBe(4);
    expect(state.most).toBe(4);
    expect([...state.started].sort((a, b) => a - b)).toEqual(items);
    expect(out).toHaveLength(23);
  });

  it("keeps the items' order whatever order the reads finish in", async () => {
    const { work } = tracked();
    const out = await settleBounded([0, 1, 2, 4, 5, 6], work, 3);
    expect(out).toEqual(
      [0, 10, 20, 40, 50, 60].map((value) => ({ status: "fulfilled", value })),
    );
  });

  it("keeps a failure beside its item, and goes on with the rest", async () => {
    const { work } = tracked();
    const out = await settleBounded([1, 3, 2, 8, 4], work, 2);
    expect(out.map((r) => r.status)).toEqual([
      "fulfilled",
      "rejected",
      "fulfilled",
      "rejected",
      "fulfilled",
    ]);
    expect((out[1] as PromiseRejectedResult).reason).toEqual(new Error("no 3"));
    expect((out[4] as PromiseFulfilledResult<number>).value).toBe(40);
  });

  it("counts work that throws before it returns a promise as a failed read", async () => {
    const out = await settleBounded([1, 2], (n) => {
      if (n === 1) throw new Error("at once");
      return Promise.resolve(n);
    });
    expect(out.map((r) => r.status)).toEqual(["rejected", "fulfilled"]);
  });

  it("reads one at a time when the limit is not a whole number of at least one", async () => {
    for (const limit of [0, -2, 1.5, Number.NaN]) {
      const { state, work } = tracked();
      const out = await settleBounded([0, 1, 2], work, limit);
      expect(state.most).toBe(1);
      expect(out).toHaveLength(3);
    }
  });

  it("uses no more lanes than there are items", async () => {
    const { state, work } = tracked();
    await settleBounded([0, 1], work, 10);
    expect(state.most).toBe(2);
  });

  it("pairs each item with its value, and a failed read with null, not with nothing", async () => {
    const { work } = tracked();
    expect(await readEach([1, 3, 2], work)).toEqual([
      { item: 1, value: 10 },
      { item: 3, value: null },
      { item: 2, value: 20 },
    ]);
    expect(await readEach([], work)).toEqual([]);
  });
});

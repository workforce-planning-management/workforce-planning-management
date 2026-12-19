// @vitest-environment node
// The people a picker offers (WPM-T721): the first page, whether more follow, and the next page on request.
import { describe, expect, it } from "vitest";
import type { Worker } from "../../src/lib/api/types";
import type { PageReader } from "../../src/lib/paged";
import { createPeople } from "../../src/lib/people.svelte";

const person = (n: number) =>
  ({ pid: `w${n}`, display_name: `Person ${n}` }) as unknown as Worker;

/** Three people, two to a page; `fail` makes the second page fail. */
const service =
  (state: { fail: boolean; asked: (string | null)[] }): PageReader<Worker> =>
  async (_limit, cursor) => {
    state.asked.push(cursor);
    if (cursor === null) return { items: [person(1), person(2)], next: "C2" };
    if (state.fail) throw new Error("no");
    return { items: [person(3)], next: null };
  };

describe("the people a picker offers", () => {
  it("holds the first page and says more follow", async () => {
    const people = createPeople({}, service({ fail: false, asked: [] }));
    expect((await people.load()).map((w) => w.pid)).toEqual(["w1", "w2"]);
    expect(people.more).toBe(true);
  });

  it("adds the next page, and then holds everyone", async () => {
    const state = { fail: false, asked: [] as (string | null)[] };
    const people = createPeople({}, service(state));
    await people.load();
    expect((await people.showMore()).map((w) => w.pid)).toEqual([
      "w1",
      "w2",
      "w3",
    ]);
    expect(people.more).toBe(false);
    expect(people.moreError).toBeNull();
    // A later read keeps both pages rather than falling back to the first.
    state.asked.length = 0;
    expect((await people.load()).length).toBe(3);
    expect(state.asked).toEqual([null, "C2"]);
  });

  it("keeps the people it has, and still says more follow, when the next page fails", async () => {
    const state = { fail: true, asked: [] as (string | null)[] };
    const people = createPeople({}, service(state));
    await people.load();
    expect((await people.showMore()).map((w) => w.pid)).toEqual(["w1", "w2"]);
    expect(people.more).toBe(true);
    expect(people.moreError).not.toBeNull();
    expect(people.loadingMore).toBe(false);
  });
});

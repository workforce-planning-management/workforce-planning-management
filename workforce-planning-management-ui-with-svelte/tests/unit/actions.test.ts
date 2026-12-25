// One key for one action until it succeeds (WPM-R326, WPM-D272).

import { afterEach, describe, expect, it, vi } from "vitest";

import { Actions, RETRY_WITHIN_MS } from "../../src/lib/api/actions";
import { api } from "../../src/lib/api/client";

/** A maker of keys k1, k2, … and a clock that is set by hand. */
function made() {
  const clock = { now: 0 };
  let n = 0;
  const actions = new Actions(
    () => `k${++n}`,
    () => clock.now,
  );
  return { actions, clock };
}
const lost = () => Promise.reject(new TypeError("the connection dropped"));

describe("Actions", () => {
  it("a second press while the first is under way sends nothing and shares its answer", async () => {
    const { actions } = made();
    let answer!: (value: string) => void;
    const send = vi.fn(() => new Promise<string>((done) => (answer = done)));
    const both = [actions.once("a", send), actions.once("a", send)];
    answer("created");
    expect(await Promise.all(both)).toEqual(["created", "created"]);
    expect(send).toHaveBeenCalledTimes(1);
  });

  it("a retry after a failure goes out under the first key, and the next action under a new one", async () => {
    const { actions } = made();
    const keys: string[] = [];
    const send = (fails: boolean) => (key: string) => {
      keys.push(key);
      return fails ? lost() : Promise.resolve();
    };
    await expect(actions.once("a", send(true))).rejects.toThrow(TypeError);
    await actions.once("a", send(false));
    await actions.once("a", send(false));
    expect(keys).toEqual(["k1", "k1", "k2"]);
  });

  it("another action has its own key and does not disturb the first", async () => {
    const { actions } = made();
    const keys: string[] = [];
    const fail = (key: string) => (keys.push(key), lost());
    await expect(actions.once("a", fail)).rejects.toThrow();
    await expect(actions.once("b", fail)).rejects.toThrow();
    await expect(actions.once("a", fail)).rejects.toThrow();
    expect(keys).toEqual(["k1", "k2", "k1"]);
  });

  it("after something else has succeeded, the same words are a new action: add, remove, add again", async () => {
    const { actions } = made();
    const keys: string[] = [];
    const add = (key: string) => (keys.push(key), lost());
    await expect(actions.once("add", add)).rejects.toThrow();
    await actions.once("remove", () => Promise.resolve());
    await expect(actions.once("add", add)).rejects.toThrow();
    expect(keys).toEqual(["k1", "k3"]);
  });

  it("a success that began before the failure does not take its key away", async () => {
    const { actions } = made();
    let finish!: () => void;
    const other = actions.once(
      "other",
      () => new Promise<void>((done) => (finish = done)),
    );
    const keys: string[] = [];
    const fail = (key: string) => (keys.push(key), lost());
    await expect(actions.once("a", fail)).rejects.toThrow();
    finish();
    await other;
    await expect(actions.once("a", fail)).rejects.toThrow();
    expect(keys[0]).toBe(keys[1]);
  });

  it("is a retry for ten minutes and no longer", async () => {
    const { actions, clock } = made();
    const keys: string[] = [];
    const fail = (key: string) => (keys.push(key), lost());
    await expect(actions.once("a", fail)).rejects.toThrow();
    clock.now += 540_000;
    await expect(actions.once("a", fail)).rejects.toThrow();
    clock.now += 120_000;
    await expect(actions.once("a", fail)).rejects.toThrow();
    clock.now += RETRY_WITHIN_MS;
    await expect(actions.once("a", fail)).rejects.toThrow();
    expect(keys).toEqual(["k1", "k1", "k1", "k2"]);
  });

  it("says how many are under way, also when one fails", async () => {
    const { actions } = made();
    const seen: number[] = [];
    const stop = actions.watch((running) => seen.push(running));
    await expect(actions.once("a", lost)).rejects.toThrow();
    stop();
    await actions.once("b", () => Promise.resolve());
    expect(seen).toEqual([0, 1, 0]);
  });
});

describe("api()", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("in the browser, a double press is one request; a changed body or a read is its own", async () => {
    const sent: Array<{ method: string; key: string | undefined }> = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (_url: string, init: RequestInit) => {
        const headers = init.headers as Record<string, string>;
        sent.push({
          method: String(init.method),
          key: headers["idempotency-key"],
        });
        return new Response("{}", { status: 200 });
      }),
    );
    const post = (a: number) => api("/x", { method: "POST", body: { a } });
    await Promise.all([post(1), post(1), post(2)]);
    expect(sent.map((r) => r.method)).toEqual(["POST", "POST"]);
    expect(sent[0]?.key).not.toBe(sent[1]?.key);
    await Promise.all([api("/x"), api("/x")]);
    expect(sent).toHaveLength(4);
  });
});

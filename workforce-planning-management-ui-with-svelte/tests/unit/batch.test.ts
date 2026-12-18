// @vitest-environment node
// A batch answer joined to the list it answers (WPM-T722): omitted is unknown.
import { describe, expect, it } from "vitest";
import { ApiError } from "../../src/lib/api/client";
import { joinByPid, routeMissing } from "../../src/lib/batch";

const list = [{ pid: "a" }, { pid: "b" }, { pid: "c" }];
const pidOf = (x: { pid: string }) => x.pid;
const ofSurvey = (x: { survey?: { pid?: unknown }; n?: number }) =>
  x.survey?.pid;

describe("joining a batch answer to its list", () => {
  it("keeps the list's order, whatever order the answer is in", () => {
    const answer = [
      { survey: { pid: "c" }, n: 3 },
      { survey: { pid: "a" }, n: 1 },
      { survey: { pid: "b" }, n: 2 },
    ];
    expect(
      joinByPid(list, answer, pidOf, ofSurvey).map((j) => j.value?.n),
    ).toEqual([1, 2, 3]);
  });

  it("an item the answer leaves out is null (not known), never dropped or made empty", () => {
    const joined = joinByPid(
      list,
      [{ survey: { pid: "a" }, n: 1 }],
      pidOf,
      ofSurvey,
    );
    expect(joined).toEqual([
      { item: { pid: "a" }, value: { survey: { pid: "a" }, n: 1 } },
      { item: { pid: "b" }, value: null },
      { item: { pid: "c" }, value: null },
    ]);
  });

  it("an empty, missing or malformed answer leaves every item unknown", () => {
    for (const answer of [[], null, undefined, { items: [] }, "no"]) {
      const joined = joinByPid(list, answer as never, pidOf, ofSurvey);
      expect(joined.map((j) => j.value)).toEqual([null, null, null]);
    }
  });

  it("does not read an entry that is not an object or names no pid", () => {
    const answer = [
      null,
      7,
      { n: 9 },
      { survey: { pid: 12 }, n: 8 },
      { survey: { pid: "" }, n: 7 },
      { survey: { pid: "b" }, n: 2 },
    ];
    expect(
      joinByPid(list, answer as never, pidOf, ofSurvey).map((j) => j.value?.n),
    ).toEqual([undefined, 2, undefined]);
  });

  it("leaves out an entry for something not in the list, and keeps the first of two for one pid", () => {
    const answer = [
      { survey: { pid: "z" }, n: 0 },
      { survey: { pid: "a" }, n: 1 },
      { survey: { pid: "a" }, n: 99 },
    ];
    const joined = joinByPid(list, answer, pidOf, ofSurvey);
    expect(joined).toHaveLength(3);
    expect(joined[0]?.value?.n).toBe(1);
  });

  it("an empty list joins to nothing", () => {
    expect(joinByPid([], [{ survey: { pid: "a" } }], pidOf, ofSurvey)).toEqual(
      [],
    );
  });
});

describe("a route that is not there", () => {
  it("is a 404, or a 405 where the path reads as another route's", () => {
    expect(routeMissing(new ApiError(404, {}))).toBe(true);
    expect(routeMissing(new ApiError(405, {}))).toBe(true);
  });

  it("is not any other failure", () => {
    for (const status of [400, 401, 403, 422, 500, 502, 503])
      expect(routeMissing(new ApiError(status, {}))).toBe(false);
    expect(routeMissing(new Error("offline"))).toBe(false);
    expect(routeMissing(null)).toBe(false);
  });
});

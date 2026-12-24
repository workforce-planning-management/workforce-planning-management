// @vitest-environment node
// Which of the person's own records a page is about (WPM-D269, WPM-T817).

import { describe, expect, it } from "vitest";

import { myRecords, recordHref, recordPid } from "../../src/lib/my-records";

const two = ["w1", "w2"].map((worker_pid) => ({
  pid: `m-${worker_pid}`,
  organization_ref: `organization:${worker_pid}`,
  worker_pid,
}));

describe("the person's own records", () => {
  it("leaves out a membership with no worker record, and copes with none", () => {
    const none = { pid: "m0", organization_ref: "o", worker_pid: null };
    expect(myRecords({ organizations: [none, ...two] })).toEqual(two);
    expect(myRecords({})).toEqual([]);
  });

  it("starts from a job the person still has, and keeps the ones that ended", () => {
    const [first, second] = two as [(typeof two)[0], (typeof two)[0]];
    const data = {
      organizations: [
        { ...first, ends_on: "2026-06-30" },
        { ...second, ends_on: null },
      ],
    };
    const pids = (today: string) =>
      myRecords(data, today).map((m) => m.worker_pid);
    expect(pids("2026-06-30")).toEqual(["w1", "w2"]);
    expect(pids("2026-07-01")).toEqual(["w2", "w1"]);
  });

  it("takes the one named, and the first when the name is not theirs", () => {
    expect(recordPid(two, "w2")).toBe("w2");
    expect(recordPid(two, "someone-else")).toBe("w1");
    expect(recordPid(two, null)).toBe("w1");
    expect(recordPid([], "w1")).toBe("");
  });

  it("names the record in a link only when there is a choice and it is theirs", () => {
    expect(recordHref("/me/goals", two, "w2")).toBe("/me/goals?worker=w2");
    expect(recordHref("/me/goals", two, "someone-else")).toBe("/me/goals");
    expect(recordHref("/me/goals", two.slice(0, 1), "w1")).toBe("/me/goals");
  });
});

// @vitest-environment node
// A shift's cover on the board (WPM-T711): who is available is counted, not who is assigned.
import { describe, expect, it } from "vitest";
import type { ShiftRow } from "../../src/lib/api/wpm";
import { shiftCover } from "../../src/lib/shift-cover";

const row = (required: number, assigned: number, cover?: unknown): ShiftRow =>
  ({
    shift: {
      pid: "s",
      department: "d",
      starts_at: "2026-12-10T08:00:00Z",
      ends_at: "2026-12-10T16:00:00Z",
      required_headcount: required,
    },
    assignments: Array.from({ length: assigned }, (_, i) => ({
      pid: `a${i}`,
      worker_pid: `w${i}`,
    })),
    ...(cover === undefined ? {} : { cover }),
  }) as ShiftRow;

describe("a shift's cover", () => {
  it("counts who is available, and says how many assigned people are not", () => {
    expect(
      shiftCover(row(2, 2, { assigned: 2, available: 1, gap: 1 })),
    ).toEqual({ filled: 1, required: 2, unavailable: 1 });
    expect(
      shiftCover(row(3, 3, { assigned: 3, available: 0, gap: 3 })),
    ).toEqual({ filled: 0, required: 3, unavailable: 3 });
  });

  it("says nothing when every seat is held by someone available", () => {
    expect(
      shiftCover(row(2, 2, { assigned: 2, available: 2, gap: 0 })),
    ).toEqual({ filled: 2, required: 2, unavailable: 0 });
    // Someone is not available, but enough others are: the figure counts them and no sentence is due.
    expect(
      shiftCover(row(2, 3, { assigned: 3, available: 2, gap: 0 })),
    ).toEqual({ filled: 2, required: 2, unavailable: 0 });
  });

  it("does not blame availability for a gap nobody was assigned to", () => {
    expect(
      shiftCover(row(3, 1, { assigned: 1, available: 1, gap: 2 })),
    ).toEqual({ filled: 1, required: 3, unavailable: 0 });
    expect(
      shiftCover(row(3, 0, { assigned: 0, available: 0, gap: 3 })),
    ).toEqual({ filled: 0, required: 3, unavailable: 0 });
  });

  it("falls back to who is assigned, and says nothing of availability, without a cover", () => {
    expect(shiftCover(row(3, 1))).toEqual({
      filled: 1,
      required: 3,
      unavailable: null,
    });
    expect(shiftCover(row(3, 1, null))).toEqual({
      filled: 1,
      required: 3,
      unavailable: null,
    });
  });

  it("does not read a malformed cover in part", () => {
    for (const cover of [
      { assigned: 2, available: 1 },
      { assigned: 2, available: "1", gap: 1 },
      { assigned: 2, available: -1, gap: 1 },
      { assigned: 2, available: 1.5, gap: 1 },
    ])
      expect(shiftCover(row(2, 2, cover))).toEqual({
        filled: 2,
        required: 2,
        unavailable: null,
      });
  });

  it("never counts more unavailable people than a contradictory cover allows", () => {
    expect(
      shiftCover(row(2, 1, { assigned: 1, available: 2, gap: 1 })).unavailable,
    ).toBe(0);
  });
});

// A shift's cover, as the board shows it (WPM-T711). Leave approved after someone was assigned does not remove the
// assignment, so "assigned" is not "there": the service says, for each shift, how many of the people assigned are
// available. The board counts those. Only "not available" is ever said: the service sends no reason and none is guessed.

import type { ShiftRow } from "#lib/api/wpm.js";

export interface ShiftCover {
  /** Seats held by someone available; with no `cover` from the service, the number assigned. */
  filled: number;
  required: number;
  /**
   * People assigned who are not available, when that leaves a seat to fill: the number the board puts in words. Zero
   * when the shift is covered all the same, and null when the service does not say who is available (an older one):
   * then nothing is said about availability either way.
   */
  unavailable: number | null;
}

const count = (value: unknown): number | null =>
  typeof value === "number" && Number.isInteger(value) && value >= 0
    ? value
    : null;

export function shiftCover(row: ShiftRow): ShiftCover {
  const required = row.shift.required_headcount;
  const assigned = count(row.cover?.assigned);
  const available = count(row.cover?.available);
  const gap = count(row.cover?.gap);
  // A cover that is missing or not three whole counts is not read in part: the board falls back to who is assigned.
  if (assigned === null || available === null || gap === null)
    return { filled: row.assignments.length, required, unavailable: null };
  const away = Math.max(0, assigned - available);
  return { filled: available, required, unavailable: gap > 0 ? away : 0 };
}

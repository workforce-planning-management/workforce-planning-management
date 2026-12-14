// Withheld or blank is not zero (WPM-T723; an unknown is never a zero).
//
// Two decisions, kept pure so they are tested without a page:
//
// 1. A payslip amount a reader may not see is *withheld*: it is shown as the catalogue's word for that (`pay.withheld`),
//    never as 0.00. The service says so on every payslip (`withheld`, WPM-D260), and under its `mask` obligation
//    (`auth::payslip_view`) the amounts and the lines are `null`. The flag decides when it is there: `false` means
//    every amount is real, a zero included. A service before 0.2.2 sent no flag and zeroed a masked payslip, so without
//    the flag a payslip is read as withheld when gross or net is `null` or absent, or when it has that older shape:
//    every amount zero and no line. Only there can a payslip that really pays nothing not be told from a masked one; it
//    is shown as withheld, a smaller wrong than "0.00" about pay that was hidden.
// 2. A tolerance field left blank is *not sent*: a blank "amber from" is left out of the request, so the service applies
//    its own default, and a blank limit sends nothing at all. A saved value that is absent is shown blank.

/** The parts of a payslip the masking decision reads. */
export interface PayslipAmounts {
  /** The service's own word on it (since 0.2.2); absent from an older service. */
  withheld?: boolean | null;
  gross_minor?: number | null;
  net_minor?: number | null;
  statutory_overtime_minor?: number | null;
  employer_cost_minor?: number | null;
  deductions?: readonly unknown[] | null;
  employer_costs?: readonly unknown[] | null;
}

/** The payslip amounts a page shows. */
export type PayslipAmountField =
  | "gross_minor"
  | "net_minor"
  | "statutory_overtime_minor"
  | "employer_cost_minor";

const absent = (value: unknown): value is null | undefined =>
  value === null || value === undefined;

const none = (lines: readonly unknown[] | null | undefined) =>
  absent(lines) || lines.length === 0;

/** Whether the payslip's amounts are withheld from this reader (see the note at the top of the file). */
export function payslipWithheld(slip: PayslipAmounts): boolean {
  if (slip.withheld === true) return true;
  if (absent(slip.gross_minor) || absent(slip.net_minor)) return true;
  if (slip.withheld === false) return false;
  return (
    slip.gross_minor === 0 &&
    slip.net_minor === 0 &&
    (slip.statutory_overtime_minor ?? 0) === 0 &&
    (slip.employer_cost_minor ?? 0) === 0 &&
    none(slip.deductions) &&
    none(slip.employer_costs)
  );
}

/**
 * One amount of a payslip in minor units, or `null` when it is withheld or not a whole number: the page writes the
 * catalogue's word for `null`, never 0.
 */
export function payslipAmount(
  slip: PayslipAmounts,
  field: PayslipAmountField,
): number | null {
  if (payslipWithheld(slip)) return null;
  const value = slip[field];
  return typeof value === "number" && Number.isSafeInteger(value)
    ? value
    : null;
}

/** A saved whole number as the text of its field: blank when there is none, never "0" or a default. */
export function wholeToInput(saved: number | null | undefined): string {
  return absent(saved) || !Number.isFinite(saved) ? "" : String(saved);
}

/** What was typed in a whole-number field: the number, `null` when it is blank, `undefined` when it is not a whole number. */
export function typedWhole(typed: unknown): number | null | undefined {
  if (absent(typed)) return null;
  if (typeof typed === "number")
    return Number.isSafeInteger(typed) ? typed : undefined;
  if (typeof typed !== "string") return undefined;
  const text = typed.trim();
  if (text === "") return null;
  if (!/^[+-]?\d+$/.test(text)) return undefined;
  const n = Number(text);
  return Number.isSafeInteger(n) ? n : undefined;
}

/**
 * The body of "set tolerance" from what is typed in the row, or `null` when nothing should be sent (no limit, or a
 * field that is not a whole number). A blank "amber from" is left out, so it is the service's default and not 0.
 */
export function toleranceBody(
  limit: unknown,
  amber: unknown,
): { limit: number; amber_percent?: number } | null {
  const limitValue = typedWhole(limit);
  const amberValue = typedWhole(amber);
  if (limitValue === null || limitValue === undefined) return null;
  if (amberValue === undefined) return null;
  return amberValue === null
    ? { limit: limitValue }
    : { limit: limitValue, amber_percent: amberValue };
}

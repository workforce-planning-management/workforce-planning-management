// @vitest-environment node
// Withheld or blank is not zero (WPM-T723): the two decisions in `src/lib/withheld.ts`.

import { describe, expect, it } from "vitest";
import {
  payslipAmount,
  payslipWithheld,
  toleranceBody,
  typedWhole,
  wholeToInput,
} from "../../src/lib/withheld";

const PAID = {
  gross_minor: 300000,
  net_minor: 260950,
  statutory_overtime_minor: 0,
  employer_cost_minor: 12000,
  deductions: [{ label: "tax", amount_minor: 39050 }],
  employer_costs: [{ name: "pension", amount_minor: 12000 }],
};

/** What a service before 0.2.2 sent for a masked payslip: every amount zero, no lines, and no flag. */
const MASKED = {
  gross_minor: 0,
  net_minor: 0,
  statutory_overtime_minor: 0,
  employer_cost_minor: 0,
  deductions: [],
  employer_costs: [],
};

describe("a payslip's amounts", () => {
  it("are shown when the payslip is not masked", () => {
    expect(payslipWithheld(PAID)).toBe(false);
    expect(payslipAmount(PAID, "gross_minor")).toBe(300000);
    expect(payslipAmount(PAID, "net_minor")).toBe(260950);
    expect(payslipAmount(PAID, "employer_cost_minor")).toBe(12000);
  });

  it("keep a real zero beside real amounts: no overtime premium is 0, not withheld", () => {
    expect(payslipAmount(PAID, "statutory_overtime_minor")).toBe(0);
  });

  it("are withheld, never 0, when the service masked the payslip", () => {
    expect(payslipWithheld(MASKED)).toBe(true);
    for (const field of [
      "gross_minor",
      "net_minor",
      "statutory_overtime_minor",
      "employer_cost_minor",
    ] as const)
      expect(payslipAmount(MASKED, field), field).toBeNull();
  });

  it("follow the service's flag when it sends one (WPM-D260)", () => {
    // What the service sends under the mask: null amounts and lines, and the flag.
    const withheld = {
      withheld: true,
      gross_minor: null,
      net_minor: null,
      statutory_overtime_minor: null,
      employer_cost_minor: null,
      deductions: null,
      employer_costs: null,
    };
    expect(payslipWithheld(withheld)).toBe(true);
    expect(payslipAmount(withheld, "gross_minor")).toBeNull();
    // The flag alone is enough, whatever else arrived.
    expect(payslipWithheld({ ...PAID, withheld: true })).toBe(true);
    // Said not to be withheld, a payslip that pays nothing with no line is a real 0, not "Withheld".
    const nil = { ...MASKED, withheld: false };
    expect(payslipWithheld(nil)).toBe(false);
    expect(payslipAmount(nil, "gross_minor")).toBe(0);
    expect(payslipAmount(nil, "net_minor")).toBe(0);
    // A null amount is never shown as a number, even beside a flag that says otherwise.
    expect(payslipWithheld({ ...PAID, withheld: false, net_minor: null })).toBe(
      true,
    );
  });

  it("are withheld when an amount is null or absent, as a masked salary arrives", () => {
    expect(payslipWithheld({ ...PAID, gross_minor: null })).toBe(true);
    expect(payslipWithheld({ ...PAID, net_minor: null })).toBe(true);
    expect(payslipWithheld({})).toBe(true);
    expect(
      payslipAmount({ ...PAID, net_minor: null }, "gross_minor"),
    ).toBeNull();
    expect(payslipWithheld({ gross_minor: 0, net_minor: 0 })).toBe(true);
  });

  it("are not withheld when anything on the payslip is there to see", () => {
    // Pay of nothing with a deduction line, or an employer line, is a real payslip.
    expect(
      payslipWithheld({
        ...MASKED,
        deductions: [{ label: "tax", amount_minor: 0 }],
      }),
    ).toBe(false);
    expect(
      payslipWithheld({
        ...MASKED,
        employer_costs: [{ name: "injury", unresolved: true }],
      }),
    ).toBe(false);
    expect(payslipWithheld({ ...MASKED, net_minor: -500 })).toBe(false);
    expect(payslipWithheld({ ...MASKED, employer_cost_minor: 100 })).toBe(
      false,
    );
  });

  it("an amount that is missing or not a whole number is null, never 0", () => {
    expect(
      payslipAmount(
        { ...PAID, statutory_overtime_minor: undefined },
        "statutory_overtime_minor",
      ),
    ).toBeNull();
    expect(
      payslipAmount({ ...PAID, gross_minor: Number.NaN }, "gross_minor"),
    ).toBeNull();
  });
});

describe("a tolerance row", () => {
  it("shows a value that is not saved as blank, and a saved zero as 0", () => {
    expect(wholeToInput(null)).toBe("");
    expect(wholeToInput(undefined)).toBe("");
    expect(wholeToInput(0)).toBe("0");
    expect(wholeToInput(75)).toBe("75");
  });

  it("reads a typed whole number, a blank and a non-number apart", () => {
    expect(typedWhole("30")).toBe(30);
    expect(typedWhole(30)).toBe(30);
    expect(typedWhole("0")).toBe(0);
    expect(typedWhole("")).toBeNull();
    expect(typedWhole("   ")).toBeNull();
    expect(typedWhole(null)).toBeNull();
    expect(typedWhole(undefined)).toBeNull();
    expect(typedWhole("abc")).toBeUndefined();
    expect(typedWhole("1.5")).toBeUndefined();
    expect(typedWhole(1.5)).toBeUndefined();
    expect(typedWhole(Number.NaN)).toBeUndefined();
    expect(typedWhole("null")).toBeUndefined();
  });

  it("leaves a blank amber share out of the request: it is the service's default, not 0", () => {
    expect(toleranceBody("30", "")).toEqual({ limit: 30 });
    expect(toleranceBody(30, null)).toEqual({ limit: 30 });
    expect(toleranceBody("30", "")).not.toHaveProperty("amber_percent");
  });

  it("sends what was typed, a typed zero included", () => {
    expect(toleranceBody("30", "50")).toEqual({ limit: 30, amber_percent: 50 });
    expect(toleranceBody(0, 50)).toEqual({ limit: 0, amber_percent: 50 });
    expect(toleranceBody("30", "0")).toEqual({ limit: 30, amber_percent: 0 });
  });

  it("sends nothing for a blank limit or a field that is not a whole number", () => {
    expect(toleranceBody("", "50")).toBeNull();
    expect(toleranceBody(null, 50)).toBeNull();
    expect(toleranceBody("abc", "50")).toBeNull();
    expect(toleranceBody("30", "abc")).toBeNull();
    expect(toleranceBody("30", 1.5)).toBeNull();
  });
});

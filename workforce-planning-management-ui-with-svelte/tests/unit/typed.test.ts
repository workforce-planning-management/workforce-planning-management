// A typed number is read in the page's format or refused by name, never dropped or cut short (WPM-R326, WPM-T780).

import { afterEach, describe, expect, it } from "vitest";

import { i18n } from "../../src/lib/i18n.svelte";
import {
  requiredAmount,
  typedAmount,
  typedList,
  typedWhole,
} from "../../src/lib/typed";
import { errorText, Unreadable } from "../../src/lib/write";

const FIELDS = { amount: "Fee", currency: "Fee currency" };
const before = i18n.locale;

/** What the person is told when `read` refuses. */
function refusal(read: () => unknown): string {
  try {
    read();
  } catch (cause) {
    expect(cause).toBeInstanceOf(Unreadable);
    return errorText(cause);
  }
  throw new Error("it was not refused");
}

describe("typed numbers", () => {
  afterEach(() => {
    i18n.set(before);
  });

  it("reads a whole number, and a blank field as not given", () => {
    expect(typedWhole("12", "Days")).toBe(12);
    expect(typedWhole(" 1,200 ", "Days")).toBe(1200);
    expect(typedWhole("0", "Days")).toBe(0);
    expect(typedWhole("  ", "Days")).toBeUndefined();
  });

  it("reads another script's digits", () => {
    i18n.set("ar-001");
    expect(typedWhole("٦٥", "العمر")).toBe(65);
    i18n.set("bn-001");
    expect(typedWhole("৬৫", "বয়স")).toBe(65);
  });

  it("refuses what is not a whole number, and names the field", () => {
    for (const text of ["12 days", "2.5", "-1", "about 3", "1e3"]) {
      expect(refusal(() => typedWhole(text, "Days"))).toContain("Days");
    }
    expect(refusal(() => typedWhole("0", "Doses", 1))).toContain("at least 1");
  });

  it("reads an ordinary amount in the currency's own minor unit", () => {
    expect(typedAmount("1,250.50", "eur", FIELDS)).toEqual({
      minor: 125050,
      currency: "EUR",
    });
    expect(typedAmount("500", "JPY", FIELDS)).toEqual({
      minor: 500,
      currency: "JPY",
    });
    i18n.set("de-001");
    expect(typedAmount("1.250,50", "EUR", FIELDS)?.minor).toBe(125050);
  });

  it("splits a list on the mark each language writes, and keeps no empty part", () => {
    expect(typedList("nursing, , pharmacy ")).toEqual(["nursing", "pharmacy"]);
    expect(typedList("التمريض، الصيدلة")).toEqual(["التمريض", "الصيدلة"]);
    expect(typedList("看護、薬剤，検査")).toEqual(["看護", "薬剤", "検査"]);
    expect(typedList("  ")).toEqual([]);
  });

  it("refuses an amount or a currency it cannot read", () => {
    expect(typedAmount("", "", FIELDS)).toBeUndefined();
    expect(refusal(() => typedAmount("ten", "EUR", FIELDS))).toContain("Fee");
    expect(refusal(() => typedAmount("10", "E1", FIELDS))).toContain(
      "Fee currency",
    );
    expect(refusal(() => requiredAmount(" ", "EUR", FIELDS))).toContain("Fee");
  });
});

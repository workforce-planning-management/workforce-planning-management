// Numbers a person types into a form (WPM-R326, WPM-T780): read in the page's own format and digits, or refused with the field's
// name. A blank field is `undefined`, "not given". Text that cannot be read is never dropped, cut short or taken as 0.
//
// Each throws `Unreadable`, whose message `errorText` and `attempt` show, so a form reads its fields inside the action it runs.

import { i18n, tf } from "./i18n.svelte.js";
import { formatInteger, numberToInput, parseNumber } from "./locale-format.js";
import { currencyCode, toMinor } from "./money.js";
import { Unreadable } from "./write.js";

/** A whole number of at least `min`, or `undefined` when the field is blank. */
export function typedWhole(
  text: string,
  field: string,
  min = 0,
): number | undefined {
  if (text.trim() === "") return undefined;
  const n = parseNumber(text);
  if (n === null || !Number.isSafeInteger(n) || n < min) {
    throw new Unreadable(
      tf("common.badWhole", {
        field,
        min: formatInteger(min),
        example: numberToInput(Math.max(min, 12)),
      }),
    );
  }
  return n;
}

type AmountFields = { amount: string; currency: string };

function badAmount(field: string, min: number): Unreadable {
  return new Unreadable(
    tf("common.badNumberAtLeast", {
      field,
      min: formatInteger(min),
      example: numberToInput(1250),
    }),
  );
}

/** An amount in a currency, as the service keeps it: minor units and the code. */
export type TypedAmount = { minor: number; currency: string };

/**
 * An ordinary amount ("1.234,50" in German) and its currency's code, or `undefined` when the amount is blank. The currency's
 * own minor unit is used, so 500 is 50,000 in euros and 500 in yen.
 */
export function typedAmount(
  text: string,
  code: string,
  fields: AmountFields,
  min = 0,
): TypedAmount | undefined {
  if (text.trim() === "") return undefined;
  const currency = currencyCode(code);
  if (currency === null) {
    throw new Unreadable(
      tf("common.badCurrency", { field: fields.currency, example: "EUR" }),
    );
  }
  const minor = toMinor(text, currency, i18n.locale);
  if (minor === null || minor < min) {
    throw badAmount(fields.amount, min);
  }
  return { minor, currency };
}

/** {@link typedAmount} for a field that must be filled: blank is refused too. */
export function requiredAmount(
  text: string,
  code: string,
  fields: AmountFields,
  min = 0,
): TypedAmount {
  const amount = typedAmount(text, code, fields, min);
  if (amount === undefined) throw badAmount(fields.amount, min);
  return amount;
}

/** Several values typed in one field, in any of the marks a language separates a list with: , ، 、 ， (WPM-T781). */
export function typedList(text: string): string[] {
  return text
    .split(/[,،、，]/)
    .map((part) => part.trim())
    .filter((part) => part !== "");
}

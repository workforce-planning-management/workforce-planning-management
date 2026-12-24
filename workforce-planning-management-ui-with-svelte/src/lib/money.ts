// The one money formatter and parser (WPM-T373, WPM-T376, WPM-T400; spec/worldwide.md, WPM-R214, WPM-D143, WPM-D151).
//
// Amounts are integer minor units plus an ISO 4217 code, exactly as the API sends and takes them. There is no
// default currency: a caller always passes the one the record carries or the one the person chose.
//
// The exponent (0 for JPY, 2 for EUR, 3 for KWD, 4 for CLF) comes from the ISO 4217 table below, the same table as
// the service's `crates/workforce-planning-management-domain/src/currency.rs` (tests/unit/money.test.ts reads that file and holds the two equal); `Intl`
// is only the fallback for a code the table does not hold, and 2 when neither knows it. `Intl` takes its digits from
// Unicode CLDR, which differs from ISO 4217 for 16 codes (AFN, ALL, COP, HUF, IDR, IQD, IRR, KPW, LAK, LBP, MGA, MMK,
// PKR, SOS, SYP, YER: CLDR shows 0 places, ISO 4217 has 2, or 3 for IQD). Taking the exponent from `Intl`, as
// WPM-T373 first did, stored a forint amount at a hundredth of what the API means by it (WPM-T400). Formatting sets
// `minimumFractionDigits` and `maximumFractionDigits` to the same exponent, so what is shown, what is typed and what
// is stored agree; the number format itself is `Intl` in the reader's locale.
//
// THE FAMILY'S THREE money.ts FILES SHARE THIS RULE and should change together: this file, the sibling
// project-portfolio-management UI's `src/lib/money.ts` (its commits 956d9ed and 490ad5d) and the
// contact-relationship-management UI's `src/lib/money.ts` (its commit 37ef205). There is no shared package (the
// family copy-adapts between front-ends); copy a fix to the other two. The differences here are WPM's conventions
// only: an unknown amount or a missing currency renders as an em dash ("—"), and `moneyWhole` is WPM's.

import { i18n } from "./i18n.svelte.js";

/** Largest integer JSON can carry exactly through every supported browser. */
export const MAX_MINOR_UNITS = Number.MAX_SAFE_INTEGER;

/** The reader's locale: the one in the URL. */
export function currentLocale(): string {
  return i18n.locale;
}

/**
 * ISO 4217 minor-unit exponents: the active codes, exactly as in the service's `crates/workforce-planning-management-domain/src/currency.rs` (a unit
 * test compares the two). Funds and metals with no minor unit are left out.
 */
// prettier-ignore
export const MINOR_UNITS: Readonly<Record<string, number>> = {
  AED: 2, AFN: 2, ALL: 2, AMD: 2, ANG: 2, AOA: 2, ARS: 2, AUD: 2,
  AWG: 2, AZN: 2, BAM: 2, BBD: 2, BDT: 2, BGN: 2, BHD: 3, BIF: 0,
  BMD: 2, BND: 2, BOB: 2, BRL: 2, BSD: 2, BTN: 2, BWP: 2, BYN: 2,
  BZD: 2, CAD: 2, CDF: 2, CHF: 2, CLF: 4, CLP: 0, CNY: 2, COP: 2,
  CRC: 2, CUP: 2, CVE: 2, CZK: 2, DJF: 0, DKK: 2, DOP: 2, DZD: 2,
  EGP: 2, ERN: 2, ETB: 2, EUR: 2, FJD: 2, FKP: 2, GBP: 2, GEL: 2,
  GHS: 2, GIP: 2, GMD: 2, GNF: 0, GTQ: 2, GYD: 2, HKD: 2, HNL: 2,
  HTG: 2, HUF: 2, IDR: 2, ILS: 2, INR: 2, IQD: 3, IRR: 2, ISK: 0,
  JMD: 2, JOD: 3, JPY: 0, KES: 2, KGS: 2, KHR: 2, KMF: 0, KPW: 2,
  KRW: 0, KWD: 3, KYD: 2, KZT: 2, LAK: 2, LBP: 2, LKR: 2, LRD: 2,
  LSL: 2, LYD: 3, MAD: 2, MDL: 2, MGA: 2, MKD: 2, MMK: 2, MNT: 2,
  MOP: 2, MRU: 2, MUR: 2, MVR: 2, MWK: 2, MXN: 2, MYR: 2, MZN: 2,
  NAD: 2, NGN: 2, NIO: 2, NOK: 2, NPR: 2, NZD: 2, OMR: 3, PAB: 2,
  PEN: 2, PGK: 2, PHP: 2, PKR: 2, PLN: 2, PYG: 0, QAR: 2, RON: 2,
  RSD: 2, RUB: 2, RWF: 0, SAR: 2, SBD: 2, SCR: 2, SDG: 2, SEK: 2,
  SGD: 2, SHP: 2, SLE: 2, SOS: 2, SRD: 2, SSP: 2, STN: 2, SVC: 2,
  SYP: 2, SZL: 2, THB: 2, TJS: 2, TMT: 2, TND: 3, TOP: 2, TRY: 2,
  TTD: 2, TWD: 2, TZS: 2, UAH: 2, UGX: 0, USD: 2, UYI: 0, UYU: 2,
  UYW: 4, UZS: 2, VED: 2, VES: 2, VND: 0, VUV: 0, WST: 2, XAF: 0,
  XCD: 2, XCG: 2, XOF: 0, XPF: 0, YER: 2, ZAR: 2, ZMW: 2, ZWG: 2,
};

/**
 * Minor-unit exponent of `currency`: the ISO 4217 table's; for a code it does not hold, what `Intl` says in
 * `locale`; 2 when neither knows the code.
 */
export function exponentOf(
  currency: string,
  locale: string = currentLocale(),
): number {
  const iso = MINOR_UNITS[currency];
  if (iso !== undefined) return iso;
  try {
    return (
      new Intl.NumberFormat(locale, {
        style: "currency",
        currency,
      }).resolvedOptions().maximumFractionDigits ?? 2
    );
  } catch {
    return 2;
  }
}

function format(
  minor: number,
  currency: string,
  locale: string,
  options: Intl.NumberFormatOptions = {},
): string {
  const e = exponentOf(currency, locale);
  if (!Number.isSafeInteger(minor)) return "—";
  try {
    const formatter = new Intl.NumberFormat(locale, {
      style: "currency",
      currency,
      minimumFractionDigits: e,
      maximumFractionDigits: e,
      ...options,
    });
    const showFraction = (options.maximumFractionDigits ?? e) > 0;
    const scale = 10n ** BigInt(e);
    const absolute = BigInt(Math.abs(minor));
    const major = absolute / scale;
    const fraction = (absolute % scale).toString().padStart(e, "0");
    const value: bigint | number =
      minor < 0 ? (major === 0n ? -0 : -major) : major;
    const digits = symbols(locale).digits;
    return formatter
      .formatToParts(value)
      .map((part) =>
        part.type === "fraction" && showFraction
          ? [...fraction].map((digit) => digits[Number(digit)]).join("")
          : part.value,
      )
      .join("");
  } catch {
    return `${currency} ${minor}`;
  }
}

/**
 * `minor` units of `currency` in the reader's own number format. Always names the currency.
 * `null`, `undefined` or no currency renders as an em dash (the masked or absent state), never 0.
 */
export function money(
  minor: number | null | undefined,
  currency: string | null | undefined,
  locale: string = currentLocale(),
): string {
  if (minor === null || minor === undefined || !currency) return "—";
  return format(minor, currency, locale);
}

/**
 * Like {@link money}, but a whole amount drops its fraction — the way a pay circular prints a scale
 * (£26,300) — while an amount with a fraction keeps it. "Whole" is in the currency's own minor unit.
 */
export function moneyWhole(
  minor: number | null | undefined,
  currency: string | null | undefined,
  locale: string = currentLocale(),
): string {
  if (minor === null || minor === undefined || !currency) return "—";
  const e = exponentOf(currency, locale);
  return minor % 10 ** e === 0
    ? format(minor, currency, locale, {
        minimumFractionDigits: 0,
        maximumFractionDigits: 0,
      })
    : format(minor, currency, locale);
}

/** Money with the sign always shown ("+1,200.00", "-5"), for a change. */
export function signedMoney(
  minor: number,
  currency: string,
  locale: string = currentLocale(),
): string {
  const text = money(Math.abs(minor), currency, locale);
  return minor > 0 ? `+${text}` : minor < 0 ? `-${text}` : text;
}

/** Plain amount for a text input ("1234,50" in a decimal-comma locale), no symbol, no grouping. */
export function minorToInput(
  minor: number,
  currency: string,
  locale: string = currentLocale(),
): string {
  if (!Number.isSafeInteger(minor)) return "";
  const e = exponentOf(currency, locale);
  const { decimal, negativePrefix, digits } = symbols(locale);
  const scale = 10n ** BigInt(e);
  const absolute = BigInt(Math.abs(minor));
  const major = (absolute / scale).toString();
  const fraction = (absolute % scale).toString().padStart(e, "0");
  const localize = (text: string) =>
    [...text].map((digit) => digits[Number(digit)]).join("");
  return `${minor < 0 ? negativePrefix : ""}${localize(major)}${
    e ? `${decimal}${localize(fraction)}` : ""
  }`;
}

function symbols(locale: string) {
  let format: Intl.NumberFormat;
  try {
    format = new Intl.NumberFormat(locale);
  } catch {
    format = new Intl.NumberFormat("en");
  }
  // A long integer exposes both group widths, e.g. 12,34,56,789 in Hindi.
  const parts = format.formatToParts(-123456789.5);
  const groups = parts.filter((part) => part.type === "integer");
  const firstDigit = parts.findIndex((part) => part.type === "integer");
  return {
    decimal: parts.find((part) => part.type === "decimal")!.value,
    group: parts.find((part) => part.type === "group")?.value,
    lastWidth: [...groups.at(-1)!.value].length,
    innerWidth: [...(groups.at(-2) ?? groups.at(-1))!.value].length,
    negativePrefix: parts
      .slice(0, firstDigit)
      .map((part) => part.value)
      .join(""),
    digits: Array.from({ length: 10 }, (_, i) => format.format(i)),
  };
}

/**
 * The value of one decimal digit of any script ("٦", "৬" and the full-width "６" are 6), or `null` for another character. Unicode gives
 * each script its ten digits in a row from zero, so the count of digits just before this one, by tens, is its value.
 */
function digitValue(char: string): number | null {
  if (!/^\p{Nd}$/u.test(char)) return null;
  let start = char.codePointAt(0)!;
  const code = start;
  while (/^\p{Nd}$/u.test(String.fromCodePoint(start - 1))) start -= 1;
  return (code - start) % 10;
}

type DecimalParts = { negative: boolean; whole: string; fraction: string };

/** ASCII decimal parts after locale digit and grouping validation (WPM-D204). */
function decimalParts(
  text: string,
  locale: string = currentLocale(),
): DecimalParts | null {
  let s = text.trim();
  if (!s) return null;
  const { decimal, group, lastWidth, innerWidth, negativePrefix } =
    symbols(locale);
  // Intl may put a directional mark before the minus sign on an RTL page.
  const sign = s.startsWith(negativePrefix)
    ? negativePrefix
    : s.startsWith("-")
      ? "-"
      : "";
  s = s.slice(sign.length);
  // A keyboard may give another script's digits than the page writes: a digit means the same number in each (WPM-T780).
  s = [...s].map((c) => digitValue(c) ?? c).join("");

  const [integer = "", fraction = "", extra] = s.split(decimal);
  if (extra !== undefined || !/^\d*$/.test(fraction)) return null;
  let whole = integer;
  if (group) {
    // Keyboards commonly offer an ordinary space for a non-breaking group separator.
    if (group.trim() === "") whole = whole.replace(/[ \u00a0\u202f]/gu, group);
    const chunks = whole.split(group);
    if (chunks.length > 1) {
      const first = chunks[0]!;
      if (
        !first.length ||
        first.length > innerWidth ||
        chunks.at(-1)!.length !== lastWidth ||
        chunks.slice(1, -1).some((chunk) => chunk.length !== innerWidth)
      )
        return null;
      whole = chunks.join("");
    }
  }
  if ((!whole && !fraction) || !/^\d*$/.test(whole)) return null;
  return { negative: Boolean(sign), whole: whole || "0", fraction };
}

/** A plain number in the page locale. Validate grouping before removing it (WPM-D204). */
export function parseAmount(
  text: string,
  locale: string = currentLocale(),
): number | null {
  const parts = decimalParts(text, locale);
  if (!parts) return null;
  const n = Number(
    `${parts.negative ? "-" : ""}${parts.whole}.${parts.fraction}`,
  );
  return Number.isFinite(n) ? n : null;
}

/** An amount typed in `locale` to minor units of `currency`, or `null` when it is not a number. */
export function toMinor(
  text: string,
  currency: string,
  locale: string = currentLocale(),
): number | null {
  const parts = decimalParts(text, locale);
  if (!parts) return null;
  const e = exponentOf(currency, locale);
  const kept = parts.fraction.slice(0, e).padEnd(e, "0");
  const discarded = parts.fraction.slice(e);
  let magnitude = BigInt(`${parts.whole}${kept}`);
  if (discarded) {
    const half = `5${"0".repeat(discarded.length - 1)}`;
    // Preserve Math.round: nearest minor unit, with an exact half toward +∞.
    if (discarded > half || (!parts.negative && discarded === half))
      magnitude += 1n;
  }
  const result = parts.negative ? -magnitude : magnitude;
  if (
    result < BigInt(Number.MIN_SAFE_INTEGER) ||
    result > BigInt(MAX_MINOR_UNITS)
  )
    return null;
  return Number(result);
}

/** A currency code as typed: three letters, upper-cased; `null` when it is not three letters. */
export function currencyCode(text: string): string | null {
  const c = text.trim();
  return /^[A-Za-z]{3}$/.test(c) ? c.toUpperCase() : null;
}

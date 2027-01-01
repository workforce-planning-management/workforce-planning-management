// Scenario levers in the page's words (WPM-R261, WPM-T881). The service answers with structured levers on a version, and
// with short codes for the ones a forecast applied (`describe_levers` in the domain crate); neither is shown as it arrives.

import type { ScenarioLeverSet } from "./api/wpm.js";
import { t, tf } from "./i18n.svelte.js";
import { formatCentiFte, formatMonth, formatNumber } from "./locale-format.js";
import { signedMoney } from "./money.js";

type Scope = { scope: string; name?: string };

function scopeText(scope: string, name?: string): string {
  if (scope === "unit")
    return tf("plan.versions.lever.scopeUnit", { name: name ?? "" });
  if (scope === "role")
    return tf("plan.versions.lever.scopeRole", { name: name ?? "" });
  if (scope === "default") return t("plan.versions.lever.scopeDefault");
  if (scope === "pool") return t("plan.versions.lever.scopePool");
  return t("plan.versions.lever.scopeAll");
}

const percentChange = (bp: number): string =>
  formatNumber(Number(`${Math.trunc(bp)}e-4`), {
    style: "percent",
    maximumFractionDigits: 2,
    signDisplay: "exceptZero",
  });

const budgetChange = (change: string, month: string) =>
  tf("plan.versions.lever.budgetChange", {
    change,
    month: formatMonth(month),
  });

const budgetFreeze = (month: string) =>
  tf("plan.versions.lever.budgetFreeze", { month: formatMonth(month) });

const hiringFreeze = (scope: string, from: string, until: string | null) =>
  until === null
    ? tf("plan.versions.lever.hiringFreezeOpen", {
        scope,
        from: formatMonth(from),
      })
    : tf("plan.versions.lever.hiringFreeze", {
        scope,
        from: formatMonth(from),
        until: formatMonth(until),
      });

const shortage = (label: string, centi: number, month: string) =>
  tf("plan.versions.lever.shortage", {
    label,
    fte: formatCentiFte(centi),
    month: formatMonth(month),
  });

/** A saved shortage, with who it falls on and when it stops; a forecast's code names neither. */
const scopedShortage = (
  label: string,
  scope: string,
  centi: number,
  from: string,
  until: string | null,
) =>
  until === null
    ? tf("plan.versions.lever.shortageScopedOpen", {
        label,
        scope,
        fte: formatCentiFte(centi),
        from: formatMonth(from),
      })
    : tf("plan.versions.lever.shortageScoped", {
        label,
        scope,
        fte: formatCentiFte(centi),
        from: formatMonth(from),
        until: formatMonth(until),
      });

const lag = (scope: string, months: number | null) =>
  months === null
    ? tf("plan.versions.lever.lagUnknown", { scope })
    : tf("plan.versions.lever.lag", { scope, months: formatNumber(months) });

const priority = (count: number) =>
  tf("plan.versions.lever.priority", { count: formatNumber(count) });

/** One line per lever saved on a version. */
export function leverLines(levers: ScenarioLeverSet): string[] {
  const out: string[] = [];
  const budget = levers.budget;
  if (budget?.kind === "change_percent")
    out.push(budgetChange(percentChange(budget.delta_bp), budget.from_month));
  else if (budget?.kind === "change_amount")
    out.push(
      budgetChange(
        signedMoney(budget.delta_minor, budget.currency),
        budget.from_month,
      ),
    );
  else if (budget?.kind === "freeze") out.push(budgetFreeze(budget.from_month));
  for (const freeze of levers.hiring_freezes ?? []) {
    const { scope, name } = freeze.scope as Scope;
    out.push(
      hiringFreeze(
        scopeText(scope, name),
        freeze.from_month,
        freeze.until_month ?? null,
      ),
    );
  }
  for (const loss of levers.shortages ?? []) {
    const { scope, name } = loss.scope as Scope;
    out.push(
      scopedShortage(
        loss.label,
        scopeText(scope, name),
        loss.loss_fte_centi,
        loss.from_month,
        loss.until_month ?? null,
      ),
    );
  }
  for (const entry of levers.recruitment_lags ?? []) {
    const { scope, name } = entry.scope as Scope;
    out.push(lag(scopeText(scope, name), entry.lag_months ?? null));
  }
  const ordered = levers.priority_order?.length ?? 0;
  if (ordered > 0) out.push(priority(ordered));
  return out;
}

const DATE = String.raw`(\d{4}-\d{2}-\d{2})`;
const SCOPE = String.raw`(all|default|unit:.*|role:.*)`;

const codeScope = (text: string): string => {
  const at = text.indexOf(":");
  return at < 0
    ? scopeText(text)
    : scopeText(text.slice(0, at), text.slice(at + 1));
};

const CODES: Array<[RegExp, (m: string[]) => string]> = [
  [
    new RegExp(`^budget_change_bp:(-?\\d+):from:${DATE}$`),
    ([, bp, month]) => budgetChange(percentChange(Number(bp)), month!),
  ],
  [
    new RegExp(`^budget_change_minor:(-?\\d+):([A-Z]{3}):from:${DATE}$`),
    ([, minor, currency, month]) =>
      budgetChange(signedMoney(Number(minor), currency!), month!),
  ],
  [
    new RegExp(`^budget_freeze:from:${DATE}$`),
    ([, month]) => budgetFreeze(month!),
  ],
  [
    new RegExp(
      `^hiring_freeze:${SCOPE}:from:${DATE}:until:(open|\\d{4}-\\d{2}-\\d{2})$`,
    ),
    ([, scope, from, until]) =>
      hiringFreeze(codeScope(scope!), from!, until === "open" ? null : until!),
  ],
  [
    new RegExp(`^shortage:(.*):loss_centi:(\\d+):from:${DATE}$`),
    ([, label, centi, month]) => shortage(label!, Number(centi), month!),
  ],
  [
    new RegExp(`^recruitment_lag:${SCOPE}:months:(\\d+|unknown)$`),
    ([, scope, months]) =>
      lag(codeScope(scope!), months === "unknown" ? null : Number(months)),
  ],
  [/^priority_order:count:(\d+)$/, ([, count]) => priority(Number(count))],
];

/** A lever's content, the same for the same lever however it was written: keys in order, unset values left out. */
function canonical(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map(canonical).join(",")}]`;
  if (value === null || typeof value !== "object") return JSON.stringify(value);
  return `{${Object.entries(value)
    .filter(([, v]) => v !== null && v !== undefined)
    .sort(([a], [b]) => (a < b ? -1 : 1))
    .map(([k, v]) => `${k}:${canonical(v)}`)
    .join(",")}}`;
}

/** Each lever but the priority order, by content, with its words. */
function entries(levers: ScenarioLeverSet): Array<[string, string]> {
  const each: ScenarioLeverSet[] = [
    ...(levers.budget ? [{ budget: levers.budget }] : []),
    ...(levers.hiring_freezes ?? []).map((f) => ({ hiring_freezes: [f] })),
    ...(levers.shortages ?? []).map((s) => ({ shortages: [s] })),
    ...(levers.recruitment_lags ?? []).map((l) => ({ recruitment_lags: [l] })),
  ];
  return each.map((one) => [canonical(one), leverLines(one).join(", ")]);
}

/** What `other` has that `first` has not, what it lacks, and whether the priority order of objectives differs. */
export function leverDifference(
  first: ScenarioLeverSet,
  other: ScenarioLeverSet,
): { added: string[]; removed: string[]; order: boolean } {
  const left = entries(first);
  const added: string[] = [];
  for (const [key, words] of entries(other)) {
    const at = left.findIndex(([k]) => k === key);
    if (at < 0) added.push(words);
    else left.splice(at, 1);
  }
  return {
    added,
    removed: left.map(([, words]) => words),
    order:
      canonical(first.priority_order ?? []) !==
      canonical(other.priority_order ?? []),
  };
}

// Why the service says a lever could not act (`describe_levers` in the domain crate).
const WHY: Record<string, () => string> = {
  "the plan has no budget": () => t("plan.versions.why.noBudget"),
  "no demand line has a unit cost": () => t("plan.versions.why.noUnitCost"),
  "it starts after the month hires are approved": () =>
    t("plan.versions.why.startsLate"),
  "the plan has no demand line": () => t("plan.versions.why.noLines"),
  "it matches no demand line": () => t("plan.versions.why.matchesNone"),
  "demand lines name no skill pool": () => t("plan.versions.why.noPool"),
  "it matches no demand line in its months": () =>
    t("plan.versions.why.matchesNoneThen"),
  "no demand line takes it": () => t("plan.versions.why.notTaken"),
  "no demand line serves a listed objective": () =>
    t("plan.versions.why.noObjective"),
};

/** The words for one code. A code this build does not know is shown as it is, never dropped. */
function codeWords(code: string): string {
  for (const [pattern, words] of CODES) {
    const match = pattern.exec(code);
    if (match) return words(match);
  }
  return code;
}

/** The words for one entry a forecast names, applied or not. */
export function appliedLever(entry: string): string {
  if (entry.startsWith("recruitment_lag:unknown ("))
    return t("plan.versions.lagMissing");
  const not = /^(.*) \(not applied: ([^()]*)\)$/s.exec(entry);
  if (!not) return codeWords(entry);
  const [, code, why] = not;
  return tf("plan.versions.notAppliedWhy", {
    lever: codeWords(code!),
    why: WHY[why!]?.() ?? why!,
  });
}

/** The value a `type="month"` field takes for a stored day. It fills a form; it is never shown. */
export const monthValue = (day: string): string => day.slice(0, 7);

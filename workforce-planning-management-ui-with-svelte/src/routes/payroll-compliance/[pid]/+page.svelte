<script lang="ts">
  // One finalised run's anonymous compliance summary (WPM-R316, WPM-D259): payslips by minimum-wage and overtime outcome, and why
  // an outcome is unknown. A withheld count (`null`, under the small-group floor or one that would reveal it) reads "Withheld",
  // never 0. The service audits each read, so it is made once per run.
  import { formatDateRange, formatInteger } from "#lib/locale-format.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import { page } from "$app/state";
  import { complianceSummary } from "#lib/api/wpm.js";
  import { t, tf, l, tv } from "#lib/i18n.svelte.js";
  import { createLoader } from "#lib/loader.svelte.js";
  import type { SuppressedCounts } from "#lib/api/types.js";

  const pid = $derived(page.params.pid ?? "");
  const loader = createLoader(() => complianceSummary(pid));
  const summary = $derived(loader.data);
  const error = $derived(loader.error);

  $effect(() => {
    if (pid) void loader.load();
  });

  const count = (n: number | null | undefined) =>
    n === null || n === undefined ? t("payrollCompliance.withheld") : formatInteger(n);

  type Table = {
    id: string;
    caption: string;
    counts: SuppressedCounts;
    name: (key: string) => string;
    head: string;
  };
  const tables = $derived<Table[]>(
    summary?.minimum_wage && summary.overtime
      ? [
          {
            id: "min-wage-outcomes",
            caption: t("minWage.title"),
            head: t("minWage.result"),
            counts: summary.minimum_wage.outcomes,
            name: (k) => t(`minWage.${k}` as never),
          },
          {
            id: "min-wage-reasons",
            caption: `${t("minWage.title")}: ${t("payrollCompliance.reasons")}`,
            head: t("minWage.why"),
            counts: summary.minimum_wage.unknown_reasons,
            name: (k) => tv(k),
          },
          {
            id: "overtime-outcomes",
            caption: t("overtimeCheck.title"),
            head: t("overtimeCheck.result"),
            counts: summary.overtime.outcomes,
            name: (k) => t(`overtimeCheck.${k}` as never),
          },
          {
            id: "overtime-reasons",
            caption: `${t("overtimeCheck.title")}: ${t("payrollCompliance.reasons")}`,
            head: t("overtimeCheck.why"),
            counts: summary.overtime.reasons,
            name: (k) => t(`overtimeCheck.reason_${k}` as never),
          },
        ]
      : [],
  );
</script>

<svelte:head><title>{page.data.title}</title></svelte:head>

<p><a href={l("/payroll-compliance")}>{t("payrollCompliance.back")}</a></p>

{#if error}
  <ErrorNote testid="error" prefixed message={error} />
{:else if !summary}
  <p>{t("common.loading")}</p>
{:else}
  <h1>{t("nav.payrollCompliance")}: {formatDateRange(summary.period_start, summary.period_end)}</h1>
  <dl class="pc-facts">
    <dt>{t("payrollCompliance.organization")}</dt>
    <dd data-testid="compliance-organization">{summary.organization_ref}</dd>
    <dt>{t("common.status")}</dt>
    <dd><span class="chip">{tv(summary.status)}</span></dd>
    <dt>{t("payrollCompliance.payslips")}</dt>
    <dd data-testid="compliance-payslips">{count(summary.payslips)}</dd>
  </dl>
  <p data-testid="compliance-note">
    {tf("payrollCompliance.note", { floor: summary.small_group_floor })}
  </p>

  {#each tables as table (table.id)}
    {const entries = $derived(Object.entries(table.counts.counts))}
    {#if entries.length > 0}
      <div class="pc-scroll">
        <table data-testid={`compliance-${table.id}`}>
          <caption>{table.caption}</caption>
          <thead>
            <tr>
              <th scope="col">{table.head}</th>
              <th scope="col">{t("payrollCompliance.payslips")}</th>
            </tr>
          </thead>
          <tbody>
            {#each entries as [key, n] (key)}
              <tr>
                <th scope="row">{table.name(key)}</th>
                <td data-testid={`compliance-${table.id}-${key}`}>{count(n)}</td>
              </tr>
            {/each}
          </tbody>
          <tfoot>
            <tr>
              <th scope="row">{t("payrollCompliance.total")}</th>
              <td>{count(table.counts.total)}</td>
            </tr>
          </tfoot>
        </table>
      </div>
    {/if}
  {/each}
{/if}

<style>
  .pc-facts {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 0.25rem 1rem;
  }
  .pc-facts dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .pc-scroll {
    overflow-x: auto;
    margin-block-end: 1.5rem;
  }
  .pc-scroll caption {
    text-align: start;
    font-weight: 600;
  }
  .pc-scroll th[scope="row"] {
    text-transform: none;
  }
</style>

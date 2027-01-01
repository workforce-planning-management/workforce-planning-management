<!--
  Combined-dimension workforce analysis (`/analysis`, WPM-R256, WPM-D209, WPM-T568).
  Allowlisted 1–3 dimension query over headcount, FTE, vacancy, and optional cost,
  with small-cell and complementary suppression. Table and bar chart only; withheld
  cells are shown as withheld, never zero.
-->
<script lang="ts">
  import { page } from "$app/state";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import NoOrganization from "#lib/components/NoOrganization.svelte";
  import OrgPicker from "#lib/components/OrgPicker.svelte";
  import {
    ANALYSIS_DIMENSIONS,
    analyzeWorkforce,
    money,
    type AnalysisCostBasis,
    type AnalysisDimension,
    type AnalysisFigure,
    type AnalysisMeasure,
    type AnalysisTable,
  } from "#lib/api/wpm.js";
  import { t, tf } from "#lib/i18n.svelte.js";
  import {
    DASH,
    formatCentiFte,
    formatDate,
    formatInteger,
  } from "#lib/locale-format.js";
  import { errorText } from "#lib/write.js";

  let org = $state("");
  let dim1 = $state<AnalysisDimension>("organizational_unit");
  let dim2 = $state<"" | AnalysisDimension>("engagement_basis");
  let dim3 = $state<"" | AnalysisDimension>("");

  let wantHeadcount = $state(true);
  let wantFte = $state(true);
  let wantVacancy = $state(false);
  let wantCost = $state(false);
  let costBasis = $state<AnalysisCostBasis>("salary");
  let asOf = $state("");

  let running = $state(false);
  let error = $state<string | null>(null);
  let table = $state<AnalysisTable | null>(null);

  // A table worked out for one organization is never left on screen under another.
  let asked = 0;
  $effect.pre(() => {
    void org;
    asked += 1;
    table = null;
    error = null;
    running = false;
  });

  const chosenDimensions = $derived.by(() => {
    const out: AnalysisDimension[] = [dim1];
    if (dim2 && !out.includes(dim2)) out.push(dim2);
    if (dim3 && !out.includes(dim3)) out.push(dim3);
    return out;
  });

  const chosenMeasures = $derived.by(() => {
    const out: AnalysisMeasure[] = [];
    if (wantHeadcount) out.push("headcount");
    if (wantFte) out.push("fte");
    if (wantVacancy) out.push("vacancy");
    if (wantCost) out.push("cost");
    return out;
  });

  const chartMetric = $derived<AnalysisMeasure>(
    table?.cells[0]?.measures.headcount
      ? "headcount"
      : table?.cells[0]?.measures.fte_centi
        ? "fte"
        : table?.cells[0]?.measures.vacancy_centi
          ? "vacancy"
          : "cost",
  );

  function metricFigure(
    m: AnalysisTable["cells"][number]["measures"],
    kind: AnalysisMeasure,
  ): AnalysisFigure<number> | null {
    switch (kind) {
      case "headcount":
        return m.headcount;
      case "fte":
        return m.fte_centi;
      case "vacancy":
        return m.vacancy_centi;
      case "cost":
        return m.cost_minor;
    }
  }

  const chartMax = $derived.by(() => {
    if (!table) return 0;
    let max = 0;
    for (const cell of table.cells) {
      const fig = metricFigure(cell.measures, chartMetric);
      if (fig?.status === "shown" && fig.value > max) max = fig.value;
    }
    return max;
  });

  const chartRows = $derived.by(() => {
    if (!table) return [];
    return table.cells.map((cell) => {
      const fig = metricFigure(cell.measures, chartMetric);
      return {
        id: cell.key.join("|"),
        label: cell.key
          .map((v) => (v === "unknown" ? t("analysis.unknown") : v))
          .join(" · "),
        shown: fig?.status === "shown",
        width: barWidth(fig),
        text: formatFigure(fig, chartMetric),
      };
    });
  });

  function formatFigure(
    fig: AnalysisFigure<number> | null,
    kind: AnalysisMeasure,
  ): string {
    if (!fig) return DASH;
    if (fig.status === "withheld") return t("analysis.withheld");
    if (fig.status === "unknown") return t("analysis.unknown");
    switch (kind) {
      case "headcount":
        return formatInteger(fig.value);
      case "fte":
      case "vacancy":
        return formatCentiFte(fig.value);
      case "cost":
        // No currency is mixed or unknown currencies: a sum in one of them would be made up (WPM-T884).
        return table?.currency
          ? money(fig.value, table.currency)
          : t("analysis.unknown");
    }
  }

  function barWidth(fig: AnalysisFigure<number> | null): number {
    if (!fig || fig.status !== "shown" || chartMax <= 0) return 0;
    if (chartMetric === "cost" && !table?.currency) return 0;
    return Math.max(2, Math.round((fig.value / chartMax) * 100));
  }

  async function runAnalysis(event: SubmitEvent) {
    event.preventDefault();
    if (!org || running) return;
    if (chosenMeasures.length === 0) {
      error = t("analysis.pickMeasure");
      return;
    }
    running = true;
    error = null;
    const request = ++asked;
    try {
      const answer = await analyzeWorkforce({
        organization: org,
        dimensions: chosenDimensions,
        measures: chosenMeasures,
        ...(wantCost ? { cost_basis: costBasis } : {}),
        ...(asOf ? { as_of: asOf } : {}),
      });
      if (request === asked) table = answer;
    } catch (cause) {
      if (request !== asked) return;
      table = null;
      error = errorText(cause);
    } finally {
      if (request === asked) running = false;
    }
  }
</script>

<svelte:head><title>{page.data.title}</title></svelte:head>

<h1>{t("nav.analysis")}</h1>
<p class="muted">{t("analysis.lead")}</p>

<div class="form"><OrgPicker bind:value={org} /></div>

{#if !org}
  <NoOrganization />
{:else}
  <section class="panel" aria-labelledby="analysis-query-heading">
    <h2 id="analysis-query-heading">{t("analysis.queryHeading")}</h2>
    <form
      class="form"
      data-testid="analysis-form"
      onsubmit={(e) => void runAnalysis(e)}
    >
      <label>
        {t("analysis.dim1")}
        <select bind:value={dim1} data-testid="analysis-dim-1">
          {#each ANALYSIS_DIMENSIONS as d (d)}
            <option value={d}>{t(`analysis.dim.${d}`)}</option>
          {/each}
        </select>
      </label>

      <label>
        {t("analysis.dim2")}
        <select bind:value={dim2} data-testid="analysis-dim-2">
          <option value="">{t("analysis.dimNone")}</option>
          {#each ANALYSIS_DIMENSIONS as d (d)}
            <option value={d}>{t(`analysis.dim.${d}`)}</option>
          {/each}
        </select>
      </label>

      <label>
        {t("analysis.dim3")}
        <select bind:value={dim3} data-testid="analysis-dim-3">
          <option value="">{t("analysis.dimNone")}</option>
          {#each ANALYSIS_DIMENSIONS as d (d)}
            <option value={d}>{t(`analysis.dim.${d}`)}</option>
          {/each}
        </select>
      </label>

      <fieldset class="measures">
        <legend>{t("analysis.measuresLegend")}</legend>
        <label>
          <input
            type="checkbox"
            bind:checked={wantHeadcount}
            data-testid="measure-headcount"
          />
          {t("analysis.measure.headcount")}
        </label>
        <label>
          <input
            type="checkbox"
            bind:checked={wantFte}
            data-testid="measure-fte"
          />
          {t("analysis.measure.fte")}
        </label>
        <label>
          <input
            type="checkbox"
            bind:checked={wantVacancy}
            data-testid="measure-vacancy"
          />
          {t("analysis.measure.vacancy")}
        </label>
        <label>
          <input
            type="checkbox"
            bind:checked={wantCost}
            data-testid="measure-cost"
          />
          {t("analysis.measure.cost")}
        </label>
      </fieldset>

      {#if wantCost}
        <label>
          {t("analysis.costBasisLabel")}
          <select bind:value={costBasis} data-testid="analysis-cost-basis">
            <option value="salary">{t("analysis.costBasis.salary")}</option>
            <option value="post_grade">
              {t("analysis.costBasis.post_grade")}
            </option>
          </select>
        </label>
      {/if}

      <label>
        {t("analysis.asOf")}
        <input type="date" bind:value={asOf} data-testid="analysis-as-of" />
      </label>

      <button type="submit" disabled={running} data-testid="run-analysis">
        {t("analysis.run")}
      </button>
    </form>
  </section>

  {#if error}
    <ErrorNote testid="analysis-error" message={error} />
  {/if}

  {#if table}
    <section class="panel" data-testid="analysis-results">
      <h2>{t("analysis.resultsHeading")}</h2>
      <p class="muted" data-testid="analysis-meta">
        {tf("analysis.metaLine", {
          date: formatDate(table.as_of),
          floor: formatInteger(table.min_group),
        })}
        {#if table.cost_basis}
          {" · "}
          {tf("analysis.costBasisNote", {
            basis: t(`analysis.costBasis.${table.cost_basis}`),
          })}
          {#if !table.salary_visible}
            {" · "}
            {t("analysis.costWithheldNotice")}
          {:else if !table.currency}
            {" · "}
            <span data-testid="analysis-no-currency">
              {t("analysis.costNoCurrency")}
            </span>
          {/if}
        {/if}
      </p>

      {#if table.cells.length === 0}
        <p class="muted" data-testid="analysis-empty">
          {t("analysis.empty")}
        </p>
      {:else}
        <div class="table-wrap">
          <table data-testid="analysis-table">
            <thead>
              <tr>
                {#each table.dimensions as dim (dim)}
                  <th scope="col">{t(`analysis.dim.${dim}`)}</th>
                {/each}
                {#if table.grand_total.headcount !== null}
                  <th scope="col" class="num">
                    {t("analysis.measure.headcount")}
                  </th>
                {/if}
                {#if table.grand_total.fte_centi !== null}
                  <th scope="col" class="num">{t("analysis.measure.fte")}</th>
                {/if}
                {#if table.grand_total.vacancy_centi !== null}
                  <th scope="col" class="num">
                    {t("analysis.measure.vacancy")}
                  </th>
                {/if}
                {#if table.grand_total.cost_minor !== null}
                  <th scope="col" class="num">{t("analysis.measure.cost")}</th>
                {/if}
              </tr>
            </thead>
            <tbody>
              {#each table.cells as cell, i (cell.key.join("|"))}
                <tr
                  data-testid={`analysis-row-${i}`}
                  data-suppressed={cell.suppressed ? "true" : "false"}
                >
                  {#each cell.key as val, j (j)}
                    <td>{val === "unknown" ? t("analysis.unknown") : val}</td>
                  {/each}
                  {#if table.grand_total.headcount !== null}
                    <td class="num">
                      {formatFigure(cell.measures.headcount, "headcount")}
                    </td>
                  {/if}
                  {#if table.grand_total.fte_centi !== null}
                    <td class="num">
                      {formatFigure(cell.measures.fte_centi, "fte")}
                    </td>
                  {/if}
                  {#if table.grand_total.vacancy_centi !== null}
                    <td class="num">
                      {formatFigure(cell.measures.vacancy_centi, "vacancy")}
                    </td>
                  {/if}
                  {#if table.grand_total.cost_minor !== null}
                    <td class="num">
                      {formatFigure(cell.measures.cost_minor, "cost")}
                    </td>
                  {/if}
                </tr>
              {/each}
            </tbody>
            <tfoot>
              <tr data-testid="analysis-grand-total">
                <th scope="row" colspan={table.dimensions.length}>
                  {t("analysis.grandTotal")}
                </th>
                {#if table.grand_total.headcount !== null}
                  <td class="num">
                    {formatFigure(table.grand_total.headcount, "headcount")}
                  </td>
                {/if}
                {#if table.grand_total.fte_centi !== null}
                  <td class="num">
                    {formatFigure(table.grand_total.fte_centi, "fte")}
                  </td>
                {/if}
                {#if table.grand_total.vacancy_centi !== null}
                  <td class="num">
                    {formatFigure(table.grand_total.vacancy_centi, "vacancy")}
                  </td>
                {/if}
                {#if table.grand_total.cost_minor !== null}
                  <td class="num">
                    {formatFigure(table.grand_total.cost_minor, "cost")}
                  </td>
                {/if}
              </tr>
            </tfoot>
          </table>
        </div>

        <h3>
          {tf("analysis.chartHeading", {
            measure: t(`analysis.measure.${chartMetric}`),
          })}
        </h3>
        <ol class="chart" data-testid="analysis-chart">
          {#each chartRows as row, i (row.id)}
            <li class="chart-row" data-testid={`chart-row-${i}`}>
              <span class="chart-label">{row.label}</span>
              <span class="chart-track">
                {#if row.shown}
                  <span
                    class="chart-bar"
                    style={`inline-size: ${row.width}%`}
                  ></span>
                {/if}
              </span>
              <span class="chart-val">{row.text}</span>
            </li>
          {/each}
        </ol>
      {/if}
    </section>
  {/if}
{/if}

<style>
  .measures {
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem;
    border: 1px solid var(--border, currentColor);
    border-radius: 0.25rem;
    padding-block: 0.5rem;
    padding-inline: 0.75rem;
  }
  .table-wrap {
    overflow-x: auto;
  }
  .num {
    text-align: end;
    font-variant-numeric: tabular-nums;
  }
  .chart {
    list-style: none;
    padding-inline-start: 0;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }
  .chart-row {
    display: grid;
    grid-template-columns: minmax(10rem, 16rem) 1fr minmax(5rem, auto);
    align-items: center;
    gap: 0.75rem;
  }
  .chart-track {
    display: block;
    block-size: 0.9rem;
    background: var(--surface-subtle, rgba(127, 127, 127, 0.2));
    border-radius: 0.2rem;
    overflow: hidden;
  }
  .chart-bar {
    display: block;
    block-size: 100%;
    background: var(--accent, currentColor);
  }
  .chart-val {
    text-align: end;
    font-variant-numeric: tabular-nums;
  }
</style>

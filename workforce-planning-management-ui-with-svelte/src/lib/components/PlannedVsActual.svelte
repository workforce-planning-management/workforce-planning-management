<script lang="ts">
  // Pool-level planned-versus-actual variance (WPM-R260, WPM-D211, WPM-T564).
  // Aggregate per skill pool, demand source and calendar month — never names a person.
  // An unrecorded month stays unknown ("—"), distinct from a recorded 0.00.
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import WriteResult from "#lib/components/WriteResult.svelte";
  import {
    plannedVsActual,
    recordPoolActual,
    type PlannedVsActualReport,
    type PoolActualSource,
  } from "#lib/api/wpm.js";
  import { t, tf } from "#lib/i18n.svelte.js";
  import {
    DASH,
    formatCentiFte,
    formatDateTime,
    formatMonth,
    formatNumber,
    formatSigned,
    numberToInput,
    parseScaled,
  } from "#lib/locale-format.js";
  import { latestOnly, unreadText } from "#lib/loader.svelte.js";
  import { attempt, type Failure } from "#lib/write.js";

  interface Props {
    org: string;
    pools: ReadonlyArray<{ pid: string; name: string }>;
    reload?: number;
  }

  let { org, pools, reload = 0 }: Props = $props();

  let report = $state<PlannedVsActualReport | null>(null);
  let loadError = $state<string | null>(null);
  let loading = $state(false);
  let localReload = $state(0);

  let actualPool = $state("");
  let actualSourceRef = $state("");
  let actualMonth = $state("");
  let actualFte = $state("0");
  let actualSource = $state<PoolActualSource>("pool_owner");
  let validationError = $state<string | null>(null);
  let failed = $state<Failure | null>(null);

  const guard = latestOnly();

  $effect(() => {
    const chosen = org;
    void reload;
    void localReload;
    if (!chosen) {
      report = null;
      loadError = null;
      return;
    }
    const current = guard.begin();
    loading = true;
    void (async () => {
      try {
        const loaded = await plannedVsActual(chosen);
        if (!current()) return;
        report = loaded;
        loadError = null;
      } catch (cause) {
        if (!current()) return;
        report = null;
        loadError = unreadText(cause);
      } finally {
        if (current()) loading = false;
      }
    })();
  });

  function formatSignedCentiFte(centi: number | null): string {
    if (centi === null) return DASH;
    return formatSigned(Number(`${Math.trunc(centi)}e-2`), {
      minimumFractionDigits: 2,
      maximumFractionDigits: 2,
    });
  }

  async function saveActual(event: SubmitEvent) {
    event.preventDefault();
    const fteCenti = parseScaled(actualFte, 2);
    if (fteCenti === null || fteCenti < 0) {
      validationError = tf("common.badNumberAtLeast", {
        field: t("cap.pva.actualFte"),
        min: 0,
        example: numberToInput(0.8),
      });
      return;
    }
    validationError = null;
    failed = await attempt(() =>
      recordPoolActual({
        pool_pid: actualPool,
        source_ref: actualSourceRef,
        month: actualMonth,
        actual_fte_centi: fteCenti,
        source: actualSource,
      }),
    );
    if (!failed) localReload += 1;
  }
</script>

<section class="panel" data-testid="planned-vs-actual" aria-labelledby="pva-heading">
  <h2 id="pva-heading">{t("cap.pva.title")}</h2>
  <p class="muted small">{t("cap.pva.lead")}</p>

  {#if loadError}
    <ErrorNote testid="pva-error" message={loadError} />
  {:else if loading && report === null}
    <p>{t("common.loading")}</p>
  {:else if report !== null}
    <p data-testid="pva-basis">
      {t("cap.pva.basis")}:
      <strong>{t(`cap.pva.basisKind.${report.planned_basis}`)}</strong>
    </p>

    {#if report.series.length === 0}
      <p class="muted" data-testid="pva-none">{t("cap.pva.none")}</p>
    {:else}
      {#each report.series as s (`${s.pool_pid}:${s.source_ref}`)}
        <div class="series" data-testid={`pva-series-${s.pool_pid}`}>
          <h3>
            {s.pool_name} — <code>{s.source_ref}</code>
          </h3>
          <p class="summary" data-testid={`pva-cumulative-${s.pool_pid}`}>
            {tf("cap.pva.cumulativeLine", {
              planned: formatCentiFte(s.cumulative.planned_fte_centi),
              plannedKnown: formatCentiFte(
                s.cumulative.planned_for_known_months_fte_centi,
              ),
              actual: formatCentiFte(s.cumulative.actual_fte_centi),
              variance: formatSignedCentiFte(s.cumulative.variance_fte_centi),
            })}
            {" · "}
            {#if s.cumulative.complete}
              {tf("cap.pva.complete", {
                known: formatNumber(s.cumulative.known_months),
              })}
            {:else}
              {tf("cap.pva.partial", {
                known: formatNumber(s.cumulative.known_months),
                unknown: formatNumber(s.cumulative.unknown_months),
              })}
            {/if}
          </p>

          <div class="table-wrap">
            <table data-testid={`pva-table-${s.pool_pid}`}>
              <thead>
                <tr>
                  <th scope="col">{t("common.month")}</th>
                  <th scope="col" class="num">{t("cap.pva.colPlanned")}</th>
                  <th scope="col" class="num">{t("cap.pva.colActual")}</th>
                  <th scope="col" class="num">{t("cap.pva.colVariance")}</th>
                  <th scope="col">{t("cap.pva.colStatus")}</th>
                  <th scope="col">{t("cap.pva.colSource")}</th>
                  <th scope="col">{t("cap.pva.colRecorded")}</th>
                  <th scope="col" class="num">{t("cap.pva.colAge")}</th>
                </tr>
              </thead>
              <tbody>
                {#each s.months as row, i (row.month)}
                  <tr
                    data-testid={`pva-row-${s.pool_pid}-${i}`}
                    data-status={row.status}
                  >
                    <td>{formatMonth(row.month)}</td>
                    <td class="num">{formatCentiFte(row.planned_fte_centi)}</td>
                    <td class="num">{formatCentiFte(row.actual_fte_centi)}</td>
                    <td class="num">
                      {formatSignedCentiFte(row.variance_fte_centi)}
                    </td>
                    <td>{t(`cap.pva.status.${row.status}`)}</td>
                    <td>
                      {row.actual_source
                        ? t(`cap.pva.source.${row.actual_source}`)
                        : DASH}
                    </td>
                    <td>{formatDateTime(row.recorded_at)}</td>
                    <td class="num">
                      {row.age_days !== null
                        ? tf("cap.pva.ageDays", {
                            days: formatNumber(row.age_days),
                          })
                        : DASH}
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        </div>
      {/each}
    {/if}
  {/if}

  <h3>{t("cap.pva.recordTitle")}</h3>
  <form
    class="form"
    data-testid="record-actual-form"
    onsubmit={(e) => void saveActual(e)}
  >
    <label>
      {t("cap.pool")}
      <select bind:value={actualPool} required data-testid="actual-pool">
        <option value="" disabled></option>
        {#each pools as p (p.pid)}
          <option value={p.pid}>{p.name}</option>
        {/each}
      </select>
    </label>
    <label>
      {t("cap.pva.sourceRef")}
      <input
        bind:value={actualSourceRef}
        required
        data-testid="actual-source-ref"
      />
    </label>
    <label>
      {t("common.month")}
      <input
        type="date"
        bind:value={actualMonth}
        required
        data-testid="actual-month"
      />
    </label>
    <label>
      {t("cap.pva.actualFte")}
      <input
        inputmode="decimal"
        bind:value={actualFte}
        required
        data-testid="actual-fte"
      />
    </label>
    <label>
      {t("cap.pva.colSource")}
      <select bind:value={actualSource} data-testid="actual-source">
        <option value="pool_owner">{t("cap.pva.source.pool_owner")}</option>
        <option value="ppm">{t("cap.pva.source.ppm")}</option>
      </select>
    </label>
    <button type="submit" data-testid="save-actual">
      {t("cap.pva.saveActual")}
    </button>
  </form>
  {#if validationError}
    <ErrorNote testid="actual-validation-error" message={validationError} />
  {/if}
  <WriteResult {failed} />
</section>

<style>
  .small {
    font-size: 0.82rem;
  }
  .series {
    margin-block-start: 1rem;
  }
  .summary {
    margin-block-end: 0.5rem;
  }
  .table-wrap {
    overflow-x: auto;
  }
  .num {
    text-align: end;
    font-variant-numeric: tabular-nums;
  }
</style>

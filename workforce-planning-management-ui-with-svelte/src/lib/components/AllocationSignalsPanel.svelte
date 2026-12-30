<script lang="ts">
  // Allocation signals: under-use (slack), critical-service claim conflicts, and advisory
  // reallocation suggestions with evidence (WPM-R259, WPM-D210, WPM-T563). Never names people
  // and never applies suggestions automatically.
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import {
    capacitySignals,
    type CapacitySignalsReport,
  } from "#lib/api/wpm.js";
  import { t, tf } from "#lib/i18n.svelte.js";
  import {
    formatCentiFte,
    formatMonth,
    formatNumber,
  } from "#lib/locale-format.js";
  import { latestOnly, unreadText } from "#lib/loader.svelte.js";

  interface Props {
    org: string;
    reload?: number;
  }

  let { org, reload = 0 }: Props = $props();

  let report = $state<CapacitySignalsReport | null>(null);
  let loadError = $state<string | null>(null);
  let loading = $state(false);

  const guard = latestOnly();

  $effect(() => {
    const chosen = org;
    void reload;
    if (!chosen) {
      report = null;
      loadError = null;
      return;
    }
    const current = guard.begin();
    loading = true;
    void (async () => {
      try {
        const loaded = await capacitySignals(chosen);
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

  const slackRows = $derived(
    (report?.pools ?? []).flatMap((p) =>
      p.cells
        .filter((c) => c.status === "slack" && c.free_fte_centi !== null)
        .map((c) => ({
          poolPid: p.pool_pid,
          poolName: p.pool_name,
          month: c.month,
          freeCenti: c.free_fte_centi ?? 0,
        })),
    ),
  );
</script>

<section
  class="panel"
  data-testid="allocation-signals-panel"
  aria-labelledby="signals-heading"
>
  <h2 id="signals-heading">{t("cap.signals.title")}</h2>
  <p class="muted small">{t("cap.signals.lead")}</p>

  {#if loadError}
    <ErrorNote testid="signals-error" message={loadError} />
  {:else if loading && report === null}
    <p>{t("common.loading")}</p>
  {:else if report !== null}
    <p class="muted small" data-testid="signals-threshold">
      {tf("cap.signals.threshold", {
        percent: formatNumber(report.slack_threshold_bp / 100),
      })}
    </p>

    <h3>{t("cap.signals.slackTitle")}</h3>
    {#if slackRows.length === 0}
      <p class="muted" data-testid="signals-no-slack">
        {t("cap.signals.noSlack")}
      </p>
    {:else}
      <div class="table-wrap">
        <table data-testid="signals-slack-table">
          <thead>
            <tr>
              <th scope="col">{t("cap.pool")}</th>
              <th scope="col">{t("common.month")}</th>
              <th scope="col" class="num">{t("cap.signals.freeFte")}</th>
            </tr>
          </thead>
          <tbody>
            {#each slackRows as row, i (`${row.poolPid}:${i}`)}
              <tr data-testid={`signal-slack-row-${i}`}>
                <td>{row.poolName}</td>
                <td>{formatMonth(row.month)}</td>
                <td class="num">{formatCentiFte(row.freeCenti)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}

    <h3>{t("cap.signals.conflictsTitle")}</h3>
    {#if report.critical_conflicts.length === 0}
      <p class="muted" data-testid="signals-no-conflicts">
        {t("cap.signals.noConflicts")}
      </p>
    {:else}
      <div class="table-wrap">
        <table data-testid="signals-conflicts-table">
          <thead>
            <tr>
              <th scope="col">{t("cap.pool")}</th>
              <th scope="col">{t("common.month")}</th>
              <th scope="col">{t("cap.floors.serviceRef")}</th>
              <th scope="col">{t("cap.signals.conflictingClaims")}</th>
              <th scope="col" class="num">{t("cap.signals.shortfallFte")}</th>
            </tr>
          </thead>
          <tbody>
            {#each report.critical_conflicts as c, i (`${c.pool_pid}:${c.service_ref}:${i}`)}
              <tr data-testid={`signal-conflict-row-${i}`}>
                <td>{c.pool_name}</td>
                <td>{formatMonth(c.month)}</td>
                <td><code>{c.service_ref}</code></td>
                <td>
                  {#each c.claims as claim, j (claim.claim_pid)}
                    {#if j > 0}{", "}{/if}
                    <code>{claim.source_ref}</code>
                  {/each}
                </td>
                <td class="num">{formatCentiFte(c.shortfall_centi)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}

    <h3>{t("cap.signals.suggestionsTitle")}</h3>
    {#if report.reallocation_suggestions.length === 0}
      <p class="muted" data-testid="signals-no-suggestions">
        {t("cap.signals.noSuggestions")}
      </p>
    {:else}
      <div class="table-wrap">
        <table data-testid="signals-suggestions-table">
          <thead>
            <tr>
              <th scope="col">{t("common.month")}</th>
              <th scope="col">{t("cap.signals.fromPool")}</th>
              <th scope="col">{t("cap.signals.toPool")}</th>
              <th scope="col" class="num">{t("cap.signals.qualifiedCount")}</th>
              <th scope="col" class="num">{t("cap.signals.movableFte")}</th>
            </tr>
          </thead>
          <tbody>
            {#each report.reallocation_suggestions as s, i (`${s.from_pool_pid}:${s.to_pool_pid}:${i}`)}
              <tr data-testid={`signal-suggestion-row-${i}`}>
                <td>{formatMonth(s.month)}</td>
                <td>{s.from_pool_name}</td>
                <td>{s.to_pool_name}</td>
                <td class="num">{formatNumber(s.qualified_member_count)}</td>
                <td class="num">{formatCentiFte(s.movable_fte_centi)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  {/if}
</section>

<style>
  .small {
    font-size: 0.82rem;
  }
  .table-wrap {
    overflow-x: auto;
    margin-block: 0.75rem;
  }
  .num {
    text-align: end;
    font-variant-numeric: tabular-nums;
  }
</style>

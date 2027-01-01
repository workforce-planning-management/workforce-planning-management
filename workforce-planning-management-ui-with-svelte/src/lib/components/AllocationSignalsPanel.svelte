<script lang="ts">
  // Allocation signals: under-use (slack), critical-service claim conflicts, and advisory
  // reallocation suggestions with evidence (WPM-R259, WPM-D210, WPM-T563). Never names people
  // and never applies suggestions automatically.
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import WriteResult from "#lib/components/WriteResult.svelte";
  import {
    capacitySettings,
    capacitySignals,
    setCapacitySettings,
    type CapacitySignalsReport,
  } from "#lib/api/wpm.js";
  import { t, tf } from "#lib/i18n.svelte.js";
  import {
    formatCentiFte,
    formatMonth,
    formatNumber,
    numberToInput,
    parseScaled,
  } from "#lib/locale-format.js";
  import { latestOnly, unreadText } from "#lib/loader.svelte.js";
  import { attempt, type Failure } from "#lib/write.js";

  interface Props {
    org: string;
    reload?: number;
  }

  let { org, reload = 0 }: Props = $props();

  let report = $state<CapacitySignalsReport | null>(null);
  let loadError = $state<string | null>(null);
  let loading = $state(false);
  let localReload = $state(0);
  let thresholdText = $state("");
  let thresholdBad = $state<string | null>(null);
  let failed = $state<Failure | null>(null);

  const guard = latestOnly();

  // One organization's signals are never left on screen under another.
  $effect.pre(() => {
    void org;
    report = null;
    loadError = null;
    thresholdText = "";
    thresholdBad = null;
    failed = null;
  });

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

  async function saveThreshold(event: SubmitEvent) {
    event.preventDefault();
    // Hundredths of a percent are basis points.
    const bp = parseScaled(thresholdText, 2);
    if (bp === null || bp < 1 || bp > 10_000) {
      thresholdBad = tf("common.badNumber", {
        field: t("cap.signals.thresholdLabel"),
        min: numberToInput(0.01),
        max: numberToInput(100),
        example: numberToInput(80),
      });
      return;
    }
    thresholdBad = null;
    const chosen = org;
    failed = await attempt(async () => {
      // The write clears a work-in-progress limit it is not given, so the one in force goes with it.
      const { wip_limit } = await capacitySettings(chosen);
      await setCapacitySettings({
        organization_ref: chosen,
        ...(wip_limit === null ? {} : { wip_limit }),
        slack_threshold_bp: bp,
      });
      thresholdText = "";
      localReload += 1;
    });
  }

  // A month with no demand recorded is not known to have room or to have none (WPM-R259, WPM-T883).
  const unknownCells = $derived(
    (report?.pools ?? [])
      .flatMap((p) => p.cells)
      .filter((c) => c.status === "unknown").length,
  );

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
    <form
      class="form"
      data-testid="signals-threshold-form"
      onsubmit={(e) => void saveThreshold(e)}
    >
      <label>
        {t("cap.signals.thresholdLabel")}
        <input
          inputmode="decimal"
          bind:value={thresholdText}
          required
          data-testid="signals-threshold-percent"
        />
      </label>
      <button type="submit">{t("cap.signals.thresholdSave")}</button>
    </form>
    {#if thresholdBad}
      <ErrorNote testid="signals-threshold-bad" message={thresholdBad} />
    {/if}
    <WriteResult {failed} />

    <h3>{t("cap.signals.slackTitle")}</h3>
    {#if unknownCells > 0}
      <p data-testid="signals-unknown">
        {tf("cap.signals.unknownMonths", {
          count: formatNumber(unknownCells),
        })}
      </p>
    {/if}
    {#if slackRows.length === 0 && unknownCells === 0}
      <p class="muted" data-testid="signals-no-slack">
        {t("cap.signals.noSlack")}
      </p>
    {:else if slackRows.length > 0}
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
                <td class="num">
                  {c.standing === "unknown"
                    ? t("cap.signals.shortfallUnknown")
                    : formatCentiFte(c.shortfall_centi)}
                </td>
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

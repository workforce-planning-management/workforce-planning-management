<script lang="ts">
  // Scenario lineage, immutable numbered versions, side-by-side comparison, and adoption
  // (WPM-R261, WPM-D212, WPM-T566). Aggregate & hypothetical only; never touches live worker rows.
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import WriteResult from "#lib/components/WriteResult.svelte";
  import { ApiError } from "#lib/api/client.js";
  import {
    adoptScenarioPlan,
    comparePlanVersions,
    copyPlanAsScenario,
    listPlanVersions,
    publishPlanVersion,
    setPlanLevers,
    type PlanVersionRow,
    type VersionComparisonReport,
  } from "#lib/api/wpm.js";
  import { t, tf } from "#lib/i18n.svelte.js";
  import {
    DASH,
    formatCentiFte,
    formatDate,
    formatNumber,
  } from "#lib/locale-format.js";
  import { latestOnly, unreadText } from "#lib/loader.svelte.js";
  import { attempt, sure, type Failure } from "#lib/write.js";

  interface Props {
    planPid: string;
    planName: string;
    planStatus: string;
    onCopied?: (newPlanPid: string) => void;
    onAdopted?: () => void;
  }

  let { planPid, planName, planStatus, onCopied, onAdopted }: Props = $props();

  let versions = $state<PlanVersionRow[]>([]);
  let loadError = $state<string | null>(null);
  let loading = $state(false);
  let localReload = $state(0);

  let copyName = $state("");
  let freezeFrom = $state("");
  let lagMonths = $state("");
  let picked = $state<string[]>([]);
  let comparison = $state<VersionComparisonReport | null>(null);
  let compareError = $state<string | null>(null);
  let failed = $state<Failure | null>(null);

  const guard = latestOnly();

  $effect(() => {
    const pid = planPid;
    void localReload;
    if (!pid) {
      versions = [];
      loadError = null;
      return;
    }
    const current = guard.begin();
    loading = true;
    void (async () => {
      try {
        const loaded = await listPlanVersions(pid);
        if (!current()) return;
        versions = loaded;
        loadError = null;
      } catch (cause) {
        if (!current()) return;
        versions = [];
        loadError =
          cause instanceof ApiError && cause.status === 404
            ? null
            : unreadText(cause);
      } finally {
        if (current()) loading = false;
      }
    })();
  });

  const publishedVersions = $derived(
    versions.filter((v) => v.state === "published"),
  );

  function togglePick(pid: string) {
    if (picked.includes(pid)) {
      picked = picked.filter((x) => x !== pid);
    } else if (picked.length < 4) {
      picked = [...picked, pid];
    }
  }

  async function doCopy(event: SubmitEvent) {
    event.preventDefault();
    const trimmed = copyName.trim();
    if (!trimmed) return;
    failed = await attempt(async () => {
      const created = await copyPlanAsScenario(planPid, { name: trimmed });
      copyName = "";
      onCopied?.(created.pid);
    });
  }

  async function doSaveLevers(event: SubmitEvent) {
    event.preventDefault();
    const lagText = String(lagMonths ?? "").trim();
    const parsedLag = lagText === "" ? null : Number.parseInt(lagText, 10);
    failed = await attempt(async () => {
      await setPlanLevers(planPid, {
        hiring_freezes: freezeFrom
          ? [{ scope: { scope: "all" }, from_month: freezeFrom }]
          : [],
        recruitment_lags:
          parsedLag !== null && Number.isFinite(parsedLag)
            ? [{ scope: { scope: "default" }, lag_months: parsedLag }]
            : [],
      });
      localReload += 1;
    });
  }

  async function doPublish() {
    failed = await attempt(async () => {
      await publishPlanVersion(planPid);
      localReload += 1;
    });
  }

  async function doCompare() {
    compareError = null;
    if (picked.length < 2 || picked.length > 4) {
      compareError = t("plan.versions.compareBounds");
      return;
    }
    failed = await attempt(async () => {
      comparison = await comparePlanVersions(picked);
    });
  }

  async function doAdopt() {
    if (!sure(t("plan.versions.adoptButton"), planName)) return;
    failed = await attempt(async () => {
      await adoptScenarioPlan(planPid);
      onAdopted?.();
    });
  }
</script>

<section
  class="panel"
  data-testid="scenario-versions-panel"
  aria-labelledby="scenario-versions-heading"
>
  <h2 id="scenario-versions-heading">{t("plan.versions.title")}</h2>
  <p class="muted small">{t("plan.versions.lead")}</p>

  <form
    class="form"
    data-testid="scenario-copy-form"
    onsubmit={(e) => void doCopy(e)}
  >
    <label>
      {t("plan.versions.copyName")}
      <input bind:value={copyName} required data-testid="scenario-copy-name" />
    </label>
    <button type="submit" data-testid="scenario-copy-submit">
      {t("plan.versions.copyButton")}
    </button>
  </form>

  {#if planStatus !== "archived"}
    <form
      class="form"
      data-testid="scenario-levers-form"
      onsubmit={(e) => void doSaveLevers(e)}
    >
      <label>
        {t("plan.versions.freezeFrom")}
        <input
          type="date"
          bind:value={freezeFrom}
          data-testid="scenario-freeze-from"
        />
      </label>
      <label>
        {t("plan.versions.lagMonths")}
        <input
          type="number"
          min="0"
          max="36"
          bind:value={lagMonths}
          data-testid="scenario-lag-months"
        />
      </label>
      <button type="submit" data-testid="scenario-save-levers">
        {t("plan.versions.saveLevers")}
      </button>
      <button
        type="button"
        data-testid="scenario-publish-version"
        onclick={() => void doPublish()}
      >
        {t("plan.versions.publishButton")}
      </button>
      {#if planStatus === "draft"}
        <button
          type="button"
          data-testid="scenario-adopt"
          onclick={() => void doAdopt()}
        >
          {t("plan.versions.adoptButton")}
        </button>
      {/if}
    </form>
  {/if}

  {#if loadError}
    <ErrorNote testid="scenario-versions-error" message={loadError} />
  {:else if loading && versions.length === 0}
    <p>{t("common.loading")}</p>
  {:else if versions.length === 0}
    <p class="muted" data-testid="scenario-versions-none">
      {t("plan.versions.none")}
    </p>
  {:else}
    <div class="table-wrap">
      <table data-testid="scenario-versions-table">
        <thead>
          <tr>
            <th scope="col">{t("plan.versions.colCompare")}</th>
            <th scope="col">{t("plan.versions.colVersion")}</th>
            <th scope="col">{t("plan.versions.colState")}</th>
            <th scope="col">{t("plan.versions.colPublishedBy")}</th>
            <th scope="col">{t("plan.versions.colPublishedOn")}</th>
            <th scope="col" class="num">{t("plan.versions.colTargetHc")}</th>
            <th scope="col" class="num">{t("plan.versions.colUnmetFte")}</th>
          </tr>
        </thead>
        <tbody>
          {#each versions as v, i (v.pid)}
            <tr data-testid={`scenario-version-row-${i}`}>
              <td>
                {#if v.state === "published"}
                  <input
                    type="checkbox"
                    checked={picked.includes(v.pid)}
                    onchange={() => togglePick(v.pid)}
                    aria-label={tf("plan.versions.pickVersion", {
                      version: formatNumber(v.version_number),
                    })}
                    data-testid={`scenario-pick-${i}`}
                  />
                {:else}
                  {DASH}
                {/if}
              </td>
              <td>{tf("plan.versions.versionNum", { n: v.version_number })}</td>
              <td>{t(`plan.versions.state.${v.state}`)}</td>
              <td>{v.published_by ?? DASH}</td>
              <td>{v.published_on ? formatDate(v.published_on) : DASH}</td>
              <td class="num">
                {v.forecast_snapshot?.total_target_headcount !== undefined
                  ? formatNumber(v.forecast_snapshot.total_target_headcount)
                  : DASH}
              </td>
              <td class="num">
                {v.forecast_snapshot?.total_unmet_centi !== undefined
                  ? formatCentiFte(v.forecast_snapshot.total_unmet_centi)
                  : DASH}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>

    {#if publishedVersions.length >= 2}
      <button
        type="button"
        data-testid="scenario-compare-submit"
        onclick={() => void doCompare()}
      >
        {t("plan.versions.compareButton")}
      </button>
    {/if}
  {/if}

  {#if compareError}
    <ErrorNote testid="scenario-compare-error" message={compareError} />
  {/if}

  {#if comparison !== null}
    <div class="table-wrap" data-testid="scenario-comparison">
      <h3>{t("plan.versions.compareTitle")}</h3>
      <table>
        <thead>
          <tr>
            <th scope="col">{t("plan.versions.colPlan")}</th>
            <th scope="col">{t("plan.versions.colVersion")}</th>
            <th scope="col" class="num">{t("plan.versions.colTargetHc")}</th>
            <th scope="col" class="num">{t("plan.versions.colUnmetFte")}</th>
            <th scope="col">{t("plan.versions.colLevers")}</th>
          </tr>
        </thead>
        <tbody>
          {#each comparison.versions as row, i (row.pid)}
            <tr data-testid={`scenario-compare-row-${i}`}>
              <td>{row.plan_name}</td>
              <td>{tf("plan.versions.versionNum", { n: row.version_number })}</td>
              <td class="num">{formatNumber(row.total_target_headcount)}</td>
              <td class="num">{formatCentiFte(row.total_unmet_centi)}</td>
              <td>
                {row.levers_applied.length > 0
                  ? row.levers_applied.join(", ")
                  : DASH}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}

  <WriteResult {failed} />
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

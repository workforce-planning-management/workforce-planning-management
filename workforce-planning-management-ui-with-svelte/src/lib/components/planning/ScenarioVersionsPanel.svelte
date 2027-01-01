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
    type ScenarioLeverSet,
    type VersionComparisonReport,
  } from "#lib/api/wpm.js";
  import { t, tf } from "#lib/i18n.svelte.js";
  import {
    DASH,
    formatCentiFte,
    formatDate,
    formatList,
    formatNumber,
    formatSigned,
  } from "#lib/locale-format.js";
  import { latestOnly, unreadText } from "#lib/loader.svelte.js";
  import {
    appliedLever,
    leverDifference,
    leverLines,
    monthValue,
  } from "#lib/scenario-levers.js";
  import { attempt, conflicted, sure, type Failure } from "#lib/write.js";

  /** A published version chosen for comparison, which may belong to another plan. */
  interface Pick {
    pid: string;
    planName: string;
    version: number;
  }

  interface Props {
    planPid: string;
    planName: string;
    planStatus: string;
    onCopied?: (newPlanPid: string) => void;
    onAdopted?: () => void;
    /** Kept by the page, so a version chosen on one plan is still chosen on the next (WPM-T881). */
    picked?: Pick[];
  }

  let {
    planPid,
    planName,
    planStatus,
    onCopied,
    onAdopted,
    picked = $bindable([]),
  }: Props = $props();

  let versions = $state<PlanVersionRow[]>([]);
  let loadError = $state<string | null>(null);
  let loading = $state(false);
  let localReload = $state(0);

  let copyName = $state("");
  let freezeFrom = $state("");
  let lagMonths = $state("");
  // The plan whose versions have been read: until then the form that replaces the draft's levers is not offered.
  let read = $state<string | null>(null);
  let denied = $state(false);
  // What the two fields held when they were filled, so an untouched one is sent back exactly as it was saved.
  let filledFreeze = "";
  let filledLag = "";
  let pickRefused = $state(false);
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
        denied = false;
        fill(draftLevers(loaded));
        read = pid;
      } catch (cause) {
        if (!current()) return;
        versions = [];
        read = null;
        // Only a refusal of the caller hides the versions; anything else is said, and can be tried again.
        denied =
          cause instanceof ApiError &&
          (cause.status === 401 || cause.status === 403);
        loadError = denied ? null : unreadText(cause);
      } finally {
        if (current()) loading = false;
      }
    })();
  });

  const publishedVersions = $derived(
    versions.filter((v) => v.state === "published"),
  );

  /** The levers a save would replace: the draft's, or with no draft the latest version's, which publishing carries. */
  function draftLevers(rows: PlanVersionRow[]): ScenarioLeverSet {
    const latest = [...rows].sort((a, b) => b.version_number - a.version_number);
    return (latest.find((v) => v.state === "draft") ?? latest[0])?.levers ?? {};
  }

  const saved = $derived(leverLines(draftLevers(versions)));

  function fill(levers: ScenarioLeverSet) {
    const freeze = levers.hiring_freezes?.find((f) => f.scope.scope === "all");
    const lag = levers.recruitment_lags?.find(
      (l) => l.scope.scope === "default",
    );
    freezeFrom = filledFreeze = freeze ? monthValue(freeze.from_month) : "";
    lagMonths = filledLag =
      lag?.lag_months === null || lag?.lag_months === undefined
        ? ""
        : String(lag.lag_months);
  }

  /** `list` with the first entry matching `match` replaced by `next`, removed when `next` is null, or `next` added. */
  function replaced<T>(
    list: readonly T[],
    match: (entry: T) => boolean,
    next: (old: T | undefined) => T | null,
  ): T[] {
    const at = list.findIndex(match);
    const value = next(list[at]);
    const out = [...list];
    if (at < 0) {
      if (value !== null) out.push(value);
    } else if (value === null) out.splice(at, 1);
    else out[at] = value;
    return out;
  }

  function togglePick(row: PlanVersionRow, box: HTMLInputElement) {
    pickRefused = false;
    comparison = null;
    if (picked.some((p) => p.pid === row.pid)) {
      picked = picked.filter((p) => p.pid !== row.pid);
    } else if (picked.length < 4) {
      picked = [
        ...picked,
        { pid: row.pid, planName, version: row.version_number },
      ];
    } else {
      box.checked = false;
      pickRefused = true;
    }
  }

  function removePick(pid: string) {
    pickRefused = false;
    comparison = null;
    picked = picked.filter((p) => p.pid !== pid);
  }

  /** A figure a version or a difference does not have is said to be unknown, never shown as none. */
  const count = (n: number | null) =>
    n === null ? t("common.unknown") : formatNumber(n);
  const centi = (n: number | null) =>
    n === null ? t("common.unknown") : formatCentiFte(n);
  const signed = (n: number | null) =>
    n === null ? t("common.unknown") : formatSigned(n);
  const signedCentiFte = (n: number | null) =>
    n === null
      ? t("common.unknown")
      : formatSigned(Number(`${Math.trunc(n)}e-2`), {
          minimumFractionDigits: 2,
          maximumFractionDigits: 2,
        });

  /** Each compared version with how its levers differ from the first chosen (WPM-R261, WPM-D300). */
  const compared = $derived(
    (comparison?.versions ?? []).map((row, _, all) => ({
      row,
      difference: leverDifference(all[0]!.levers, row.levers),
    })),
  );

  /** A write the service refuses because the plan changed is followed by reading it again. */
  const writing = (action: () => Promise<unknown>) =>
    attempt(async () => {
      try {
        await action();
      } catch (cause) {
        if (conflicted(cause)) localReload += 1;
        throw cause;
      }
    });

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
    failed = await writing(async () => {
      // The service replaces the whole set, so every lever this form does not edit goes back as it was (WPM-T881).
      const levers: ScenarioLeverSet = { ...draftLevers(versions) };
      if (freezeFrom !== filledFreeze)
        levers.hiring_freezes = replaced(
          levers.hiring_freezes ?? [],
          (f) => f.scope.scope === "all",
          (old) =>
            freezeFrom
              ? {
                  ...old,
                  scope: { scope: "all" },
                  from_month: `${freezeFrom}-01`,
                }
              : null,
        );
      if (lagText !== filledLag)
        levers.recruitment_lags = replaced(
          levers.recruitment_lags ?? [],
          (l) => l.scope.scope === "default",
          () =>
            parsedLag !== null && Number.isFinite(parsedLag)
              ? { scope: { scope: "default" }, lag_months: parsedLag }
              : null,
        );
      await setPlanLevers(planPid, levers);
      localReload += 1;
    });
  }

  async function doPublish() {
    if (!sure(t("plan.versions.publishConfirm"), planName)) return;
    failed = await writing(async () => {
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
      comparison = await comparePlanVersions(picked.map((p) => p.pid));
    });
  }

  async function doAdopt() {
    if (!sure(t("plan.versions.adoptButton"), planName)) return;
    failed = await writing(async () => {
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

  {#if planStatus !== "archived" && read === planPid}
    <div data-testid="scenario-saved-levers">
      <h3>{t("plan.versions.saved")}</h3>
      {#if saved.length === 0}
        <p class="muted small">{t("plan.versions.noLevers")}</p>
      {:else}
        <ul class="small">
          {#each saved as line, i (i)}<li>{line}</li>{/each}
        </ul>
      {/if}
      <p class="muted small">{t("plan.versions.keptNote")}</p>
    </div>
    <form
      class="form"
      data-testid="scenario-levers-form"
      onsubmit={(e) => void doSaveLevers(e)}
    >
      <label>
        {t("plan.versions.freezeFrom")}
        <input
          type="month"
          pattern="[0-9]{4}-[0-9]{2}"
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
    <button
      type="button"
      data-testid="scenario-versions-retry"
      onclick={() => (localReload += 1)}
    >
      {t("common.retry")}
    </button>
  {:else if denied}
    <p class="muted" data-testid="scenario-versions-denied">
      {t("errors.forbidden")}
    </p>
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
                    checked={picked.some((p) => p.pid === v.pid)}
                    onchange={(e) => togglePick(v, e.currentTarget)}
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
                {v.forecast_snapshot?.total_target_headcount === undefined
                  ? DASH
                  : count(v.forecast_snapshot.total_target_headcount)}
              </td>
              <td class="num">
                {v.forecast_snapshot?.total_unmet_centi === undefined
                  ? DASH
                  : centi(v.forecast_snapshot.total_unmet_centi)}
                {#if v.forecast_snapshot?.unknown_line_count}
                  <div class="small">
                    {tf("plan.versions.unknownLines", {
                      count: formatNumber(
                        v.forecast_snapshot.unknown_line_count,
                      ),
                    })}
                  </div>
                {/if}
                {#if v.forecast_snapshot?.levers_not_applied?.length}
                  <div class="small" data-testid={`scenario-not-applied-${i}`}>
                    {tf("plan.versions.notApplied", {
                      levers: formatList(
                        v.forecast_snapshot.levers_not_applied.map(appliedLever),
                      ),
                    })}
                  </div>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>

  {/if}

  {#if picked.length > 0}
    <div data-testid="scenario-picked">
      <h3>{t("plan.versions.picked")}</h3>
      <ul class="small">
        {#each picked as p (p.pid)}
          <li>
            {p.planName}: {tf("plan.versions.versionNum", { n: p.version })}
            <button
              type="button"
              aria-label={tf("plan.versions.removePick", {
                plan: p.planName,
                n: formatNumber(p.version),
              })}
              onclick={() => removePick(p.pid)}
            >
              {t("common.remove")}
            </button>
          </li>
        {/each}
      </ul>
    </div>
  {/if}
  {#if pickRefused}
    <p role="alert" data-testid="scenario-pick-limit">
      {t("plan.versions.pickLimit")}
    </p>
  {/if}
  {#if publishedVersions.length >= 2 || picked.length >= 2}
    <button
      type="button"
      data-testid="scenario-compare-submit"
      onclick={() => void doCompare()}
    >
      {t("plan.versions.compareButton")}
    </button>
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
            <th scope="col">{t("plan.versions.colDiff")}</th>
          </tr>
        </thead>
        <tbody>
          {#each compared as { row, difference }, i (row.pid)}
            <tr data-testid={`scenario-compare-row-${i}`}>
              <td>{row.plan_name}</td>
              <td>{tf("plan.versions.versionNum", { n: row.version_number })}</td>
              <td class="num">{count(row.total_target_headcount)}</td>
              <td class="num">{centi(row.total_unmet_centi)}</td>
              <td>
                {row.levers_applied.length > 0
                  ? formatList(row.levers_applied.map(appliedLever))
                  : DASH}
                {#if row.levers_not_applied?.length}
                  <div class="small">
                    {tf("plan.versions.notApplied", {
                      levers: formatList(
                        row.levers_not_applied.map(appliedLever),
                      ),
                    })}
                  </div>
                {/if}
              </td>
              <td class="small" data-testid={`scenario-compare-diff-${i}`}>
                {#if i === 0}
                  {t("plan.versions.diffBase")}
                {:else}
                  <div>
                    {tf("plan.versions.diffHeadcount", {
                      change: signed(row.headcount_delta_vs_first),
                    })}
                  </div>
                  <div>
                    {tf("plan.versions.diffUnmet", {
                      change: signedCentiFte(row.unmet_centi_delta_vs_first),
                    })}
                  </div>
                  {#if difference.added.length > 0}
                    <div>
                      {tf("plan.versions.diffAdded", {
                        levers: formatList(difference.added),
                      })}
                    </div>
                  {/if}
                  {#if difference.removed.length > 0}
                    <div>
                      {tf("plan.versions.diffRemoved", {
                        levers: formatList(difference.removed),
                      })}
                    </div>
                  {/if}
                  {#if difference.order}
                    <div>{t("plan.versions.diffOrder")}</div>
                  {:else if difference.added.length === 0 && difference.removed.length === 0}
                    <div>{t("plan.versions.diffSame")}</div>
                  {/if}
                {/if}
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

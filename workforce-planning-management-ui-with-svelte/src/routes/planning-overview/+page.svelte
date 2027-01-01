<!--
  Planning overview (`/planning-overview`, WPM-R266, WPM-T573): read-only tiles derived on read
  from current records (headcount & FTE now, vacancy, pools over/slack/below_floor in the next
  three months, critical roles with no bench, and the active plan's gap). Each tile names its
  as-of date and links to the underlying view. Unknown or unreadable figures show "—", never 0.
-->
<script lang="ts">
  import { page } from "$app/state";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import NoOrganization from "#lib/components/NoOrganization.svelte";
  import OrgPicker from "#lib/components/OrgPicker.svelte";
  import {
    capacityView,
    listWorkforcePlans,
    planForecast,
    positionEstablishment,
    successionGaps,
    workforceMetrics,
  } from "#lib/api/wpm.js";
  import { l, t, tf } from "#lib/i18n.svelte.js";
  import {
    DASH,
    formatCentiFte,
    formatDate,
    formatInteger,
    formatSigned,
  } from "#lib/locale-format.js";
  import { latestOnly, unreadText } from "#lib/loader.svelte.js";
  import {
    summarizeEstablishmentFte,
    summarizeNextThreeMonths,
    summarizePlanGap,
    type EstablishmentFteSummary,
    type PlanGapSummary,
    type PoolWindowCounts,
  } from "#lib/planning-overview.js";
  import { todayIso } from "#lib/reader-calendar.js";

  const today = todayIso();
  const guard = latestOnly();

  let org = $state("");
  let loading = $state(false);
  let partialError = $state<string | null>(null);

  let headcountNow = $state<number | null>(null);
  let metricsAsOf = $state<string | null>(null);

  let establishment = $state<EstablishmentFteSummary | null>(null);
  let establishmentAsOf = $state<string | null>(null);

  let poolsSummary = $state<PoolWindowCounts | null>(null);
  let capacityAsOf = $state<string | null>(null);

  let noBenchCount = $state<number | null>(null);
  let successionAsOf = $state<string | null>(null);

  let activePlanName = $state<string | null>(null);
  let activePlanGap = $state<PlanGapSummary | null>(null);
  let planAsOf = $state<string | null>(null);
  let noActivePlan = $state(false);

  async function settle<T>(
    promise: Promise<T>,
    onError: (msg: string) => void,
  ): Promise<T | null> {
    try {
      return await promise;
    } catch (cause) {
      const msg = unreadText(cause);
      if (msg !== null) onError(msg);
      return null;
    }
  }

  $effect(() => {
    const chosen = org;
    if (!chosen) return;
    const current = guard.begin();
    loading = true;
    partialError = null;
    headcountNow = null;
    metricsAsOf = null;
    establishment = null;
    establishmentAsOf = null;
    poolsSummary = null;
    capacityAsOf = null;
    noBenchCount = null;
    successionAsOf = null;
    activePlanName = null;
    activePlanGap = null;
    planAsOf = null;
    noActivePlan = false;

    void (async () => {
      let firstError: string | null = null;
      const fail = (msg: string) => {
        firstError ??= msg;
      };

      const [metrics, est, cap, gaps, plans] = await Promise.all([
        settle(
          workforceMetrics({ from: today, to: today, organization: chosen }),
          fail,
        ),
        settle(positionEstablishment(chosen), fail),
        settle(capacityView(chosen), fail),
        settle(successionGaps({ organization: chosen }), fail),
        settle(listWorkforcePlans({ organization: chosen }), fail),
      ]);

      if (!current()) return;

      if (metrics) {
        headcountNow = metrics.headcount.closing;
        metricsAsOf = metrics.period.to;
      }
      if (est) {
        establishment = summarizeEstablishmentFte(est.cost_centres);
        establishmentAsOf = today;
      }
      if (cap) {
        poolsSummary = summarizeNextThreeMonths(cap.pools);
        capacityAsOf = cap.from ?? today;
      }
      if (gaps) {
        noBenchCount = gaps.gaps.length;
        successionAsOf = today;
      }

      if (plans) {
        const active = plans.find((p) => p.status === "active") ?? null;
        if (!active) {
          noActivePlan = true;
          planAsOf = today;
        } else {
          activePlanName = active.name;
          const forecast = await settle(planForecast(active.pid), fail);
          if (!current()) return;
          if (forecast) {
            activePlanGap = summarizePlanGap(forecast.departments);
            planAsOf = forecast.as_of;
          }
        }
      }

      partialError = firstError;
      loading = false;
    })();
  });
</script>

<svelte:head><title>{page.data.title}</title></svelte:head>

<h1>{t("nav.planningOverview")}</h1>
<p class="muted">{t("planningOverview.lead")}</p>

<div class="form"><OrgPicker bind:value={org} /></div>

{#if !org}
  <NoOrganization />
{:else}
  {#if partialError}
    <ErrorNote testid="overview-error" message={partialError} />
  {/if}

  {#if loading && headcountNow === null && establishment === null && poolsSummary === null && noBenchCount === null && !noActivePlan && activePlanGap === null}
    <p>{t("common.loading")}</p>
  {:else}
    <div class="tiles" data-testid="planning-overview-tiles">
      <article class="panel tile" data-testid="tile-workforce">
        <h2>{t("planningOverview.workforceTitle")}</h2>
        <p class="metric">
          {tf("planningOverview.headcountAndFte", {
            headcount:
              headcountNow !== null ? formatInteger(headcountNow) : DASH,
            fte:
              establishment?.heldCenti !== null &&
              establishment?.heldCenti !== undefined
                ? formatCentiFte(establishment.heldCenti)
                : DASH,
          })}
        </p>
        <p class="muted small">
          {tf("planningOverview.asOf", {
            date: formatDate(metricsAsOf ?? establishmentAsOf),
          })}
        </p>
        <p class="links">
          <a href={l("/metrics")}>{t("planningOverview.openMetrics")}</a>
          {" · "}
          <a href={l("/analysis")}>{t("planningOverview.openAnalysis")}</a>
        </p>
      </article>

      <article class="panel tile" data-testid="tile-vacancy">
        <h2>{t("planningOverview.vacancyTitle")}</h2>
        <p class="metric">
          {establishment?.vacantCenti !== null &&
          establishment?.vacantCenti !== undefined
            ? formatCentiFte(establishment.vacantCenti)
            : DASH}
        </p>
        {#if establishment?.hasIncomplete}
          <p class="muted small" data-testid="vacancy-incomplete">
            {t("planningOverview.someWithheldOrUnknown")}
          </p>
        {/if}
        <p class="muted small">
          {tf("planningOverview.asOf", { date: formatDate(establishmentAsOf) })}
        </p>
        <p class="links">
          <a href={l("/positions")}>{t("planningOverview.openPositions")}</a>
        </p>
      </article>

      <article class="panel tile" data-testid="tile-capacity">
        <h2>{t("planningOverview.capacityTitle")}</h2>
        {#if poolsSummary}
          <p class="metric" data-testid="capacity-counts">
            {tf("planningOverview.capacityCounts", {
              over: formatInteger(poolsSummary.over),
              slack: formatInteger(poolsSummary.slack),
              belowFloor: formatInteger(poolsSummary.belowFloor),
            })}
          </p>
          {#if poolsSummary.floorUnknown > 0}
            <p class="muted small" data-testid="capacity-floor-unknown">
              {tf("planningOverview.floorUnknownPools", {
                count: formatInteger(poolsSummary.floorUnknown),
              })}
            </p>
          {/if}
          {#if poolsSummary.unknown > 0}
            <p class="muted small" data-testid="capacity-unknown">
              {tf("planningOverview.unknownPools", {
                count: formatInteger(poolsSummary.unknown),
              })}
            </p>
          {/if}
        {:else}
          <p class="metric">{DASH}</p>
        {/if}
        <p class="muted small">
          {tf("planningOverview.asOf", { date: formatDate(capacityAsOf) })}
        </p>
        <p class="links">
          <a href={l("/capacity")}>{t("planningOverview.openCapacity")}</a>
        </p>
      </article>

      <article class="panel tile" data-testid="tile-bench">
        <h2>{t("planningOverview.benchTitle")}</h2>
        <p class="metric">
          {noBenchCount !== null ? formatInteger(noBenchCount) : DASH}
        </p>
        <p class="muted small">
          {tf("planningOverview.asOf", { date: formatDate(successionAsOf) })}
        </p>
        <p class="links">
          <a href={l("/resilience")}>{t("planningOverview.openResilience")}</a>
        </p>
      </article>

      <article class="panel tile" data-testid="tile-plan-gap">
        <h2>{t("planningOverview.planGapTitle")}</h2>
        {#if noActivePlan}
          <p class="muted" data-testid="no-active-plan">
            {t("planningOverview.noActivePlan")}
          </p>
        {:else if activePlanGap !== null}
          <p class="metric">
            {activePlanGap.totalGap !== null
              ? formatSigned(activePlanGap.totalGap)
              : DASH}
          </p>
          {#if activePlanName}
            <p class="muted small">{activePlanName}</p>
          {/if}
        {:else}
          <p class="metric">{DASH}</p>
        {/if}
        <p class="muted small">
          {tf("planningOverview.asOf", { date: formatDate(planAsOf) })}
        </p>
        <p class="links">
          <a href={l("/planning")}>{t("planningOverview.openPlanning")}</a>
        </p>
      </article>
    </div>
  {/if}
{/if}

<style>
  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(16rem, 1fr));
    gap: 1rem;
  }
  .tile {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
  }
  .metric {
    font-size: 1.35rem;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    margin-block: 0.25rem;
  }
  .small {
    font-size: 0.85rem;
  }
  .links {
    margin-block-start: auto;
  }
</style>

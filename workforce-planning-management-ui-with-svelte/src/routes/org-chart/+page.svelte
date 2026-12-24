<script lang="ts">
  import { formatNumber } from "#lib/locale-format.js";
  import { guardedLoad, settleEach } from "#lib/loader.svelte.js";
  import { errorText } from "#lib/write.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import NoOrganization from "#lib/components/NoOrganization.svelte";
  import { page } from "$app/state";
  import { orgChart, orgChartSize } from "#lib/api/wpm.js";
  import { t, tf, l } from "#lib/i18n.svelte.js";
  import type { OrgNode } from "#lib/api/types.js";
  import OrgTree from "#lib/components/OrgTree.svelte";
  import {
    ORG_VIEWS,
    byDepartment,
    byLevel,
    byLocation,
    byTenure,
    tenureLabel,
    type OrgView,
  } from "#lib/orgViews.js";

  // No switcher: every organization this person can read gets its own
  // section below, fetched in parallel — not a single guessed org.
  // `scope` (not `organizations`) since it's expanded through org
  // confederation: a membership in a parent confederation reads as
  // every descendant too.
  const organizationRefs = $derived((page.data.scope ?? []) as string[]);

  /** One organization's chart: `nodes` is null when it could not be read, and `people` when how many there are in all could not. */
  interface Chart {
    nodes: OrgNode[] | null;
    error: string | null;
    people: number | null;
  }
  let charts = $state<Record<string, Chart> | null>(null);
  const nodesOf = (ref: string): OrgNode[] => charts?.[ref]?.nodes ?? [];
  const drawn = (nodes: OrgNode[]): number =>
    nodes.reduce((sum, n) => sum + 1 + drawn(n.reports), 0);
  let error = $state<string | null>(null);
  let view = $state<OrgView>("manager");

  const load = guardedLoad(
    // Each organization is read apart, and its chart apart from its size: one that fails hides no other (WPM-T779).
    async () =>
      Object.fromEntries(
        await Promise.all(
          organizationRefs.map(async (ref): Promise<[string, Chart]> => {
            const { chart, size } = await settleEach({
              chart: () => orgChart(ref),
              size: () => orgChartSize(ref),
            });
            return [ref, { nodes: chart.value, error: chart.error, people: size.value?.people ?? null }];
          }),
        ),
      ),
    (found) => {
      charts = found;
      error = null;
    },
    (cause) => {
      error = errorText(cause);
    },
  );
  $effect(() => {
    void organizationRefs;
    void load();
  });

</script>

<svelte:head><title>{page.data.title}</title></svelte:head>

<h1>{t("nav.orgChart")}</h1>
<p><a href={l("/org-chart/shape")}>{t("pages.orgshape.link")}</a></p>

{#if error}
  <ErrorNote testid="error" prefixed message={error} />
{:else if charts === null}
  <p>{t("common.loading")}</p>
{:else if organizationRefs.length === 0}
  <NoOrganization memberships />
{:else}
  <p>
    <label>
      {t("org.view.label")}
      <select data-testid="org-view" bind:value={view}>
        {#each ORG_VIEWS as mode (mode)}
          <option value={mode}>{t(`org.view.${mode}`)}</option>
        {/each}
      </select>
    </label>
  </p>
  {#each organizationRefs as ref (ref)}
    <section class="panel org-chart-section" data-testid="org-chart">
      <h2><code>{ref}</code></h2>
      {#if charts[ref]?.error}
        <ErrorNote testid="org-chart-error" prefixed message={charts[ref].error} />
      {:else if charts[ref]?.people === null}
        <p class="muted" data-testid="org-chart-size-unread">{t("org.sizeUnread")}</p>
      {:else if (charts[ref]?.people ?? 0) > drawn(nodesOf(ref))}
        <p class="muted" data-testid="org-chart-truncated">
          {tf("org.truncated", { shown: drawn(nodesOf(ref)), total: charts[ref]?.people ?? 0 })}
        </p>
      {/if}
      {#if view === "manager"}
        {#each nodesOf(ref) as root (root.pid)}
          <OrgTree node={root} />
        {/each}
      {:else if view === "department"}
        {#each byDepartment(nodesOf(ref)) as group (group.department)}
          <h3>{group.department} <span class="muted">({formatNumber(group.members.length)})</span></h3>
          <ul>
            {#each group.members as member (member.pid)}
              <li>
                <a href={l(`/workers/${member.pid}`)}>{member.display_name}</a>
                <span class="muted">— {member.job_title}</span>
              </li>
            {/each}
          </ul>
        {/each}
      {:else if view === "tenure"}
        {#each byTenure(nodesOf(ref)) as group (group.band)}
          <h3>
            {tenureLabel(group.band)} {t("org.tenureYears")}
            <span class="muted">({formatNumber(group.members.length)})</span>
          </h3>
          <ul>
            {#each group.members as member (member.pid)}
              <li>
                <a href={l(`/workers/${member.pid}`)}>{member.display_name}</a>
                <span class="muted">— {member.job_title} · {member.department}</span>
              </li>
            {/each}
          </ul>
        {/each}
      {:else if view === "location"}
        {#each byLocation(nodesOf(ref)) as group (group.location ?? "")}
          <h3>
            {group.location ?? t("org.noLocation")}
            <span class="muted">({formatNumber(group.members.length)})</span>
          </h3>
          <ul>
            {#each group.members as member (member.pid)}
              <li>
                <a href={l(`/workers/${member.pid}`)}>{member.display_name}</a>
                <span class="muted">— {member.job_title} · {member.department}</span>
              </li>
            {/each}
          </ul>
        {/each}
      {:else}
        {#each byLevel(nodesOf(ref)) as group (group.level)}
          <h3>{t("org.level")} {group.level} <span class="muted">({formatNumber(group.members.length)})</span></h3>
          <ul>
            {#each group.members as member (member.pid)}
              <li>
                <a href={l(`/workers/${member.pid}`)}>{member.display_name}</a>
                <span class="muted">— {member.job_title} · {member.department}</span>
              </li>
            {/each}
          </ul>
        {/each}
      {/if}
    </section>
  {/each}
{/if}

<style>
  .org-chart-section + .org-chart-section {
    margin-top: 1rem;
  }
  .org-chart-section h2 {
    font-size: 0.95rem;
    margin: 0 0 0.75rem;
  }
  .org-chart-section h2 code {
    color: var(--muted);
    font-weight: 400;
  }
</style>

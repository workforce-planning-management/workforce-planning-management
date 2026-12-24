<!--
  Goals across the organization (WPM-R226): counts by status and department, with the floor. No rate, no score, and nobody named.
-->
<script lang="ts">
  import { ApiError } from "#lib/api/client.js";
  import { guardedLoad } from "#lib/loader.svelte.js";
  import { errorText } from "#lib/write.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import OrgPicker from "#lib/components/OrgPicker.svelte";
  import { offeredOrganizations } from "#lib/offered-organization.svelte.js";
  import { formatNumber } from "#lib/locale-format.js";
  import { goalsRollup, type GoalsRollupView } from "#lib/api/wpm.js";
  import { t, tv } from "#lib/i18n.svelte.js";

  // The roll-up is for HR; for anyone else the panel is simply not there.
  const organizations = offeredOrganizations();
  const organization = $derived(organizations.current);
  let view = $state<GoalsRollupView | null>(null);
  let error = $state<string | null>(null);

  const load = guardedLoad(
    async () => (organization ? await goalsRollup(organization) : null),
    (found) => {
      view = found;
    },
    (cause) => {
      if (cause instanceof ApiError && cause.status === 403) organizations.refuse(organization);
      else error = errorText(cause);
    },
  );

  $effect(() => {
    void organization;
    view = null;
    error = null;
    void load();
  });
</script>

{#if organization}
  <section class="panel" data-testid="goals-rollup">
    <h2>{t("goals.rollupTitle")}</h2>
    {#if organizations.offered.length > 1}<OrgPicker bind:value={organizations.current} offered={organizations.offered} />{/if}
    {#if error}<ErrorNote testid="rollup-error" message={error} />{/if}
    {#if view}
      <ul>
        {#each view.departments as row (row.department)}
          <li data-testid="rollup-line">
            <strong>{row.department}</strong>:
            {#if row.by_status}
              {Object.entries(row.by_status)
                .map(([status, count]) => `${tv(status)} ${formatNumber(count)}`)
                .join(" · ")}
            {:else}
              <span class="muted">{t("goals.withheld")}</span>
            {/if}
          </li>
        {:else}
          <li class="muted">{t("goals.rollupNone")}</li>
        {/each}
      </ul>
    {/if}
  </section>
{/if}

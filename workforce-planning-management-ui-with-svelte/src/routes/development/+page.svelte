<script lang="ts">
  import { page } from "$app/state";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import { expiringTrainingPage, listSuccessionPage, successionGaps } from "#lib/api/wpm.js";
  import { t, tf } from "#lib/i18n.svelte.js";
  import { createLoader } from "#lib/loader.svelte.js";
  import { createPagedLoader } from "#lib/paged.svelte.js";
  import LoadMore from "#lib/components/LoadMore.svelte";
  import CalendarPanel from "#lib/components/CalendarPanel.svelte";
  import DataTable from "#lib/components/DataTable.svelte";
  import GoalsRollup from "#lib/components/GoalsRollup.svelte";
  import PadrRollup from "#lib/components/PadrRollup.svelte";
  import type {
    DataGridColumn,
    DataGridRow,
  } from "@lilydesignsystem/svelte-data-grid";
  import type { SuccessionEntry, TrainingEnrollment } from "#lib/api/types.js";

  const gapsLoader = createLoader(async () => (await successionGaps()).gaps as SuccessionEntry["plan"][]);
  const plans = createPagedLoader<SuccessionEntry>(() => listSuccessionPage);
  const training = createPagedLoader<TrainingEnrollment>(
    () => (limit, cursor) => expiringTrainingPage(90, limit, cursor),
  );
  const succession = $derived(plans.items);
  const expiring = $derived(training.items);
  const gaps = $derived(gapsLoader.data);
  const error = $derived(gapsLoader.error ?? plans.error ?? training.error);

  $effect(() => {
    void gapsLoader.load();
    void plans.load();
    void training.load();
  });

  const successionColumns = $derived<DataGridColumn[]>([
    { id: "role_title", header: t("columns.role"), sortable: true },
    { id: "department", header: t("common.department"), sortable: true },
    { id: "criticality", header: t("columns.criticality"), sortable: true },
    { id: "candidates", header: t("columns.candidates"), cell: candidatesCell },
  ]);
  const expiringColumns = $derived<DataGridColumn[]>([
    { id: "course_ref", header: t("columns.course"), sortable: true },
    { id: "certificate_expires_on", type: "date", header: t("columns.certificateExpires"), sortable: true },
  ]);
</script>

<svelte:head><title>{page.data.title}</title></svelte:head>

{#snippet candidatesCell({ row }: { row: DataGridRow })}
  {const candidates = $derived(row.candidates as Array<{ pid: string; rank: number; readiness: string }>)}
  {#each candidates as candidate (candidate.pid)}
    <span class="chip">#{candidate.rank} {candidate.readiness}</span>
  {/each}
{/snippet}

<h1>{t("nav.development")}</h1>

{#if error}
  <ErrorNote testid="error" prefixed message={error} />
{:else if succession === null || expiring === null || !gaps}
  <p>{t("common.loading")}</p>
{:else}
  <h2>{t("dash.successionGaps")}</h2>
  <ul class="panel" data-testid="gaps">
    {#each gaps as gap (gap.pid)}
      <li><strong>{gap.role_title}</strong> {tf("pages.development.criticality", { department: gap.department, criticality: gap.criticality })}</li>
    {:else}
      <li class="muted">—</li>
    {/each}
  </ul>

  <h2>{t("dev.succession")}</h2>
  <DataTable
    testid="succession"
    label={t("dev.succession")}
    columns={successionColumns}
    rows={succession.map((e) => ({ ...e.plan, candidates: e.candidates })) as unknown as DataGridRow[]}
    rowId={(row) => String(row.pid)}
  />
  {#if plans.moreError}<ErrorNote message={plans.moreError} />{/if}
  <LoadMore more={plans.more} loading={plans.loadingMore} onmore={() => plans.showMore()} />

  <h2>{t("dev.expiring")}</h2>
  <DataTable
    testid="expiring"
    label={t("dev.expiring")}
    columns={expiringColumns}
    rows={expiring as unknown as DataGridRow[]}
    rowId={(row) => String(row.pid)}
  />
  {#if training.moreError}<ErrorNote message={training.moreError} />{/if}
  <LoadMore more={training.more} loading={training.loadingMore} onmore={() => training.showMore()} />
  <CalendarPanel
    testid="expiring-calendar"
    label={t("calendar.expiring")}
    events={expiring.flatMap((e) =>
      e.certificate_expires_on ? [{ id: e.pid, date: e.certificate_expires_on, title: e.course_ref }] : [],
    )}
  />
{/if}

<GoalsRollup />
<PadrRollup />

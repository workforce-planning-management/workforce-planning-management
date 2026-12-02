<script lang="ts">
  import { page } from "$app/state";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import { listWorkersPage, money } from "#lib/api/wpm.js";
  import { i18n, t, l } from "#lib/i18n.svelte.js";
  import { createPagedLoader } from "#lib/paged.svelte.js";
  import LoadMore from "#lib/components/LoadMore.svelte";
  import type { Worker } from "#lib/api/types.js";
  import DataTable from "#lib/components/DataTable.svelte";
  import type {
    DataGridColumn,
    DataGridRow,
  } from "@lilydesignsystem/svelte-data-grid";

  // A page at a time, with "show more" when there are more: nobody past the first 500 is cut off unseen.
  const loader = createPagedLoader<Worker>(() => (limit, cursor) => listWorkersPage({ limit, cursor }));
  const workers = $derived(loader.items);
  const error = $derived(loader.error);

  $effect(() => {
    void loader.load();
  });

  // A masked salary renders the translated "Hidden" token and sorts last, never as a fake zero.
  const columns = $derived<DataGridColumn[]>([
    { id: "worker_number", header: t("emp.number"), sortable: true },
    { id: "display_name", header: t("common.name"), sortable: true, pinned: "start", cell: nameCell },
    { id: "job_title", header: t("common.jobTitle"), sortable: true },
    { id: "department", header: t("common.department"), sortable: true },
    { id: "status", header: t("common.status"), sortable: true },
    {
      id: "salary_minor",
      header: t("emp.salary"),
      sortable: true,
      align: "end",
      emptyValue: t("common.masked"),
      // The grid formats before it checks for a missing value, so a masked (null) salary must not reach `money`.
      format: (v, r) =>
        v == null ? "" : money(Number(v), String(r.salary_currency), i18n.locale),
    },
  ]);
</script>

<svelte:head><title>{page.data.title}</title></svelte:head>

{#snippet nameCell({ row }: { row: DataGridRow })}
  <a href={l(`/workers/${row.pid}`)}>{row.display_name}</a>
{/snippet}

<h1>{t("nav.workers")}</h1>

{#if error}
  <ErrorNote testid="error" prefixed message={error} />
{:else if workers === null}
  <p>{t("common.loading")}</p>
{:else}
  <DataTable
    testid="worker-table"
    label={t("nav.workers")}
    {columns}
    rows={workers as unknown as DataGridRow[]}
    rowId={(row) => String(row.pid)}
    pageSize={25}
    searchable
  />
  <LoadMore more={loader.more} loading={loader.loadingMore} onmore={() => loader.showMore()} />
  {#if loader.moreError}<ErrorNote testid="more-error" message={loader.moreError} />{/if}
{/if}

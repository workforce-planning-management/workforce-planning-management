<!--
  Employee directory (`/directory`): who works where. Employed workers in
  the organizations the caller can read, searchable by name, title,
  department, location or manager. Server-derived and deliberately narrow:
  no pay, dates or person reference ever reach this page.
-->
<script lang="ts">
  import { createPagedLoader } from "#lib/paged.svelte.js";
  import LoadMore from "#lib/components/LoadMore.svelte";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import { page } from "$app/state";
  import { untrack } from "svelte";
  import { employeeDirectoryPage } from "#lib/api/wpm.js";
  import { t, l, tf } from "#lib/i18n.svelte.js";
  import { compareText } from "#lib/locale-format.js";
  import type { DirectoryEntry } from "#lib/api/types.js";
  import DataTable from "#lib/components/DataTable.svelte";
  import type {
    DataGridColumn,
    DataGridRow,
  } from "@lilydesignsystem/svelte-data-grid";


  // The header's search picker sends people here with `?q=`; typing in the box below takes over.
  let query = $state(page.url.searchParams.get("q") ?? "");
  $effect(() => {
    const asked = page.url.searchParams.get("q");
    if (asked !== null) query = asked;
  });
  let department = $state("");
  // Departments seen so far, so choosing one doesn't empty the picker.
  let departments = $state<string[]>([]);

  // What the next read asks for; the read starts after a pause in typing, and the latest one wins. The directory comes
  // a page at a time: when the service says more people follow, the page offers them, so the list never stops without
  // saying so (WPM-T721). The search narrows it as before.
  let asked = { q: "", dept: "" };
  const list = createPagedLoader<DirectoryEntry>(() => {
    const { q, dept } = asked;
    return (limit, cursor) => employeeDirectoryPage({ q, department: dept, limit, cursor });
  });
  const entries = $derived(list.items);
  const error = $derived(list.error);
  $effect(() => {
    const seen = (list.items ?? []).map((e) => e.department);
    if (seen.some((name) => !untrack(() => departments).includes(name)))
      departments = [...new Set([...untrack(() => departments), ...seen])].sort((a, b) => compareText(a, b));
  });

  $effect(() => {
    const q = query.trim();
    const dept = department;
    // Debounce typing: one request per pause.
    const timer = setTimeout(() => {
      asked = { q, dept };
      // A different search is a different list: it starts again from its first page.
      list.reset();
      void list.load();
    }, 200);
    return () => clearTimeout(timer);
  });


  const columns = $derived<DataGridColumn[]>([
    { id: "display_name", header: t("common.name"), sortable: true, cell: nameCell },
    { id: "job_title", header: t("common.jobTitle"), sortable: true },
    { id: "department", header: t("common.department"), sortable: true },
    {
      id: "location",
      header: t("directory.location"),
      sortable: true,
      format: (v) => (v == null ? t("org.noLocation") : String(v)),
    },
    { id: "manager_name", header: t("directory.manager"), sortable: true },
  ]);
</script>

{#snippet nameCell({ row }: { row: DataGridRow })}
  {@const e = row as unknown as DirectoryEntry}
  <a href={l(`/workers/${e.pid}`)}>{e.display_name}</a>
  {#each e.on_call as rota (rota)}
    <span class="chip" data-testid="on-call" title={rota}>{t("rota.who")}: {rota}</span>
  {/each}
  {#if e.away_today}
    <span class="chip" data-testid="away">{t("directory.away")}</span>
    <span class="muted" data-testid="covered-by">
      {#if e.covered_by}{t("directory.coveredBy")} {e.covered_by}{:else}{t("directory.noCover")}{/if}
    </span>
  {/if}
{/snippet}

<svelte:head><title>{tf("pages.directory.page_title", { directory: t("nav.directory") })}</title></svelte:head>

<h1>{t("nav.directory")}</h1>
{#if error}<ErrorNote testid="error" prefixed message={error} />{/if}

<p>
  <input
    type="search"
    data-testid="directory-search"
    placeholder={t("directory.search")}
    aria-label={t("directory.search")}
    bind:value={query}
  />
  <select
    data-testid="directory-department"
    aria-label={t("common.department")}
    bind:value={department}
  >
    <option value="">{t("directory.allDepartments")}</option>
    {#each departments as name (name)}
      <option value={name}>{name}</option>
    {/each}
  </select>
</p>

{#if entries === null}
  {#if !error}<p>{t("common.loading")}</p>{/if}
{:else if entries.length === 0}
  <p class="muted" data-testid="directory-none">{t("directory.noMatches")}</p>
{:else}
  <DataTable
    testid="directory-table"
    label={t("nav.directory")}
    columns={columns}
    rows={entries as unknown as DataGridRow[]}
    rowId={(row) => String(row.pid)}
  />
  <LoadMore more={list.more} loading={list.loadingMore} onmore={() => list.showMore()} />
  {#if list.moreError}<ErrorNote testid="more-error" message={list.moreError} />{/if}
{/if}

<!--
  Joiners and leavers (`/movements`): who is joining and who is leaving, each
  with a dated checklist and how far along it is — late items are counted.
  Open a record for someone (a leaver needs a last day and a reason); open a
  record to work its checklist and, for a leaver, hand over what they hold.
-->
<script lang="ts">
  import { formatNumber } from "#lib/locale-format.js";
  import { createPeople } from "#lib/people.svelte.js";
  import MorePeople from "#lib/components/MorePeople.svelte";
  import { guardedLoad } from "#lib/loader.svelte.js";
  import { createPagedLoader } from "#lib/paged.svelte.js";
  import LoadMore from "#lib/components/LoadMore.svelte";
  import { errorText } from "#lib/write.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import SeparationExport from "#lib/components/SeparationExport.svelte";
  import { goto } from "$app/navigation";
  import { listMovementsPage, openMovement } from "#lib/api/wpm.js";
  import type { Movement } from "#lib/api/types.js";
  import { t, l, tf } from "#lib/i18n.svelte.js";
  import DataTable from "#lib/components/DataTable.svelte";
  import type {
    DataGridColumn,
    DataGridRow,
  } from "@lilydesignsystem/svelte-data-grid";

  const REASONS = [
    ["resignation", "movements.reasonResignation"],
    ["redundancy", "movements.reasonRedundancy"],
    ["retirement", "movements.reasonRetirement"],
    ["end_of_contract", "movements.reasonEndOfContract"],
    ["dismissal", "movements.reasonDismissal"],
    ["other", "movements.reasonOther"],
  ] as const;

  const list = createPagedLoader<Movement>(() => (limit, cursor) => listMovementsPage(undefined, limit, cursor));
  const rows = $derived(list.items);
  let people = $state<Array<{ pid: string; display_name: string }>>([]);
  let startError = $state<string | null>(null);
  const error = $derived(startError ?? list.error);
  let kind = $state<"joiner" | "leaver">("leaver");
  let person = $state("");
  let date = $state("");
  let reason = $state("resignation");

  const message = (cause: unknown) => (errorText(cause));

  const roster = createPeople();
  const load = guardedLoad(
    () => roster.load(),
    (answer) => {
      people = answer;
    },
    (cause) => {
      startError = message(cause);
    },
  );
  $effect(() => {
    void load();
    void list.load();
  });

  const movementColumns = (dateLabel: string): DataGridColumn[] => [
    {
      id: "worker_name",
      header: t("movements.person"),
      sortable: true,
      cell: personCell,
    },
    { id: "effective_on", type: "date", header: dateLabel, sortable: true },
    {
      id: "progress",
      header: t("movements.progress"),
      sortable: true,
      accessor: (r) => {
        const { closed, total } = (r as unknown as Movement).progress;
        return total === 0 ? null : closed / total;
      },
      cell: progressCell,
    },
  ];

  const joiners = $derived((rows ?? []).filter((m) => m.kind === "joiner"));
  const leavers = $derived((rows ?? []).filter((m) => m.kind === "leaver"));

  async function start() {
    startError = null;
    try {
      const made = await openMovement(person, {
        kind,
        ...(date ? { effective_on: date } : {}),
        ...(kind === "leaver" ? { reason } : {}),
      });
      await goto(l(`/movements/${made.pid}`));
    } catch (cause) {
      startError = message(cause);
    }
  }
</script>

<svelte:head><title>{tf("pages.movements.page_title", { movements: t("nav.movements") })}</title></svelte:head>

<h1>{t("nav.movements")}</h1>

<SeparationExport />
{#if error}<ErrorNote testid="error" prefixed message={error} />{/if}

{#snippet personCell({ row }: { row: DataGridRow })}
  {@const m = row as unknown as Movement}
  <a href={l(`/movements/${m.pid}`)}>{m.worker_name}</a>
  <span class="muted">· {m.job_title}, {m.department}</span>
{/snippet}

{#snippet progressCell({ row }: { row: DataGridRow })}
  {@const m = row as unknown as Movement}
  {formatNumber(m.progress.closed)}/{formatNumber(m.progress.total)}
  {#if m.progress.overdue > 0}
    <span class="chip" data-testid="overdue-chip">▲ {m.progress.overdue} {t("movements.overdue")}</span>
  {/if}
{/snippet}

{#snippet table(list: Movement[], testid: string, dateLabel: string)}
  {#if list.length === 0}
    <p class="muted">{t("movements.none")}</p>
  {:else}
    <DataTable
      {testid}
      label={dateLabel}
      columns={movementColumns(dateLabel)}
      rows={list as unknown as DataGridRow[]}
      rowId={(row) => String(row.pid)}
    />
  {/if}
{/snippet}

{#if rows === null}
  {#if !error}<p>{t("common.loading")}</p>{/if}
{:else}
  <h2>{t("movements.leavers")}</h2>
  {@render table(leavers, "leavers-table", t("movements.lastDay"))}
  <h2>{t("movements.joiners")}</h2>
  {@render table(joiners, "joiners-table", t("movements.startDay"))}
  <LoadMore more={list.more} loading={list.loadingMore} onmore={() => list.showMore()} />
  {#if list.moreError}<ErrorNote testid="more-error" message={list.moreError} />{/if}
{/if}

<details>
  <summary>{t("movements.start")}</summary>
  <form
    data-testid="movement-form"
    onsubmit={(event) => {
      event.preventDefault();
      void start();
    }}
  >
    <label>
      {t("movements.person")}
      <select bind:value={person} required data-testid="movement-person">
        <option value="" disabled>…</option>
        {#each people as p (p.pid)}<option value={p.pid}>{p.display_name}</option>{/each}
      </select>
    </label>
    <MorePeople people={roster} onadded={(all) => (people = all)} />
    <label>
      <select bind:value={kind} data-testid="movement-kind" aria-label={t("movements.start")}>
        <option value="leaver">{t("movements.kindLeaver")}</option>
        <option value="joiner">{t("movements.kindJoiner")}</option>
      </select>
    </label>
    <label>
      {kind === "leaver" ? t("movements.lastDay") : t("movements.startDay")}
      <input type="date" bind:value={date} required={kind === "leaver"} data-testid="movement-date" />
    </label>
    {#if kind === "leaver"}
      <label>
        {t("movements.reason")}
        <select bind:value={reason} data-testid="movement-reason">
          {#each REASONS as [value, key] (value)}<option {value}>{t(key)}</option>{/each}
        </select>
      </label>
    {/if}
    <button type="submit" data-testid="movement-start">{t("movements.start")}</button>
  </form>
</details>

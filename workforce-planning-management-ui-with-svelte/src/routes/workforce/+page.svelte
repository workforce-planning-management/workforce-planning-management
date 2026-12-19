<script lang="ts">
  import { isoDateIn, utcDateIso } from "#lib/reader-calendar.js";
  import { formatDateRange, formatDateTimeRange, formatInteger, formatNumber, formatTime } from "#lib/locale-format.js";
  import { page } from "$app/state";
  import { errorText } from "#lib/write.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import { decideLeave, ergonomicIssues, listLeaveRequestsPage, listShiftsPage, workingTime, type ShiftRow } from "#lib/api/wpm.js";
  import { t, tf, tn, tv } from "#lib/i18n.svelte.js";
  import { shiftCover } from "#lib/shift-cover.js";
  import { ergonomicItemLabel } from "#lib/ergonomics.js";
  import { createLoader } from "#lib/loader.svelte.js";
  import { createPagedLoader } from "#lib/paged.svelte.js";
  import LoadMore from "#lib/components/LoadMore.svelte";
  import CalendarPanel from "#lib/components/CalendarPanel.svelte";
  import DataTable from "#lib/components/DataTable.svelte";
  import type {
    DataGridColumn,
    DataGridRow,
  } from "@lilydesignsystem/svelte-data-grid";
  import type { PendingLeave } from "#lib/api/types.js";

  type WorkingTimeSignals = Awaited<ReturnType<typeof workingTime>>;

  let actionError = $state<string | null>(null);

  // The requests waiting for a decision come a page at a time from one call, with the name of who asked; a long list
  // says so and offers the rest, rather than being cut off or fetched worker by worker (WPM-R306).
  const pendingList = createPagedLoader<PendingLeave>(() => (limit, cursor) =>
    listLeaveRequestsPage({ limit, cursor }),
  );
  // The shift board asks for a window, from now with no end, and comes a page at a time: a board longer
  // than a page says so and offers the rest, never a silent cut (WPM-T710). The page says which window it shows.
  const shiftList = createPagedLoader<ShiftRow>(() => {
    // The service reads `from` as a UTC day, so it is sent the UTC date of now, not the reader's own date: a reader
    // ahead of UTC would otherwise ask from a midnight still to come and lose a shift under way.
    const from = utcDateIso();
    return (limit, cursor) => listShiftsPage({ from, limit, cursor });
  });
  const loader = createLoader(async () => {
    // The working-time signals and ergonomic issues are read in parallel.
    const [signalsResult, ergResult] = await Promise.allSettled([
      workingTime(),
      ergonomicIssues(),
    ]);
    // One that failed is the page's error: nothing is drawn as empty for it (an unknown is never a zero).
    for (const result of [signalsResult, ergResult]) {
      if (result.status === "rejected") throw result.reason;
    }
    if (
      signalsResult.status !== "fulfilled" ||
      ergResult.status !== "fulfilled"
    ) {
      throw new Error("a read did not finish");
    }
    return {
      signals: signalsResult.value as WorkingTimeSignals,
      ergIssues: ergResult.value,
    };
  });
  const pending = $derived(pendingList.items);
  const shifts = $derived(shiftList.items ?? []);
  const signals = $derived(loader.data?.signals ?? null);
  const ergIssues = $derived(loader.data?.ergIssues ?? null);
  // A failed read of the board is the page's error like any other: it is never drawn as an empty board.
  const error = $derived(loader.error ?? pendingList.error ?? shiftList.error);
  const load = () => Promise.all([loader.load(), pendingList.load(), shiftList.load()]);

  $effect(() => {
    void load();
  });

  async function decide(request: PendingLeave, decision: "approve" | "reject") {
    actionError = null;
    try {
      await decideLeave(request.pid, decision);
      await load();
    } catch (cause) {
      actionError = errorText(cause);
    }
  }

  /** Seats filled of seats needed, each in the page's digits ("1,200 / 1,500"; WPM-T724). */
  const filled = (assigned: number, required: number) =>
    `${formatInteger(assigned)} / ${formatInteger(required)}`;

  const leaveEvents = $derived(
    (pending ?? []).map((r) => ({
      id: r.pid,
      start: r.start_on,
      end: r.end_on,
      title: `${r.worker_display_name} · ${tv(r.kind)}`,
    })),
  );
  /** "1 assigned person is not available", in the reader's plural form; never a reason (WPM-T711). */
  const notAvailable = (people: number) => tn("wf.notAvailable", people, { count: people });

  // Each shift with its cover: the seats held by someone available, not by someone merely assigned (WPM-T711).
  const covered = $derived(shifts.map((s) => ({ ...s.shift, ...shiftCover(s) })));
  const shiftEvents = $derived(
    covered.map((s) => ({
      id: s.pid,
      date: isoDateIn(new Date(s.starts_at)),
      title: `${s.department} ${formatTime(s.starts_at)}`,
      values: {
        filled: s.unavailable
          ? `${filled(s.filled, s.required)} · ${notAvailable(s.unavailable)}`
          : filled(s.filled, s.required),
      },
    })),
  );

  const pendingColumns = $derived<DataGridColumn[]>([
    {
      id: "worker",
      header: t("columns.person"),
      sortable: true,
      accessor: (r) => {
        return (r as unknown as PendingLeave).worker_display_name;
      },
    },
    { id: "kind", header: t("columns.kind"), sortable: true, accessor: (r) => tv(String(r.kind)) },
    {
      id: "start_on",
      header: t("columns.dates"),
      sortable: true,
      format: (_v, r) => `${formatDateRange(r.start_on as string, r.end_on as string)} (${formatNumber(r.days as number)} ${t("common.days")})`,
    },
    { id: "actions", header: t("common.actions"), cell: decideCell },
  ]);
  const rotaColumns = $derived<DataGridColumn[]>([
    { id: "department", header: t("common.department"), sortable: true },
    {
      id: "starts_at",
      header: t("columns.shift"),
      sortable: true,
      format: (_v, r) =>
        formatDateTimeRange(String(r.starts_at), String(r.ends_at)),
    },
    {
      id: "filled",
      header: t("columns.filled"),
      sortable: true,
      cell: coverCell,
    },
  ]);
  const ergColumns = $derived<DataGridColumn[]>([
    {
      id: "display_name",
      header: t("columns.person"),
      sortable: true,
      cell: personDept,
    },
    { id: "workstation", header: t("erg.workstation"), sortable: true },
    { id: "item", header: t("erg.issue"), sortable: true, cell: issueCell },
  ]);
  const flagColumns = $derived<DataGridColumn[]>([
    { id: "display_name", header: t("columns.person"), sortable: true, cell: personDept },
    {
      id: "average",
      header: t("columns.weeklyAverage"),
      cell: averageCell,
    },
    { id: "rest", header: t("columns.restBreaks"), cell: restCell },
  ]);
</script>

<svelte:head><title>{page.data.title}</title></svelte:head>

{#snippet coverCell({ row }: { row: DataGridRow })}
  {filled(Number(row.filled), Number(row.required))}
  {#if row.unavailable}
    <span class="chip warn" data-testid="cover-note">{notAvailable(Number(row.unavailable))}</span>
  {/if}
{/snippet}

{#snippet decideCell({ row }: { row: DataGridRow })}
  {@const request = row as unknown as PendingLeave}
  <button onclick={() => void decide(request, "approve")}>{t("wf.approve")}</button>
  <button onclick={() => void decide(request, "reject")}>{t("wf.reject")}</button>
{/snippet}

{#snippet personDept({ row }: { row: DataGridRow })}
  {row.display_name} <span class="muted">({row.department})</span>
{/snippet}

{#snippet issueCell({ row }: { row: DataGridRow })}
  {row.item}{#if row.note} — <span class="muted">{row.note}</span>{/if}
{/snippet}

{#snippet averageCell({ row }: { row: DataGridRow })}
  {@const flag = row as unknown as NonNullable<typeof signals>["flagged"][number]}
  {@const ceiling = flag.limits.max_average_weekly_minutes}
  {#if flag.over_average && flag.average_weekly && ceiling.state === "resolved" && typeof ceiling.value === "number"}
    <span class="chip">{tf("wf.overAverage", { limit: Math.round(ceiling.value / 60), from: ceiling.from[0]?.code ?? "" })}</span>
    {#if flag.average_weekly.value_minutes_per_week != null}
      {tf("pages.workforce.h_wk", { value_minutes_per_week: Math.round(flag.average_weekly.value_minutes_per_week / 60) })}
    {/if}
  {/if}
{/snippet}

{#snippet restCell({ row }: { row: DataGridRow })}
  {@const flag = row as unknown as NonNullable<typeof signals>["flagged"][number]}
  {@const floor = flag.limits.min_daily_rest_minutes}
  {#each flag.rest_breaches as breach (breach.prev_end)}
    <span class="chip">{tf("wf.restUnder", { limit: floor.state === "resolved" && typeof floor.value === "number" ? Math.round(floor.value / 60) : "?" })}: {breach.gap_minutes % 60
        ? tf("wf.gapHoursMinutes", { hours: Math.floor(breach.gap_minutes / 60), minutes: breach.gap_minutes % 60 })
        : tf("wf.gapHours", { hours: Math.floor(breach.gap_minutes / 60) })}</span>
  {/each}
{/snippet}

<h1>{t("nav.workforce")}</h1>

{#if error}
  <ErrorNote testid="error" prefixed message={error} />
{:else if pending === null || loader.data === null || shiftList.items === null}
  <p>{t("common.loading")}</p>
{:else}
  <h2>{t("wf.leaveRequests")}</h2>
  {#if actionError}
    <ErrorNote testid="action-error" message={actionError} />
  {/if}
  <DataTable
    testid="pending-leave"
    label={t("wf.leaveRequests")}
    columns={pendingColumns}
    rows={pending as unknown as DataGridRow[]}
    rowId={(row) => String(row.pid)}
  />
  <LoadMore more={pendingList.more} loading={pendingList.loadingMore} onmore={() => pendingList.showMore()} />
  {#if pendingList.moreError}<ErrorNote testid="more-error" message={pendingList.moreError} />{/if}
  <CalendarPanel testid="leave-calendar" label={t("calendar.leave")} events={leaveEvents} />

  <h2>{t("wf.rota")}</h2>
  <p class="muted" data-testid="rota-window">{t("wf.rotaWindow")}</p>
  <DataTable
    testid="rota"
    label={t("wf.rota")}
    columns={rotaColumns}
    rows={covered as unknown as DataGridRow[]}
    rowId={(row) => String(row.pid)}
  />
  <div data-testid="rota-more">
    <LoadMore more={shiftList.more} loading={shiftList.loadingMore} onmore={() => shiftList.showMore()} />
  </div>
  {#if shiftList.moreError}<ErrorNote testid="rota-more-error" message={shiftList.moreError} />{/if}
  <CalendarPanel testid="shift-calendar" label={t("calendar.shifts")} events={shiftEvents}
    fields={[{ id: "filled", header: t("columns.filled") }]} />

  {#if ergIssues && ergIssues.issues.length > 0}
    <h2>{t("erg.issues")}</h2>
    <DataTable
      testid="ergonomic-issues"
      label={t("erg.issues")}
      columns={ergColumns}
      rows={ergIssues.issues.map((i, n) => ({ ...i, item: ergonomicItemLabel(i.item_key, i.item), n })) as unknown as DataGridRow[]}
      rowId={(row) => String(row.n)}
    />
  {/if}

  {#if signals}
    <h2>{t("wf.workingTime")}</h2>
    <p class="muted">{signals.derivation}</p>
    {#if signals.not_configured.average > 0 || signals.not_configured.rest > 0}
      <p data-testid="working-time-not-configured">{tf("wf.notConfigured", {
        average: signals.not_configured.average,
        rest: signals.not_configured.rest,
        total: signals.workers_checked,
      })}</p>
    {/if}
    {#if signals.flagged.length === 0}
      <p data-testid="working-time-clear">{t("wf.allClear")}</p>
    {:else}
      <DataTable
        testid="working-time"
        label={t("wf.workingTime")}
        columns={flagColumns}
        rows={signals.flagged as unknown as DataGridRow[]}
        rowId={(row) => String(row.worker_pid)}
      />
    {/if}
  {/if}
{/if}

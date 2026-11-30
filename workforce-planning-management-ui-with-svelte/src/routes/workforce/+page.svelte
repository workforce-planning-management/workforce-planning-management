<script lang="ts">
  import { isoDateIn } from "#lib/reader-calendar.js";
  import { formatDateRange, formatDateTimeRange, formatNumber, formatTime } from "#lib/locale-format.js";
  import { page } from "$app/state";
  import { errorText } from "#lib/write.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import { decideLeave, ergonomicIssues, listWorkers, listLeaveRequests, listShifts, workingTime } from "#lib/api/wpm.js";
  import { t, tf, tv } from "#lib/i18n.svelte.js";
  import { ergonomicItemLabel } from "#lib/ergonomics.js";
  import { createLoader } from "#lib/loader.svelte.js";
  import CalendarPanel from "#lib/components/CalendarPanel.svelte";
  import DataTable from "#lib/components/DataTable.svelte";
  import type {
    DataGridColumn,
    DataGridRow,
  } from "@lilydesignsystem/svelte-data-grid";
  import type { Worker, LeaveRequest } from "#lib/api/types.js";

  type ShiftRow = Awaited<ReturnType<typeof listShifts>>[number];
  type WorkingTimeSignals = Awaited<ReturnType<typeof workingTime>>;

  let actionError = $state<string | null>(null);

  const loader = createLoader(async () => {
    // Load the workers, shift board, working-time signals and ergonomic issues in parallel.
    const [workersResult, shiftsResult, signalsResult, ergResult] =
      await Promise.allSettled([
        listWorkers(),
        listShifts(),
        workingTime(),
        ergonomicIssues(),
      ]);
    // The reads run in parallel, but one that failed is the page's error: nothing is drawn as empty for it
    // (an unknown is never a zero).
    const settled = [workersResult, shiftsResult, signalsResult, ergResult];
    for (const result of settled) {
      if (result.status === "rejected") throw result.reason;
    }
    if (
      workersResult.status !== "fulfilled" ||
      shiftsResult.status !== "fulfilled" ||
      signalsResult.status !== "fulfilled" ||
      ergResult.status !== "fulfilled"
    ) {
      throw new Error("a read did not finish");
    }
    const workers = workersResult.value;
    const byPid = new Map(workers.map((e) => [e.pid, e]));
    const requestLists = await Promise.all(
      workers.map((e) => listLeaveRequests(e.pid)),
    );
    const pending: (LeaveRequest & { worker?: Worker })[] = requestLists
      .flat()
      .filter((r) => r.status === "requested")
      .map((r) => ({ ...r, worker: byPid.get(r.worker_pid) }));
    return {
      pending,
      shifts: shiftsResult.value as ShiftRow[],
      signals: signalsResult.value as WorkingTimeSignals,
      ergIssues: ergResult.value,
    };
  });
  const pending = $derived(loader.data?.pending ?? null);
  const shifts = $derived(loader.data?.shifts ?? []);
  const signals = $derived(loader.data?.signals ?? null);
  const ergIssues = $derived(loader.data?.ergIssues ?? null);
  const error = $derived(loader.error);
  const load = () => loader.load();

  $effect(() => {
    void load();
  });

  async function decide(request: LeaveRequest, decision: "approve" | "reject") {
    actionError = null;
    try {
      await decideLeave(request.pid, decision);
      await load();
    } catch (cause) {
      actionError = errorText(cause);
    }
  }

  const leaveEvents = $derived(
    (pending ?? []).map((r) => ({
      id: r.pid,
      start: r.start_on,
      end: r.end_on,
      title: `${r.worker?.display_name ?? r.worker_pid.slice(0, 8)} · ${tv(r.kind)}`,
    })),
  );
  const shiftEvents = $derived(
    shifts.map((s) => ({
      id: s.shift.pid,
      date: isoDateIn(new Date(s.shift.starts_at)),
      title: `${s.shift.department} ${formatTime(s.shift.starts_at)}`,
      values: { filled: `${s.assignments.length} / ${s.shift.required_headcount}` },
    })),
  );

  const pendingColumns = $derived<DataGridColumn[]>([
    {
      id: "worker",
      header: t("columns.person"),
      sortable: true,
      accessor: (r) => {
        const p = r as unknown as { worker?: { display_name: string }; worker_pid: string };
        return p.worker?.display_name ?? p.worker_pid.slice(0, 8);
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
      id: "assigned",
      header: t("columns.filled"),
      sortable: true,
      format: (v, r) => `${v} / ${r.required_headcount}`,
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

{#snippet decideCell({ row }: { row: DataGridRow })}
  {@const request = row as unknown as LeaveRequest & { worker?: Worker }}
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
    <span class="chip">{tf("wf.restUnder", { limit: floor.state === "resolved" && typeof floor.value === "number" ? Math.round(floor.value / 60) : "?" })}: {Math.floor(breach.gap_minutes / 60)}h{breach.gap_minutes % 60 ? ` ${breach.gap_minutes % 60}m` : ""}</span>
  {/each}
{/snippet}

<h1>{t("nav.workforce")}</h1>

{#if error}
  <ErrorNote testid="error" prefixed message={error} />
{:else if pending === null}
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
  <CalendarPanel testid="leave-calendar" label={t("calendar.leave")} events={leaveEvents} />

  <h2>{t("wf.rota")}</h2>
  <DataTable
    testid="rota"
    label={t("wf.rota")}
    columns={rotaColumns}
    rows={shifts.map((s) => ({ ...s.shift, assigned: s.assignments.length })) as unknown as DataGridRow[]}
    rowId={(row) => String(row.pid)}
  />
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

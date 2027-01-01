<!--
  Contingent workforce (`/contingent`, WPM-R62, WPM-R86): contractors and fixed-term staff in
  aggregate — the share of FTE (each apart), engagements ending in the next 30, 60 and 90 calendar
  days, past their end with no decision, extended many times, and long-running contractors; the
  months in which funding ends; the trend; and the programme roll-up. HR only. Nobody is named in a
  figure: a count of one to nine is withheld and shown as such (never as 0), no total is given, and
  "Show who" opens the list behind a figure by worker number — a read the service audits.
-->
<script lang="ts">
  import { createSections, latestOnly, section } from "#lib/loader.svelte.js";
  import { formatDecimal, formatList, formatMonth, formatNumber, formatPercentValue } from "#lib/locale-format.js";
  import { errorText } from "#lib/write.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import LoadMore from "#lib/components/LoadMore.svelte";
  import { createPagedLoader } from "#lib/paged.svelte.js";
  import { ApiError } from "#lib/api/client.js";
  import {
    contingentList,
    contingentWorkforce,
    openConversionPlansPage,
    type OpenConversionRow,
    programmeRollup,
    type ContingentList,
    type ContingentWorkforce,
    type ProgrammeRollup,
    type Withheld,
  } from "#lib/api/wpm.js";
  import { l, t, tf, tn, tv } from "#lib/i18n.svelte.js";
  import DataTable from "#lib/components/DataTable.svelte";
  import type { DataGridColumn, DataGridRow } from "@lilydesignsystem/svelte-data-grid";

  let view = $state<ContingentWorkforce | null>(null);
  let rollup = $state<ProgrammeRollup | null>(null);
  let forbidden = $state(false);
  let error = $state<string | null>(null);
  let programmeError = $state<string | null>(null);
  let open = $state<ContingentList | null>(null);
  let people = $state<Awaited<ReturnType<typeof contingentList>>["people"] | null>(null);
  let listError = $state<string | null>(null);
  const plans = createPagedLoader<OpenConversionRow>(
    () => (limit, cursor) => openConversionPlansPage(undefined, limit, cursor),
  );
  const conversions = $derived(plans.items);
  let conversionsOpen = $state(false);

  /** Open plans and engagements past their end with none: names workers by number, and the service audits each page read. */
  async function showConversions() {
    conversionsOpen = !conversionsOpen;
    if (conversionsOpen) await plans.load();
    else plans.reset();
  }

  // Programme figures can fail independently of the funding and engagement report.
  const reports = createSections({
    workforce: section(() => contingentWorkforce(), (v) => (view = v), () => null),
    programmes: section(() => programmeRollup(), (v) => (rollup = v), () => null),
  }, (part, message, cause) => {
    const denied = cause instanceof ApiError && (cause.status === 401 || cause.status === 403);
    if (part === "workforce") {
      forbidden = denied;
      error = denied ? null : message;
    } else {
      programmeError = denied ? null : message;
    }
  });

  $effect(() => {
    void reports.refresh();
    return () => reports.drop();
  });

  // Closing and reopening the same list starts another audited read. Only that
  // request may show worker numbers or an error, even if the list name matches.
  const listGuard = latestOnly();
  async function show(list: ContingentList | null) {
    const current = listGuard.begin();
    if (list === null) {
      open = null;
      people = null;
      return;
    }
    open = list;
    people = null;
    listError = null;
    try {
      const result = await contingentList(list);
      if (current()) people = result.people;
    } catch (cause) {
      if (current()) listError = errorText(cause);
    }
  }

  const pct = (n: number | null) => formatPercentValue(n, 1);
  const fte = (n: number | null) => formatDecimal(n, 2);

  const pctFmt = (v: unknown) => pct(v as number | null);
  const fteFmt = (v: unknown) => fte(v as number | null);

  const departmentColumns = $derived<DataGridColumn[]>([
    { id: "department", header: t("common.department"), sortable: true },
    { id: "headcount", header: t("contingent.people"), sortable: true, align: "end" },
    { id: "contractor_percent_of_fte", header: t("contingent.contractors"), sortable: true, align: "end", format: pctFmt },
    { id: "fixed_term_percent_of_fte", header: t("contingent.fixedTerm"), sortable: true, align: "end", format: pctFmt },
  ]);

  const whoColumns = $derived<DataGridColumn[]>([
    { id: "worker_number", pinned: "start", header: t("contingent.workerNumber"), sortable: true },
    { id: "department", header: t("common.department"), sortable: true },
    { id: "employment_type", header: t("engagement.basis"), sortable: true, accessor: (r) => tv(String(r.employment_type)) },
    { id: "engagement_ends_on", type: "date", header: t("engagement.ends"), sortable: true },
  ]);

  const conversionColumns = $derived<DataGridColumn[]>([
    { id: "worker_number", pinned: "start", header: t("contingent.workerNumber"), sortable: true, cell: conversionWorkerCell },
    { id: "department", header: t("common.department"), sortable: true },
    { id: "employment_type", header: t("engagement.basis"), sortable: true, accessor: (r) => tv(String(r.employment_type)) },
    { id: "engagement_ends_on", type: "date", header: t("engagement.ends"), sortable: true },
    {
      id: "plan",
      header: t("conversion.plan"),
      sortable: true,
      accessor: (r) => {
        const plan = r.plan as OpenConversionRow["plan"];
        return plan ? `${tv(plan.intent)} · ${tv(plan.status)}` : null;
      },
    },
    {
      id: "flags",
      header: t("conversion.flags"),
      accessor: (r) => formatList((r.flags as string[]).map(tv)) || null,
    },
  ]);

  const fundingColumns = $derived<DataGridColumn[]>([
    {
      id: "month",
      header: t("contingent.month"),
      format: (v) => (v === "already_ended" ? t("contingent.alreadyEnded") : formatMonth(String(v))),
    },
    { id: "people", header: t("contingent.people"), align: "end", cell: withheldCell },
    { id: "fte", header: t("contingent.fte"), align: "end", format: fteFmt },
  ]);

  const trendColumns = $derived<DataGridColumn[]>([
    { id: "as_of", header: t("contingent.date"), sortable: true },
    { id: "contractor_percent_of_fte", header: t("contingent.contractors"), sortable: true, align: "end", format: pctFmt },
    { id: "fixed_term_percent_of_fte", header: t("contingent.fixedTerm"), sortable: true, align: "end", format: pctFmt },
  ]);

  const programmeColumns = $derived<DataGridColumn[]>([
    { id: "month", header: t("contingent.month"), sortable: true, format: (v) => formatMonth(String(v)) },
    { id: "funded_fte", header: t("contingent.fundedFte"), sortable: true, align: "end", format: fteFmt },
    { id: "contractor_percent_of_fte", header: t("contingent.contractors"), sortable: true, align: "end", format: pctFmt },
    { id: "fixed_term_percent_of_fte", header: t("contingent.fixedTerm"), sortable: true, align: "end", format: pctFmt },
    { id: "engagements_ending", header: t("contingent.engagementsEnding"), sortable: true, align: "end", cell: withheldCell },
    { id: "funding_ending", header: t("contingent.fundingEnding"), sortable: true, align: "end", cell: withheldCell },
  ]);

  const figures = $derived(
    view === null
      ? []
      : ([
          ["ending_within_30", t("contingent.ending30"), view.engagements.ending_within_30_calendar_days],
          ["ending_31_to_60", t("contingent.ending60"), view.engagements.ending_31_to_60_calendar_days],
          ["ending_61_to_90", t("contingent.ending90"), view.engagements.ending_61_to_90_calendar_days],
          ["past_end_undecided", t("contingent.pastEnd"), view.engagements.past_end_with_no_decision],
          [
            "much_extended",
            tf("contingent.extended", { times: view.engagements.extended_more_than.times }),
            view.engagements.extended_more_than.people,
          ],
          [
            "long_running_contractors",
            tf("contingent.longRunning", {
              months: view.engagements.contractors_engaged_longer_than.calendar_months,
            }),
            view.engagements.contractors_engaged_longer_than.people,
          ],
        ] as Array<[ContingentList, string, Withheld]>),
  );
</script>

<svelte:head><title>{t("titles.contingent")}</title></svelte:head>

{#snippet conversionWorkerCell({ row }: { row: DataGridRow })}
  <a href={l(`/workers/${row.worker_pid}`)}>{row.worker_number}</a>
{/snippet}

{#snippet withheldCell({ value }: { value: unknown })}
  {#if value === null || value === undefined}<span class="muted">{t("contingent.withheld")}</span>{:else}{formatNumber(Number(value))}{/if}
{/snippet}

<h1>{t("contingent.title")}</h1>
<p class="muted">{t("contingent.hint")}</p>

{#if forbidden}
  <p class="muted" data-testid="contingent-forbidden">{t("contingent.forbidden")}</p>
{:else if error}
  <ErrorNote testid="error" prefixed message={error} />
  <button type="button" data-testid="contingent-retry" onclick={() => void reports.refresh("workforce")}>{t("common.retry")}</button>
{:else if view === null}
  <p>{t("common.loading")}</p>
{:else}
  <section class="panel" data-testid="contingent-share">
    <h2>{t("contingent.share")}</h2>
    <p>
      <strong data-testid="share-contractor">{pct(view.contractor_percent_of_fte)}</strong> {t("contingent.contractors")} ·
      <strong data-testid="share-fixed-term">{pct(view.fixed_term_percent_of_fte)}</strong> {t("contingent.fixedTerm")}
      <span class="muted">· {tf("contingent.employed", { headcount: view.headcount, fte: fte(view.fte) })}</span>
    </p>
    {#if view.departments_shown}
      <DataTable
        testid="contingent-departments"
        exportName="contingent-departments"
        label={t("contingent.share")}
        columns={departmentColumns}
        rows={view.by_department as unknown as DataGridRow[]}
        rowId={(row) => String(row.department)}
      />
    {:else}
      <p class="muted" data-testid="departments-withheld">{t("contingent.departmentsWithheld")}</p>
    {/if}
  </section>

  <section class="panel" data-testid="contingent-engagements">
    <h2>{t("contingent.engagements")}</h2>
    <div class="scroll">
      <!-- Plain table: a headerless label / count / button list, and the grid needs column headers. -->
      <table>
        <tbody>
          {#each figures as [list, label, n] (list)}
            <tr data-testid={`figure-${list}`}>
              <td>{label}</td>
              <td data-testid={`figure-${list}-count`}>
                {#if n === null}<span class="muted">{t("contingent.withheld")}</span>{:else}<strong>{formatNumber(n)}</strong>{/if}
              </td>
              <td>
                <button type="button" data-testid={`show-${list}`} aria-expanded={open === list} onclick={() => void show(open === list ? null : list)}>
                  {open === list ? t("contingent.hideWho") : t("contingent.showWho")}
                </button>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    {#if open}
      <div data-testid="contingent-who">
        <h3>{t("contingent.whoTitle")} — {tv(open)}</h3>
        {#if listError}
          <ErrorNote prefixed message={listError} />
          <button type="button" data-testid="people-retry" onclick={() => void show(open)}>{t("common.retry")}</button>
        {:else if people === null}
          <p>{t("common.loading")}</p>
        {:else if people.length === 0}
          <p class="muted">{t("contingent.nobody")}</p>
        {:else}
          <DataTable
            testid="contingent-who-table"
            label={t("contingent.whoTitle")}
            columns={whoColumns}
            rows={people as unknown as DataGridRow[]}
            rowId={(row) => String(row.worker_pid)}
            pageSize={25}
          />
        {/if}
      </div>
    {/if}
    <p class="muted">{t("contingent.noTotal")}</p>
  </section>

  <section class="panel" data-testid="contingent-conversions">
    <h2>{t("conversion.listTitle")}</h2>
    <p class="muted">{t("conversion.listHint")}</p>
    <button type="button" data-testid="show-conversions" aria-expanded={conversionsOpen} onclick={() => void showConversions()}>
      {conversionsOpen ? t("conversion.hidePlans") : t("conversion.showPlans")}
    </button>
    {#if conversionsOpen}
      {#if plans.error}
        <ErrorNote prefixed message={plans.error} />
        <button type="button" data-testid="conversions-retry" onclick={plans.load}>{t("common.retry")}</button>
      {:else if conversions === null}
        <p>{t("common.loading")}</p>
      {:else if conversions.length === 0}
        <p class="muted" data-testid="conversions-none">{t("conversion.nobody")}</p>
      {:else}
        <DataTable
          testid="conversion-table"
          label={t("conversion.listTitle")}
          columns={conversionColumns}
          rows={conversions as unknown as DataGridRow[]}
          rowId={(row) => String(row.worker_pid)}
          pageSize={25}
        />
        <LoadMore more={plans.more} loading={plans.loadingMore} onmore={() => plans.showMore()} />
        {#if plans.moreError}<ErrorNote testid="more-error" message={plans.moreError} />{/if}
      {/if}
    {/if}
  </section>

  <section class="panel" data-testid="contingent-funding">
    <h2>{t("contingent.fundingByMonth")}</h2>
    <DataTable
      label={t("contingent.fundingByMonth")}
      columns={fundingColumns}
      rows={view.funding_ends as unknown as DataGridRow[]}
      rowId={(row) => String(row.month)}
    />
  </section>

  <section class="panel" data-testid="contingent-trend">
    <h2>{t("contingent.trend")}</h2>
    {#if view.trend.status === "insufficient_history"}
      <p class="muted" data-testid="trend-insufficient">{t("contingent.trendInsufficient")}</p>
    {:else}
      <DataTable
        testid="trend-table"
        label={t("contingent.trend")}
        columns={trendColumns}
        rows={view.trend.points as unknown as DataGridRow[]}
        rowId={(row) => String(row.as_of)}
      />
    {/if}
  </section>
{/if}

{#if !forbidden}
  {#if programmeError}
    <h2>{t("contingent.programmes")}</h2>
    <ErrorNote testid="programmes-error" prefixed message={programmeError} />
    <button type="button" data-testid="programmes-retry" onclick={() => void reports.refresh("programmes")}>{t("common.retry")}</button>
  {:else if rollup}
    <section class="panel" data-testid="contingent-programmes">
      <h2>{t("contingent.programmes")}</h2>
      <p class="muted">{t("contingent.programmesHint")}</p>
      {#if rollup.withheld_programmes > 0}
        <p class="muted" data-testid="programmes-withheld">
          {tn("contingent.programmesWithheld", rollup.withheld_programmes, { count: rollup.withheld_programmes })}
        </p>
      {/if}
      {#if rollup.programmes.length === 0 && rollup.withheld_programmes === 0}
        <p class="muted" data-testid="programmes-none">{t("contingent.noProgrammes")}</p>
      {/if}
      {#each rollup.programmes as p (p.programme)}
        <h3>{p.programme}</h3>
        <DataTable
          testid={`programme-${p.programme}`}
          label={p.programme}
          columns={programmeColumns}
          rows={p.months as unknown as DataGridRow[]}
          rowId={(row) => String(row.month)}
        />
      {/each}
    </section>
  {/if}
{/if}

<style>
  .scroll {
    overflow-x: auto;
  }
  .scroll :global(td),
  .scroll :global(th) {
    overflow-wrap: normal;
  }
  .scroll :global(td:nth-child(2)) {
    white-space: nowrap;
  }
  .scroll :global(button) {
    white-space: nowrap;
  }
</style>

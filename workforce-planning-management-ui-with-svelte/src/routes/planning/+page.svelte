<!--
  Strategic workforce planning (`/planning`): a plan is a draft world of
  aggregate hypothetical headcount — it never touches live worker records.
  Per department and date: planned demand, projected supply (stated attrition,
  no hires assumed), the headcount gap, and the competency gap against a role
  profile; plus whether the plan serves its strategic objectives. Gaps are
  aggregate and levers are suggestions, never decisions.
-->
<script lang="ts">
  import TableScroll from "#lib/components/planning/TableScroll.svelte";
  import { todayIso } from "#lib/reader-calendar.js";
  import { arrow, formatDate, formatDateRange, formatList, numberToInput, parseScaled, formatNumber } from "#lib/locale-format.js";
  import { createSections, guardedLoad, section, unreadText } from "#lib/loader.svelte.js";
  import { readEach } from "#lib/bounded.js";
  import { listCarriesLines, overviewFromList, overviewFromReads, type PlanOverview } from "#lib/plan-overview.js";
  import PlanForecast from "#lib/components/planning/PlanForecast.svelte";
  import PlanTolerances from "#lib/components/planning/PlanTolerances.svelte";
  import ScenarioVersionsPanel from "#lib/components/planning/ScenarioVersionsPanel.svelte";
  import { errorText, sure } from "#lib/write.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import { page } from "$app/state";
  import {
    addPlanObjective,
    createWorkforcePlan,
    getWorkforcePlan,
    listRoleProfiles,
    listWorkforcePlans,
    planAlignment,
    planCost,
    planForecast,
    planEscalations,
    planTolerances,
    removeDemandLine,
    setDemandLine,
    setLineObjectives,
    setPlanStatus,
    PLAN_BASES,
  } from "#lib/api/wpm.js";
  import LilyGantt from "#lib/components/LilyGantt.svelte";
  import LilyKanban from "#lib/components/LilyKanban.svelte";
  import { i18n, t, tf, tv } from "#lib/i18n.svelte.js";
  import { currencyCode, toMinor } from "#lib/money.js";
  import DataTable from "#lib/components/DataTable.svelte";
  import type { DataGridColumn, DataGridRow } from "@lilydesignsystem/svelte-data-grid";

  type Plans = Awaited<ReturnType<typeof listWorkforcePlans>>;
  type Plan = Awaited<ReturnType<typeof getWorkforcePlan>>;
  type Forecast = Awaited<ReturnType<typeof planForecast>>;
  type Alignment = Awaited<ReturnType<typeof planAlignment>>;
  type Cost = Awaited<ReturnType<typeof planCost>>;
  type Tolerances = Awaited<ReturnType<typeof planTolerances>>;
  type Escalations = Awaited<ReturnType<typeof planEscalations>>;

  const NEXT: Record<string, string[]> = {
    draft: ["active", "archived"],
    active: ["archived"],
    archived: [],
  };

  const organizationRefs = $derived((page.data.scope ?? []) as string[]);

  let plans = $state<Plans>([]);
  let selected = $state("");
  let comparePicks = $state<Array<{ pid: string; planName: string; version: number }>>([]);
  let plan = $state<Plan | null>(null);
  let forecast = $state<Forecast | null>(null);
  let alignment = $state<Alignment | null>(null);
  let cost = $state<Cost | null>(null);
  let tolerances = $state<Tolerances | null>(null);
  let escalations = $state<Escalations>([]);
  let roles = $state<Awaited<ReturnType<typeof listRoleProfiles>>>([]);
  // The headcount column and the timeline come with the list, in one read (WPM-T722). A service from before that
  // gives neither; then each plan is read, a few at a time, and those reads are kept so the open plan is not read twice.
  let overview = $state<PlanOverview>({ totals: {}, timeline: [], unread: [] });
  let details = $state<Plan[]>([]);
  /** The list has been read at least once: until then "no plans yet" is not known, and is not said. */
  let listRead = $state(false);
  const totals = $derived(overview.totals);
  /** Names of the plans in the list whose lines could not be read: not on the timeline, their headcount not known. */
  const unread = $derived(overview.unread);
  let error = $state<string | null>(null);

  let busy = $state(false);
  let listError = $state<string | null>(null);
  let roleError = $state<string | null>(null);

  let name = $state("");
  let org = $state("");
  let start = $state("");
  let end = $state("");
  /** Percentages and the FTE are typed in the page's own number format ("2,5" in German); empty is unknown (WPM-T375). */
  let attritionPct = $state("");
  /** The budget as typed, in the page's own number format; empty is no budget. */
  let budget = $state("");
  /** No currency is assumed: a budget names its own (WPM-T376). */
  let budgetCurrency = $state("");
  let onCostPct = $state("");
  let department = $state("");
  let lineRole = $state("");
  let targetOn = $state("");
  let headcount = $state(1);
  let lineBasis = $state("permanent");
  let lineEnds = $state("");
  let lineProgramme = $state("");
  /** FTE across the headcount, in people (2.5); empty is unknown, never assumed. */
  let lineFte = $state("");
  let objectiveTitle = $state("");

  /** The plans' horizons as bars, each demand line a milestone under its plan. */
  const timeline = $derived.by(() => {
    if (overview.timeline.length === 0) return null;
    const tasks = overview.timeline.flatMap((p) => [
      { id: p.pid, label: p.name, start: p.horizon_start, end: p.horizon_end },
      ...p.lines.map((l) => ({
        id: l.pid,
        label: `${l.department}${l.job_title ? ` (${l.job_title})` : ""} · ${formatNumber(l.target_headcount)}`,
        start: l.target_on,
        end: l.target_on,
        parentId: p.pid,
      })),
    ]);
    const starts = tasks.map((x) => x.start).sort();
    const ends = tasks.map((x) => x.end).sort();
    return {
      tasks,
      range: { start: starts[0] ?? "", end: ends[ends.length - 1] ?? "" },
    };
  });
  const today = todayIso();

  const PLAN_COLUMNS = $derived(["draft", "active", "archived"].map((id) => ({ id, title: tv(id) })));
  const planCards = $derived(
    plans.map((p) => ({ id: p.pid, columnId: p.status, title: tf("pages.planning.card_title", { name: p.name, lines: p.demand_lines }) })),
  );

  function movePlan(pid: string, to: string) {
    const item = plan?.pid === pid ? plan : plans.find((p) => p.pid === pid);
    if (busy || item?.pid !== pid || !NEXT[item.status]?.includes(to)) return;
    if (to === "archived" && !sure(tf("pages.planning.mark", { next: tv(to) }), item.name)) return;
    void run(() => setPlanStatus(pid, to));
  }

  const editable = (p: Plan) => p.status !== "archived";

  // The older list already read each plan. Only use that copy for the list it came with (WPM-T722).
  const reads = {
    plan: section(async () => details.find((d) => d.pid === selected) ?? getWorkforcePlan(selected), (v) => (plan = v), () => null),
    forecast: section(() => planForecast(selected), (v) => (forecast = v), () => null),
    alignment: section(() => planAlignment(selected), (v) => (alignment = v), () => null),
    cost: section(() => planCost(selected), (v) => (cost = v), () => null),
    tolerances: section(() => planTolerances(selected), (v) => (tolerances = v), () => null),
    escalations: section(() => planEscalations(selected), (v) => (escalations = v), () => []),
  };
  type Part = keyof typeof reads;
  const labels = $derived({
    plan: t("pages.planning.plan"),
    forecast: t("pages.planning.projected_supply"),
    cost: t("pages.planning.cost_of_closing_the_gaps_by_hiring"),
    alignment: t("pages.planning.alignment_with_strategy"),
    tolerances: t("pages.planning.tolerances"),
    escalations: t("pages.planning.escalation_history"),
  });
  let failures = $state<Partial<Record<Part, string>>>({});
  const failedParts = $derived(Object.keys(failures) as Part[]);
  const panels = createSections(reads, (part, message, cause) => {
    const failure = message && part !== "plan" ? unreadText(cause) : message;
    if (failure) failures[part] = failure;
    else delete failures[part];
  });

  function selectPlan(pid: string) {
    if (pid === selected) return;
    panels.reset();
    selected = pid;
    department = lineRole = targetOn = lineEnds = lineProgramme = lineFte = objectiveTitle = "";
    headcount = 1;
    lineBasis = "permanent";
  }

  function openPlan(pid: string) {
    error = null;
    selectPlan(pid);
    void panels.refresh();
  }

  const readPlans = guardedLoad(
    async () => {
      const found = await listWorkforcePlans({ include: "demand_lines" });
      if (listCarriesLines(found)) return { found, full: [] as Plan[], seen: overviewFromList(found) };
      // An older service: each plan's lines, a few plans at a time; a plan that could not be read is named, not dropped.
      const read = await readEach(found, (p) => getWorkforcePlan(p.pid));
      return {
        found,
        full: read.flatMap((r) => (r.value ? [r.value] : [])),
        seen: overviewFromReads(read),
      };
    },
    ({ found, full, seen }) => {
      listError = null;
      plans = found;
      listRead = true;
      if (!found.some((p) => p.pid === selected)) selectPlan(found[0]?.pid ?? "");
      details = full;
      overview = seen;
    },
    (cause) => {
      listError = errorText(cause);
      listRead = false;
      plans = [];
      details = [];
      overview = { totals: {}, timeline: [], unread: [] };
    },
  );
  async function loadAll() {
    await readPlans();
    if (selected) await panels.refresh();
  }

  async function loadRoles() {
    try {
      roles = await listRoleProfiles();
      roleError = null;
    } catch (cause) {
      roleError = unreadText(cause);
    }
  }

  $effect(() => {
    void loadRoles();
    void loadAll();
  });

  $effect(() => {
    if (!org && organizationRefs.length > 0) org = organizationRefs[0] ?? "";
  });

  /** Wait for the write and the reads it affects. A refused write leaves the form filled in (WPM-T777). */
  async function run(action: () => Promise<unknown>, refresh = loadAll): Promise<boolean> {
    if (busy) return false;
    busy = true;
    error = null;
    try {
      await action();
      await refresh();
      return true;
    } catch (cause) {
      error = errorText(cause);
      return false;
    } finally {
      busy = false;
    }
  }

  function removeLine(p: Plan, line: Plan["demand_lines"][number]) {
    const about = [p.name, line.department, line.job_title, formatDate(line.target_on)].filter(Boolean).join(" · ");
    if (sure(t("pages.planning.remove"), about)) void run(() => removeDemandLine(p.pid, line.pid));
  }

  async function toggleObjective(lineId: string, current: string[], objective: string) {
    const next = current.includes(objective)
      ? current.filter((o) => o !== objective)
      : [...current, objective];
    await run(() => setLineObjectives(selected, lineId, next));
  }

  const compareColumns = $derived<DataGridColumn[]>([
    { id: "name", header: t("pages.planning.plan"), sortable: true, rowHeader: true, cell: planCell },
    { id: "status", header: t("pages.planning.status"), sortable: true, format: (v) => tv(String(v)) },
    {
      id: "horizon_start",
      header: t("pages.planning.horizon"),
      sortable: true,
      format: (_v, r) => formatDateRange(r.horizon_start as string, r.horizon_end as string),
    },
    { id: "demand_lines", header: t("pages.planning.lines"), sortable: true, align: "end" },
    {
      id: "planned_headcount",
      header: t("pages.planning.planned_headcount"),
      sortable: true,
      align: "end",
      accessor: (r) => totals[String(r.pid)] ?? null,
    },
  ]);

</script>

{#snippet planCell({ row }: { row: DataGridRow })}
  <button type="button" disabled={busy} onclick={() => openPlan(String(row.pid))}>{row.name}</button>
{/snippet}

<svelte:head><title>{tf("pages.planning.page_title", { planning: t("nav.planning") })}</title></svelte:head>

<h1>{t("nav.planning")}</h1>
{#if error}<ErrorNote testid="error" message={error} />{/if}
<p class="muted">
  {t("pages.planning.a_plan_is_a_draft_world_of")}
</p>

<h2>{t("pages.planning.plans")}</h2>
<LilyKanban
  label={t("pages.planning.workforce_plans_by_status")}
  columns={PLAN_COLUMNS}
  cards={planCards}
  onMove={movePlan}
/>
{#if timeline}
  <LilyGantt
    label={t("pages.planning.plan_timeline")}
    caption={t("pages.planning.plan_timeline_caption")}
    range={timeline.range}
    tasks={timeline.tasks}
    {today}
    timeUnit="month"
  />
{/if}
{#if unread.length > 0}
  <ErrorNote
    testid="plans-unread"
    message={tf("pages.planning.plans_unread", { count: unread.length, names: formatList(unread) })}
  />
{/if}
{#if listError}
  <ErrorNote testid="error" message={listError} />
  <button type="button" disabled={busy} onclick={loadAll}>{t("common.retry")}</button>
{:else if !listRead}
  <!-- Not read yet, or the read failed (the error is above): an empty list is not claimed. -->
{:else if plans.length === 0}
  <p class="muted" data-testid="plan-compare">{t("pages.planning.no_plans_yet")}</p>
{:else}
  <DataTable
    testid="plan-compare"
    label={t("pages.planning.plan")}
    columns={compareColumns}
    rows={plans as unknown as DataGridRow[]}
    rowId={(row) => String(row.pid)}
  />
{/if}

<form
  onsubmit={(event) => {
    event.preventDefault();
    error = null;
    let budgetPart = {};
    if (budget.trim() !== "") {
      const code = currencyCode(budgetCurrency);
      if (code === null) {
        error = t("pages.planning.budget_needs_currency");
        return;
      }
      const minor = toMinor(budget, code, i18n.locale);
      if (minor === null || minor < 0) {
        error = t("pages.planning.bad_budget");
        return;
      }
      budgetPart = { budget_minor: minor, budget_currency: code };
    }
    // A percentage to basis points: "2,5" is 250.
    const attritionBp = attritionPct.trim() === "" ? undefined : parseScaled(attritionPct, 2);
    const onCostBp = onCostPct.trim() === "" ? undefined : parseScaled(onCostPct, 2);
    for (const [bp, label] of [
      [attritionBp, t("pages.planning.annual_attrition_blank_observed")],
      [onCostBp, t("pages.planning.employer_on_cost")],
    ] as const) {
      if (bp === null || (bp !== undefined && (bp < 0 || bp > 10000))) {
        error = tf("common.badNumber", { field: label, min: 0, max: 100, example: numberToInput(2.5) });
        return;
      }
    }
    void run(async () => {
      const submitted = name;
      const created = await createWorkforcePlan({
        name,
        organization_ref: org,
        horizon_start: start,
        horizon_end: end,
        ...(typeof attritionBp === "number" ? { attrition_bp: attritionBp } : {}),
        ...budgetPart,
        ...(typeof onCostBp === "number" ? { on_cost_bp: onCostBp } : {}),
      });
      if (name === submitted) name = "";
      selectPlan(created.pid);
    });
  }}
>
  <label>{t("pages.planning.name")} <input data-testid="plan-name" bind:value={name} required /></label>
  <label>
    {t("pages.planning.organization")}
    {#if organizationRefs.length > 0}
      <select bind:value={org} required>
        {#each organizationRefs as ref (ref)}<option value={ref}>{ref}</option>{/each}
      </select>
    {:else}
      <!-- No membership to choose from (a demo service with enforcement off): the URN is typed. -->
      <input data-testid="plan-org" bind:value={org} required />
    {/if}
  </label>
  <label>{t("pages.planning.from")} <input type="date" data-testid="plan-start" bind:value={start} required /></label>
  <label>{t("pages.planning.to")} <input type="date" data-testid="plan-end" bind:value={end} required /></label>
  <label>{t("pages.planning.annual_attrition_blank_observed")} <input inputmode="decimal" data-testid="plan-attrition" bind:value={attritionPct} /></label>
  <label>{t("pages.planning.annual_hiring_budget")} <input inputmode="decimal" data-testid="plan-budget" bind:value={budget} /></label>
  <label>{t("pages.planning.currency")} <input maxlength="3" size="4" data-testid="plan-currency" bind:value={budgetCurrency} /></label>
  <label>{t("pages.planning.employer_on_cost")} <input inputmode="decimal" data-testid="plan-on-cost" bind:value={onCostPct} /></label>
  <button type="submit" disabled={busy} data-testid="plan-create">{t("pages.planning.create_plan")}</button>
</form>

{#if selected}
  <h2>{plan?.name ?? plans.find((p) => p.pid === selected)?.name}
    {#if plan}<span class="chip">{tv(plan.status)}</span>{/if}
  </h2>
  {#each NEXT[plan?.status ?? ""] ?? [] as next (next)}
    <button type="button" disabled={busy} onclick={() => movePlan(selected, next)}>{tf("pages.planning.mark", { next: tv(next) })}</button>
  {/each}

  {#each failedParts as part (part)}
    <h3>{labels[part]}</h3>
    <ErrorNote testid="plan-{part}-error" message={failures[part]!} />
    <button type="button" disabled={busy} onclick={() => void panels.refresh(part)}>{t("common.retry")}</button>
  {/each}
  <PlanForecast {forecast} {cost} {alignment} />

  {#key selected}
    <PlanTolerances
      planPid={selected}
      planName={plan?.name ?? ""}
      {tolerances}
      {escalations}
      editable={!!plan && editable(plan)}
      busy={busy || !plan}
      run={(action) => run(action, () => panels.refresh("tolerances", "escalations"))}
    />
  {/key}
{/if}

{#if plan}
  <h3>{t("pages.planning.demand_lines")}</h3>
  <!-- Plain table: one checkbox column per strategic objective (dynamic columns) whose inputs keep focus across re-renders. -->
  <TableScroll label={t("pages.planning.demand_lines")}>
  <table>
    <thead>
      <tr><th>{t("pages.planning.department")}</th><th>{t("pages.planning.role")}</th><th>{t("pages.planning.date")}</th><th>{t("pages.planning.headcount")}</th><th>{t("contingent.fte")}</th><th>{t("engagement.basis")}</th><th>{t("plan.programme")}</th>{#each plan.objectives as o (o.pid)}<th>{o.title}</th>{/each}<th></th></tr>
    </thead>
    <tbody>
      {#each plan.demand_lines as line (line.pid)}
        <tr>
          <td>{line.department}</td><td>{line.job_title ?? t("pages.planning.any")}</td><td>{formatDate(line.target_on)}</td><td>{formatNumber(line.target_headcount)}</td>
          <td>{formatNumber(line.target_fte)}</td>
          <td>{tv(line.basis)}{#if line.expected_ends_on} <span class="muted">{arrow()} {formatDate(line.expected_ends_on)}</span>{/if}</td>
          <td>{line.programme_ref ?? "—"}</td>
          {#each plan.objectives as o (o.pid)}
            <td>
              <input
                type="checkbox"
                aria-label={tf("pages.planning.line_serves", { department: line.department, objective: o.title })}
                checked={line.objective_pids.includes(o.pid)}
                disabled={busy || !editable(plan)}
                onchange={(event) => {
                  // The browser toggles before the request. Keep the saved state until the new set is read.
                  event.currentTarget.checked = line.objective_pids.includes(o.pid);
                  void toggleObjective(line.pid, line.objective_pids, o.pid);
                }}
              />
            </td>
          {/each}
          <td>
            {#if editable(plan)}<button type="button" disabled={busy} onclick={() => removeLine(plan!, line)}>{t("pages.planning.remove")}</button>{/if}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
  </TableScroll>

  {#if editable(plan)}
    <h3>{t("pages.planning.add_demand")}</h3>
    {#if roleError}
      <ErrorNote testid="roles-error" message={roleError} />
      <button type="button" onclick={loadRoles}>{t("common.retry")}</button>
    {/if}
    <form
      onsubmit={(event) => {
        event.preventDefault();
        // FTE across the headcount to centi-FTE: "2,5" is 250.
        const fteCenti = lineFte.trim() === "" ? undefined : parseScaled(lineFte, 2);
        if (fteCenti === null || (fteCenti !== undefined && fteCenti < 0)) {
          error = tf("common.badNumberAtLeast", { field: t("plan.fteOptional"), min: 0, example: numberToInput(2.5) });
          return;
        }
        error = null;
        void run(() =>
          setDemandLine(plan!.pid, {
            department,
            target_on: targetOn,
            target_headcount: headcount,
            basis: lineBasis,
            ...(lineRole ? { role_profile_pid: lineRole } : {}),
            ...(fteCenti === undefined ? {} : { target_fte_percent: fteCenti }),
            ...(lineBasis !== "permanent" && lineEnds ? { expected_ends_on: lineEnds } : {}),
            ...(lineProgramme.trim() ? { programme_ref: lineProgramme.trim() } : {}),
          }),
        );
      }}
    >
      <label>{t("pages.planning.department")} <input data-testid="line-department" bind:value={department} required /></label>
      <label>
        {t("pages.planning.role_optional")}
        <select bind:value={lineRole}>
          <option value="">{t("pages.planning.any")}</option>
          {#each roles as r (r.pid)}<option value={r.pid}>{r.job_title}</option>{/each}
        </select>
      </label>
      <label>{t("pages.planning.target_date")} <input data-testid="line-target" type="date" min={plan.horizon_start} max={plan.horizon_end} bind:value={targetOn} required /></label>
      <label>{t("pages.planning.headcount")} <input type="number" min="0" bind:value={headcount} required /></label>
      <label>{t("plan.fteOptional")} <input data-testid="line-fte" inputmode="decimal" bind:value={lineFte} /></label>
      <label>
        {t("engagement.basis")}
        <select data-testid="line-basis" bind:value={lineBasis}>
          {#each PLAN_BASES as b (b)}<option value={b}>{tv(b)}</option>{/each}
        </select>
      </label>
      {#if lineBasis !== "permanent"}
        <label>{t("plan.expectedEnd")} <input data-testid="line-ends" type="date" min={targetOn || plan.horizon_start} bind:value={lineEnds} required={lineBasis !== "intern"} /></label>
      {/if}
      <label>{t("plan.programmeOptional")} <input data-testid="line-programme" bind:value={lineProgramme} /></label>
      <button type="submit" disabled={busy} data-testid="line-add">{t("pages.planning.add")}</button>
    </form>
    <h3>{t("pages.planning.add_an_objective")}</h3>
    <form
      onsubmit={(event) => {
        event.preventDefault();
        void run(async () => {
          const title = objectiveTitle;
          await addPlanObjective(plan!.pid, { title });
          if (objectiveTitle === title) objectiveTitle = "";
        });
      }}
    >
      <label>{t("pages.planning.objective")} <input data-testid="objective-title" bind:value={objectiveTitle} required /></label>
      <button type="submit" disabled={busy}>{t("pages.planning.add")}</button>
    </form>
  {/if}
  <!-- Keyed by plan: a lever typed for one plan is never offered to the next (WPM-T881). -->
  {#key plan.pid}
    <ScenarioVersionsPanel
      planPid={plan.pid}
      planName={plan.name}
      planStatus={plan.status}
      bind:picked={comparePicks}
      onCopied={(newPid) => {
        selectPlan(newPid);
        void loadAll();
      }}
      onAdopted={() => {
        void loadAll();
      }}
    />
  {/key}
{/if}

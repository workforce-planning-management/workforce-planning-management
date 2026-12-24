<!--
  AI-driven change (`/change`): an automation or AI initiative, the roles it
  displaces, reshapes, or creates, the skills whose demand it moves, and how
  ready the affected workforce is. It tracks roles and skills, never people —
  readiness is aggregate and no individual is named.
-->
<script lang="ts">
  import ServiceNote from "#lib/components/ServiceNote.svelte";
  import { guardedLoad } from "#lib/loader.svelte.js";
  import { errorText } from "#lib/write.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import {
    CHANGE_IMPACTS,
    CHANGE_KINDS,
    CHANGE_STATUSES_NEXT,
    CHANGE_TIMEFRAMES,
    changeReadiness,
    createChangeInitiative,
    getChangeInitiative,
    listChangeInitiatives,
    listRoleProfiles,
    listSkills,
    setChangeStatus,
    setRoleImpact,
    setSkillShift,
  } from "#lib/api/wpm.js";
  import { percentWithWorkings } from "#lib/format.js";
  import LilyKanban from "#lib/components/LilyKanban.svelte";
  import { t, tf, tv } from "#lib/i18n.svelte.js";
  import DataTable from "#lib/components/DataTable.svelte";
  import type {
    DataGridColumn,
    DataGridRow,
  } from "@lilydesignsystem/svelte-data-grid";

  type Initiatives = Awaited<ReturnType<typeof listChangeInitiatives>>;
  type Initiative = Awaited<ReturnType<typeof getChangeInitiative>>;
  type Readiness = Awaited<ReturnType<typeof changeReadiness>>;

  let initiatives = $state<Initiatives>([]);
  let selected = $state("");
  let initiative = $state<Initiative | null>(null);
  let readiness = $state<Readiness | null>(null);
  let roles = $state<Awaited<ReturnType<typeof listRoleProfiles>>>([]);
  let skills = $state<Awaited<ReturnType<typeof listSkills>>>([]);
  let error = $state<string | null>(null);

  let newName = $state("");
  let newKind = $state<string>("ai_assistance");
  let impactRole = $state("");
  let impact = $state<string>("reshaped");
  let timeframe = $state<string>("within_1y");
  let shiftSkill = $state("");
  let direction = $state<string>("rising");

  const COLUMNS = $derived(["draft", "active", "completed", "cancelled"].map((id) => ({ id, title: tv(id) })));
  const cards = $derived(
    initiatives.map((i) => ({
      id: i.pid,
      columnId: i.status,
      title: tf("pages.change.card_title", { name: i.name, roles: i.roles_affected, skills: i.skills_shifting }),
    })),
  );

  const roleColumns = $derived<DataGridColumn[]>([
    { id: "job_title", header: t("pages.change.role"), sortable: true, rowHeader: true },
    { id: "impact", header: t("pages.change.impact"), sortable: true, accessor: (r) => tv(String(r.impact)) },
    { id: "timeframe", header: t("pages.change.when"), sortable: true, accessor: (r) => tv(String(r.timeframe)) },
    { id: "employed_workers", header: t("pages.change.employed"), sortable: true, align: "end" },
    {
      id: "reskill_plan_coverage",
      header: t("pages.change.reskill_plans"),
      accessor: (r) => percentWithWorkings(r.reskill_plan_coverage as never),
    },
  ]);
  const skillColumns = $derived<DataGridColumn[]>([
    { id: "skill", header: t("pages.change.rising_skill"), sortable: true, rowHeader: true },
    { id: "meeting", header: tf("pages.change.meeting", { bar: readiness?.bar ?? "" }), sortable: true, align: "end" },
    { id: "below", header: t("pages.change.below"), sortable: true, align: "end" },
    { id: "undeclared", header: t("pages.change.undeclared"), sortable: true, align: "end" },
  ]);

  /** A card move is a lifecycle transition; the service refuses illegal ones
   * (422) and the reload puts the card back where the truth says it is. */
  async function moveInitiative(pid: string, to: string) {
    const from = initiatives.find((i) => i.pid === pid)?.status;
    if (from === to) return;
    selected = pid;
    await run(() => setChangeStatus(pid, to));
  }

  const message = (cause: unknown) =>
    errorText(cause);

  const readDetail = guardedLoad(
    () => Promise.all([getChangeInitiative(selected), changeReadiness(selected)]),
    (answer) => {
      [initiative, readiness] = answer;
    },
    (cause) => {
      error = message(cause);
    },
  );
  async function loadDetail() {
    initiative = null;
    readiness = null;
    if (!selected) return;
    await readDetail();
  }

  /** Until then, and when they could not be read, nothing is said about there being none. */
  let initiativesRead = $state(false);
  const readInitiatives = guardedLoad(
    () => listChangeInitiatives(),
    (found) => {
      initiatives = found;
      initiativesRead = true;
      if (!selected && found.length > 0) selected = found[0]?.pid ?? "";
    },
    (cause) => {
      error = message(cause);
    },
  );
  async function loadAll() {
    await readInitiatives();
    await loadDetail();
  }

  $effect(() => {
    void (async () => {
      try {
        [roles, skills] = await Promise.all([listRoleProfiles(), listSkills()]);
      } catch (cause) {
        error = message(cause);
      }
      await loadAll();
    })();
  });

  async function run(action: () => Promise<unknown>) {
    error = null;
    try {
      await action();
      await loadAll();
    } catch (cause) {
      error = message(cause);
    }
  }
</script>

<svelte:head><title>{tf("pages.change.page_title", { change: t("nav.change") })}</title></svelte:head>

<h1>{t("nav.change")}</h1>
{#if error}<ErrorNote testid="error" message={error} />{/if}
<p class="muted">
  {t("pages.change.track_an_automation_or_ai")}
</p>

<LilyKanban
  label={t("pages.change.change_initiatives_by_status")}
  columns={COLUMNS}
  {cards}
  onMove={(pid, to) => void moveInitiative(pid, to)}
/>

<p>
  <label>
    {t("pages.change.initiative")}
    <select
      data-testid="change-select"
      bind:value={selected}
      onchange={() => void loadDetail()}
    >
      {#each initiatives as i (i.pid)}
        <option value={i.pid}>{i.name} ({tv(i.status)})</option>
      {:else}
        <option value="">{initiativesRead ? t("pages.change.none_yet") : ""}</option>
      {/each}
    </select>
  </label>
</p>
<form
  onsubmit={(event) => {
    event.preventDefault();
    void run(async () => {
      const created = await createChangeInitiative({ name: newName, kind: newKind });
      newName = "";
      selected = created.pid;
    });
  }}
>
  <label>{t("pages.change.new_initiative")} <input data-testid="change-new-name" bind:value={newName} required /></label>
  <label>
    {t("pages.change.kind")}
    <select bind:value={newKind}>{#each CHANGE_KINDS as k (k)}<option value={k}>{tv(k)}</option>{/each}</select>
  </label>
  <button type="submit" data-testid="change-create">{t("pages.change.create")}</button>
</form>

{#if initiative}
  <h2>{initiative.name} <span class="chip">{tv(initiative.status)}</span></h2>
  {#each CHANGE_STATUSES_NEXT[initiative.status] ?? [] as next (next)}
    <button type="button" onclick={() => void run(() => setChangeStatus(initiative!.pid, next))}>
      {tf("pages.change.mark", { next: tv(next) })}
    </button>
  {/each}

  {#if readiness}
    <ServiceNote text={readiness.derivation} />
    <p data-testid="change-summary">
      {tf("pages.change.affected_workers_with_an_active", { affected_workers: readiness.affected_workers, reskill_plan_coverage: percentWithWorkings(readiness.reskill_plan_coverage) })}
    </p>
    <h3>{t("pages.change.roles")}</h3>
    {#if readiness.roles.length === 0}
      <p class="muted" data-testid="change-roles">{t("pages.change.no_roles_recorded_yet")}</p>
    {:else}
      <DataTable
        testid="change-roles"
        label={t("pages.change.roles")}
        columns={roleColumns}
        rows={readiness.roles as unknown as DataGridRow[]}
        rowId={(row) => String(row.job_title) + String(row.impact)}
      />
    {/if}
    <h3>{t("pages.change.skills")}</h3>
    {#if readiness.rising_skills.length === 0}
      <p class="muted" data-testid="change-skills">{t("pages.change.no_rising_skills_recorded")}</p>
    {:else}
      <DataTable
        testid="change-skills"
        label={t("pages.change.skills")}
        columns={skillColumns}
        rows={readiness.rising_skills as unknown as DataGridRow[]}
        rowId={(row) => String(row.skill)}
      />
    {/if}
    {#if readiness.declining_skills.length > 0}
      <p class="muted">{tf("pages.change.declining", { declining_skills: readiness.declining_skills.join(", ") })}</p>
    {/if}
  {/if}

  {#if initiative.status !== "completed" && initiative.status !== "cancelled"}
    <h3>{t("pages.change.record_a_role_impact")}</h3>
    <form
      onsubmit={(event) => {
        event.preventDefault();
        void run(() => setRoleImpact(initiative!.pid, { role_profile_pid: impactRole, impact, timeframe }));
      }}
    >
      <label>
        {t("pages.change.role")}
        <select bind:value={impactRole} required>
          <option value="" disabled>{t("pages.change.choose")}</option>
          {#each roles as r (r.pid)}<option value={r.pid}>{r.job_title}</option>{/each}
        </select>
      </label>
      <label>
        {t("pages.change.impact")}
        <select bind:value={impact}>{#each CHANGE_IMPACTS as i (i)}<option value={i}>{tv(i)}</option>{/each}</select>
      </label>
      <label>
        {t("pages.change.when")}
        <select bind:value={timeframe}>{#each CHANGE_TIMEFRAMES as f (f)}<option value={f}>{tv(f)}</option>{/each}</select>
      </label>
      <button type="submit">{t("pages.change.add")}</button>
    </form>
    <h3>{t("pages.change.record_a_skill_shift")}</h3>
    <form
      onsubmit={(event) => {
        event.preventDefault();
        void run(() => setSkillShift(initiative!.pid, { skill_pid: shiftSkill, direction }));
      }}
    >
      <label>
        {t("pages.change.skill")}
        <select bind:value={shiftSkill} required>
          <option value="" disabled>{t("pages.change.choose")}</option>
          {#each skills as s (s.pid)}<option value={s.pid}>{s.name}</option>{/each}
        </select>
      </label>
      <label>
        {t("pages.change.direction")}
        <select bind:value={direction}><option value="rising">{t("pages.change.rising")}</option><option value="declining">{t("pages.change.declining_2")}</option></select>
      </label>
      <button type="submit">{t("pages.change.add")}</button>
    </form>
  {/if}
{/if}

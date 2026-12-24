<!--
  One goal (WPM-R224): its status, its measures with their own start, current and target and nothing worked out from them, its
  check-ins, and what the reader may do next. An unknown value shows a dash, never a zero, and nothing here is a score.
-->
<script lang="ts">
  import { formatDate, formatDateRange, formatNumber } from "#lib/locale-format.js";
  import { conflicted, errorText } from "#lib/write.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import GoalCourses from "#lib/components/GoalCourses.svelte";
  import GoalForm from "#lib/components/GoalForm.svelte";
  import { agreeGoal, checkInGoal, editGoal, moveGoal, type GoalBody, type GoalView } from "#lib/api/wpm.js";
  import { t, tf, tv } from "#lib/i18n.svelte.js";

  let {
    view,
    party,
    onchange,
  }: { view: GoalView; party: "worker" | "manager"; onchange: () => void | Promise<void> } = $props();

  const NEXT: Record<string, string[]> = {
    proposed: ["withdrawn"],
    agreed: ["in_progress", "achieved", "partly_achieved", "not_achieved", "withdrawn"],
    in_progress: ["achieved", "partly_achieved", "not_achieved", "withdrawn"],
  };

  const goal = $derived(view.goal);
  const evidence = $derived(view.skill_evidence ?? null);
  const moves = $derived(NEXT[goal.status] ?? []);
  const open = $derived(goal.status === "agreed" || goal.status === "in_progress");
  const live = $derived(goal.status === "proposed" || open);
  const canAgree = $derived(goal.status === "proposed" && goal.proposed_by !== party);

  let error = $state<string | null>(null);
  let to = $state("");
  let standing = $state("on_track");
  let note = $state("");
  let measure = $state("");
  let current = $state<number | null>(null);
  let reached = $state("");
  let changing = $state(false);
  let browsing = $state(false);

  const shown = (value: number | null) => formatNumber(value);
  /** The measure the check-in updates: a number is given for one kind, done or not for the other (WPM-T822). */
  const chosen = $derived(view.measures.find((row) => row.pid === measure) ?? null);

  async function run(action: () => Promise<unknown>) {
    error = null;
    try {
      await action();
      await onchange();
    } catch (cause) {
      error = errorText(cause);
    }
  }

  async function change(body: GoalBody, revision: string) {
    await editGoal(goal.pid, { ...body, revision });
    changing = false;
    await onchange();
  }

  /** Agree the words on show, and no others: when they changed, show the new ones and ask again (WPM-T777). */
  async function agree() {
    const { revision } = view;
    error = null;
    try {
      await agreeGoal(goal.pid, revision);
      await onchange();
    } catch (cause) {
      const said = errorText(cause);
      if (conflicted(cause)) await onchange();
      error = view.revision === revision ? said : t("goals.changedAgree");
    }
  }

  function checkIn(event: SubmitEvent) {
    event.preventDefault();
    void run(async () => {
      await checkInGoal(goal.pid, {
        status: standing,
        ...(note.trim() ? { note: note.trim() } : {}),
        ...(chosen?.kind === "number" && current !== null ? { measure_pid: chosen.pid, current_value: current } : {}),
        ...(chosen?.kind === "milestone" && reached ? { measure_pid: chosen.pid, done: reached === "yes" } : {}),
      });
      note = measure = reached = "";
      current = null;
    });
  }
</script>

<article class="panel" data-testid="goal">
  <h3>{goal.title}</h3>
  <p class="muted">
    <span data-testid="goal-status">{tv(goal.status)}</span>
    · {formatDateRange(goal.period_start, goal.period_end)}
  </p>
  {#if goal.description}<p>{goal.description}</p>{/if}
  {#if view.skill_name}<p class="muted" data-testid="goal-skill">{t("goals.buildsSkill")}: {view.skill_name}</p>{/if}
  {#if evidence}
    <p class="muted" data-testid="goal-evidence" data-state={evidence.state}>
      {#if evidence.state === "undeclared"}
        {tf("goals.evidenceUndeclared", { target: evidence.target })}
      {:else}
        {tf(evidence.state === "reached" ? "goals.evidenceReached" : "goals.evidenceShort", {
          declared: evidence.declared ?? "—",
          target: evidence.target,
        })}
      {/if}
    </p>
    {#if goal.status === "achieved" && evidence.state === "short"}
      <p class="muted" data-testid="goal-evidence-differs">{t("goals.evidenceDiffers")}</p>
    {/if}
  {/if}
  {#if goal.skill_pid && live}
    <details bind:open={browsing} data-testid="goal-courses">
      <summary>{t("training.courses")}</summary>
      {#if browsing}<GoalCourses skillPid={goal.skill_pid} workerPid={goal.worker_pid} own={party === "worker"} />{/if}
    </details>
  {/if}
  {#if view.plan_step}<p class="muted" data-testid="goal-plan-step">{t("goals.planStep")}: {view.plan_step}</p>{/if}
  {#if goal.aligns_to}<p class="muted" data-testid="goal-aligns">{t("goals.alignsTo")}: {goal.aligns_to}</p>{/if}
  {#if error}<ErrorNote testid="goal-error" message={error} />{/if}

  {#if view.measures.length > 0}
    <h4>{t("goals.measures")}</h4>
    <ul>
      {#each view.measures as row (row.pid)}
        <li data-testid="goal-measure">
          {row.name}:
          {#if row.kind === "milestone"}
            {row.done === null ? "—" : row.done ? t("goals.done") : t("goals.notDone")}
          {:else}
            {t("goals.start")}
            {shown(row.start_value)} · {t("goals.current")}
            {shown(row.current_value)} · {t("goals.target")}
            {shown(row.target_value)}
            {#if row.unit}<span class="muted">{row.unit}</span>{/if}
          {/if}
        </li>
      {/each}
    </ul>
  {/if}

  {#if canAgree}
    <button type="button" data-testid="goal-agree" onclick={() => void agree()}>
      {t("goals.agree")}
    </button>
  {:else if goal.status === "proposed"}
    <p class="muted" data-testid="goal-waiting">{t("goals.waiting")}</p>
  {/if}

  {#if goal.status === "proposed"}
    <details bind:open={changing} data-testid="goal-change">
      <summary>{t("goals.change")}</summary>
      {#if canAgree}<p class="muted">{t("goals.changeHint")}</p>{/if}
      {#if changing}
        <GoalForm workerPid={goal.worker_pid} initial={view} submitLabel={t("goals.saveChange")} submit={change} reread={onchange} />
      {/if}
    </details>
  {/if}

  {#if moves.length > 0}
    <form
      onsubmit={(event) => {
        event.preventDefault();
        void run(() => moveGoal(goal.pid, to));
      }}
    >
      <label>
        {t("goals.moveTo")}
        <select bind:value={to} required data-testid="goal-move-to">
          <option value="" disabled></option>
          {#each moves as next (next)}<option value={next}>{tv(next)}</option>{/each}
        </select>
      </label>
      <button type="submit" data-testid="goal-move">{t("goals.move")}</button>
    </form>
  {/if}

  {#if open}
    <form onsubmit={checkIn}>
      <label>
        {t("goals.checkIn")}
        <select bind:value={standing} data-testid="checkin-status">
          <option value="on_track">{tv("on_track")}</option>
          <option value="at_risk">{tv("at_risk")}</option>
          <option value="off_track">{tv("off_track")}</option>
        </select>
      </label>
      <label>{t("goals.note")} <input bind:value={note} maxlength="2000" data-testid="checkin-note" /></label>
      {#if view.measures.length > 0}
        <label>
          {t("goals.measures")}
          <select bind:value={measure} data-testid="checkin-measure">
            <option value=""></option>
            {#each view.measures as row (row.pid)}
              <option value={row.pid}>{row.name}</option>
            {/each}
          </select>
        </label>
        {#if chosen?.kind === "number"}
          <label>{t("goals.current")} <input type="number" bind:value={current} required data-testid="checkin-value" /></label>
        {:else if chosen}
          <label>
            {t("goals.current")}
            <select bind:value={reached} required data-testid="checkin-done">
              <option value=""></option>
              <option value="yes">{t("goals.done")}</option>
              <option value="no">{t("goals.notDone")}</option>
            </select>
          </label>
        {/if}
      {/if}
      <button type="submit" data-testid="checkin-add">{t("goals.addCheckIn")}</button>
    </form>
  {/if}

  {#if view.check_ins.length > 0}
    <h4>{t("goals.checkIns")}</h4>
    <ul>
      {#each view.check_ins as row (row.pid)}
        <li data-testid="goal-check-in">
          {formatDate(row.checked_on)}: {tv(row.status)}
          {#if row.note}<span class="muted">· {row.note}</span>{/if}
        </li>
      {/each}
    </ul>
  {/if}
</article>

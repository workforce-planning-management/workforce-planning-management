<!--
  One personal development review (WPM-R172): its latest version, its objectives and its two signatures. The reviewer and the person
  write it until either signs; the first signature freezes the content and the objectives, which are the person's goals in the
  period (WPM-R225). Whether a wellbeing conversation was offered is a yes or no, and nothing here holds what was said. A correction
  is a new version, with the signed one kept.
-->
<script lang="ts">
  import { page } from "$app/state";
  import { guardedLoad } from "#lib/loader.svelte.js";
  import { conflicted, errorText } from "#lib/write.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import GoalCard from "#lib/components/GoalCard.svelte";
  import GoalForm from "#lib/components/GoalForm.svelte";
  import PadrVersionView from "#lib/components/PadrVersionView.svelte";
  import {
    commentOnPadr,
    correctPadr,
    editPadr,
    getPadr,
    listDevelopmentPlans,
    listSkills,
    proposeGoalFor,
    proposeMyGoal,
    signPadr,
    type GoalBody,
    type PadrNeed,
    type PadrView,
  } from "#lib/api/wpm.js";
  import { formatDate } from "#lib/locale-format.js";
  import { myRecords, recordHref } from "#lib/my-records.js";
  import { l, t, tf } from "#lib/i18n.svelte.js";

  const pid = $derived(page.params.pid ?? "");

  let view = $state<PadrView | null>(null);
  let steps = $state<Array<{ pid: string; label: string }>>([]);
  let error = $state<string | null>(null);
  let readError = $state<string | null>(null);
  let pending = $state(false);
  const blocked = $derived(pending || readError !== null);
  let periodStart = $state("");
  let periodEnd = $state("");
  let summary = $state("");
  let wellbeing = $state<"" | "yes" | "no">("");
  let needs = $state<PadrNeed[]>([]);
  let comment = $state("");
  // What the fields held when they were last filled from the review, and the reading that filled them: a reload replaces only
  // fields nobody has typed in, so an objective added or a goal agreed below never loses text (WPM-T777).
  let filled = $state("");
  let filledFrom = $state("");
  let filledComment = $state("");
  let draftPeriod = $state<string | null>(null);
  const objectiveChanged = $derived(draftPeriod !== null);
  let objectiveReset = $state(0);
  let shown = "";

  const draft = $derived({
    period_start: periodStart,
    period_end: periodEnd,
    ...(summary.trim() ? { values_summary: summary.trim() } : {}),
    wellbeing_offered: wellbeing === "" ? null : wellbeing === "yes",
    development_needs: needs
      .filter((row) => row.need.trim())
      .map((row) => ({ need: row.need.trim(), plan_item_pid: row.plan_item_pid || null })),
  });
  const typed = $derived(JSON.stringify(draft));
  const commentChanged = $derived(view?.role === "reviewee" && comment !== filledComment);
  const unsaved = $derived(view !== null && typed !== filled);
  const hasDraft = $derived(unsaved || commentChanged || objectiveChanged);
  // The other person changed the review after this text was begun.
  const moved = $derived(unsaved && view !== null && view.revision !== filledFrom);

  const latest = $derived(view?.versions.at(-1) ?? null);
  // Follow the version's period only while the proposal is untouched.
  const objectiveFrom = $derived(latest?.version.period_start ?? "");
  const objectiveTo = $derived(latest?.version.period_end ?? "");
  const objectivePeriod = $derived(draftPeriod ?? `${objectiveFrom}/${objectiveTo}`);
  function markObjective(changed: boolean) {
    draftPeriod = changed ? objectivePeriod : null;
  }
  const earlier = $derived((view?.versions.slice(0, -1) ?? []).toReversed());
  const writes = $derived(view?.role === "reviewer" || view?.role === "reviewee");
  const editable = $derived(writes && latest !== null && !latest.frozen);
  const mySignature = $derived(
    view?.role === "reviewer"
      ? latest?.version.reviewer_signed_on
      : view?.role === "reviewee"
        ? latest?.version.reviewee_signed_on
        : null,
  );
  const stepLabels = $derived(new Map(steps.map((step) => [step.pid, step.label])));

  function fill(found: PadrView) {
    const version = found.versions.at(-1)?.version;
    if (!version) return;
    periodStart = version.period_start;
    periodEnd = version.period_end;
    summary = version.values_summary ?? "";
    wellbeing = version.wellbeing_offered === null ? "" : version.wellbeing_offered ? "yes" : "no";
    needs = version.development_needs.map((row) => ({ ...row }));
    filled = typed;
    filledFrom = found.revision;
  }

  const load = guardedLoad(
    async () => {
      const found = await getPadr(pid);
      const [catalogue, plans] = await Promise.all([listSkills(), listDevelopmentPlans(found.worker_pid)]);
      return { found, catalogue, plans };
    },
    ({ found, catalogue, plans }) => {
      readError = null;
      const another = shown !== found.pid;
      if (another || !unsaved) fill(found);
      const written = found.versions.at(-1)?.version.reviewee_comment ?? "";
      if (another || comment === filledComment) comment = written;
      filledComment = written;
      shown = found.pid;
      view = found;
      const named = new Map(catalogue.map((skill) => [skill.pid, skill.name]));
      steps = plans.plans.flatMap((plan) =>
        plan.items.map((item) => ({ pid: item.pid, label: named.get(item.skill_pid) ?? t("common.unknown") })),
      );
    },
    (cause) => {
      readError = errorText(cause);
    },
  );

  $effect(() => {
    void pid;
    view = null;
    draftPeriod = null;
    shown = "";
    error = readError = null;
    void load();
  });

  // A successful write does not give us the new signing revision. Keep the
  // controls locked through the read, and let a failed read be retried alone.
  async function run<T>(
    action: () => Promise<T>,
    saved?: (result: T) => void,
    refused?: (cause: unknown) => Promise<void>,
  ) {
    if (blocked || !view) return;
    const target = pid;
    pending = true;
    error = null;
    try {
      const result = await action();
      if (target !== pid) return;
      saved?.(result);
      await load();
    } catch (cause) {
      if (target !== pid) return;
      if (refused) await refused(cause);
      else error = errorText(cause);
    } finally {
      pending = false;
    }
  }

  function save(event: SubmitEvent) {
    event.preventDefault();
    if (!view) return;
    const sent = typed;
    // While moved, the other person's version is on show beside the draft.
    const revision = moved ? view.revision : filledFrom;
    void run(
      () => editPadr(pid, { ...draft, revision }),
      (saved) => {
        filled = sent;
        filledFrom = saved.revision;
      },
      async (cause) => {
        await load();
        if (editable && !moved) error = errorText(cause);
      },
    );
  }

  /** Sign what is on show, and nothing else: when it changed, show it again and ask again. */
  function sign() {
    if (!view || hasDraft) return;
    const read = view.sign_revision;
    void run(
      () => signPadr(pid, read),
      undefined,
      async (cause) => {
        if (conflicted(cause)) await load();
        error = view?.sign_revision === read ? errorText(cause) : t("padr.changedSign");
      },
    );
  }

  function saveComment(event: SubmitEvent) {
    event.preventDefault();
    const sent = comment;
    void run(() => commentOnPadr(pid, sent), () => { filledComment = sent; });
  }

  async function addObjective(body: GoalBody) {
    if (view?.role === "reviewee") await proposeMyGoal(view.worker_pid, body);
    else if (view) await proposeGoalFor(view.worker_pid, body);
    await load();
  }
</script>

<svelte:head><title>{t("titles.padr")}</title></svelte:head>

<p><a href={l(recordHref("/me/padr", myRecords(page.data), view?.worker_pid ?? ""))}>{t("padr.back")}</a></p>
<h1>{t("padr.title")}{#if view}: {view.display_name}{/if}</h1>

{#if readError}
  <ErrorNote testid="padr-read-error" prefixed message={readError} />
  <button type="button" data-testid="padr-retry" disabled={pending} onclick={load}>{t("common.retry")}</button>
{:else if error}
  <ErrorNote testid="error" prefixed message={error} />
{/if}

{#if !view || !latest}
  {#if !readError && !error}<p>{t("common.loading")}</p>{/if}
{:else}
  <p class="muted" data-testid="padr-version">{tf("padr.version", { version: latest.version.version })}</p>
  {#if view.completed_on}
    <p data-testid="padr-completed">{t("padr.completedOn")}: {formatDate(view.completed_on)}</p>
  {/if}

  {#snippet dropMine()}
    {#if !blocked}<button type="button" data-testid="padr-drop" onclick={() => view && fill(view)}>{t("padr.dropMine")}</button>{/if}
  {/snippet}

  {#if editable && moved && !blocked}
    <div class="moved" data-testid="padr-moved">
      <p role="alert">{t("padr.changedEdit")}</p>
      <h2>{t("padr.nowSays")}</h2>
      <PadrVersionView version={latest} {stepLabels} liveObjectives={[]} onchange={load} contentOnly />
      {@render dropMine()}
    </div>
  {:else if writes && !editable && unsaved}
    <div class="panel" data-testid="padr-kept">
      <p role="alert">{t("padr.signedMeanwhile")}</p>
      <p class="kept">{summary}</p>
      <ul>{#each draft.development_needs as row, index (index)}<li>{row.need}</li>{/each}</ul>
      {@render dropMine()}
    </div>
  {/if}

  {#if editable}
    <form class="panel" onsubmit={(event) => void save(event)} data-testid="padr-form">
      <label>{t("padr.periodStart")} <input type="date" bind:value={periodStart} required /></label>
      <label>{t("padr.periodEnd")} <input type="date" bind:value={periodEnd} required /></label>
      <label>
        {t("padr.values")}
        <textarea bind:value={summary} maxlength="2000" rows="4" data-testid="padr-values"></textarea>
      </label>
      <label>
        {t("padr.wellbeing")}
        <select bind:value={wellbeing} data-testid="padr-wellbeing">
          <option value=""></option>
          <option value="yes">{t("padr.yes")}</option>
          <option value="no">{t("padr.no")}</option>
        </select>
      </label>
      <p class="muted">{t("padr.wellbeingHint")}</p>
      <h2>{t("padr.needs")}</h2>
      {#each needs as row, index (index)}
        <div data-testid="padr-need">
          <label>{t("padr.need")} <input bind:value={row.need} maxlength="500" data-testid="padr-need-text" /></label>
          <label>
            {t("goals.planStep")}
            <select bind:value={row.plan_item_pid}>
              <option value={null}></option>
              {#each steps as step (step.pid)}<option value={step.pid}>{step.label}</option>{/each}
            </select>
          </label>
          <button type="button" onclick={() => needs.splice(index, 1)}>{t("common.remove")}</button>
        </div>
      {/each}
      <button type="button" data-testid="padr-add-need" onclick={() => needs.push({ need: "", plan_item_pid: null })}>
        {t("padr.addNeed")}
      </button>
      <button type="submit" data-testid="padr-save" disabled={blocked}>{t("common.save")}</button>
    </form>

    <h2>{t("padr.objectives")}</h2>
    <p class="muted">{t("padr.objectivesHint")}</p>
    {#each view.objectives as objective (objective.goal.pid)}
      <GoalCard
        view={objective}
        party={view.role === "reviewee" ? "worker" : "manager"}
        onchange={load}
      />
    {:else}
      <p class="muted" data-testid="padr-no-objectives">{t("padr.noObjectives")}</p>
    {/each}
  {:else}
    <PadrVersionView version={latest} {stepLabels} liveObjectives={view.objectives} onchange={load} />
  {/if}

  {#if editable || objectiveChanged}
    <details class="panel" data-testid="padr-add-objective">
      <summary>{t("padr.addObjective")}</summary>
      {#if !editable}<p role="alert">{t("padr.signedMeanwhile")}</p>{/if}
      {#key `${objectivePeriod}/${objectiveReset}`}
        <GoalForm
          workerPid={view.worker_pid}
          startsOn={objectiveFrom}
          endsOn={objectiveTo}
          submitLabel={t("goals.proposeButton")}
          bind:pending
          bind:dirty={() => objectiveChanged, markObjective}
          disabled={!editable || readError !== null}
          submit={addObjective}
        />
      {/key}
      {#if objectiveChanged && !blocked}
        <button type="button" data-testid="padr-objective-drop" onclick={() => { draftPeriod = null; objectiveReset++; }}>{t("padr.dropMine")}</button>
      {/if}
    </details>
  {/if}

  <section class="panel" data-testid="padr-signatures">
    <h2>{t("padr.signatures")}</h2>
    <p data-testid="padr-reviewer-signed">
      {t("padr.reviewer")}:
      {latest.version.reviewer_signed_on ? formatDate(latest.version.reviewer_signed_on) : t("padr.notSigned")}
    </p>
    <p data-testid="padr-reviewee-signed">
      {t("padr.reviewee")}:
      {latest.version.reviewee_signed_on ? formatDate(latest.version.reviewee_signed_on) : t("padr.notSigned")}
    </p>
    {#if writes && !mySignature}
      <p class="muted">{t("padr.signHint")}</p>
      <button
        type="button"
        data-testid="padr-sign"
        disabled={blocked || hasDraft}
        aria-describedby={hasDraft ? "padr-save-first" : undefined}
        onclick={() => void sign()}>{t("padr.sign")}</button
      >
      {#if hasDraft}
        <p id="padr-save-first" data-testid="padr-save-first">{t("padr.saveFirst")}</p>
        {#if editable && !moved && unsaved}{@render dropMine()}{/if}
      {/if}
    {/if}
  </section>

  {#if view.role === "reviewee"}
    <form class="panel" onsubmit={saveComment}>
      <label>
        {t("padr.comment")}
        <textarea bind:value={comment} maxlength="2000" rows="3" data-testid="padr-comment"></textarea>
      </label>
      <button type="submit" data-testid="padr-comment-save" disabled={blocked}>{t("common.save")}</button>
      {#if commentChanged && !blocked}
        <button type="button" data-testid="padr-comment-drop" onclick={() => (comment = filledComment)}>{t("padr.dropMine")}</button>
      {/if}
    </form>
  {:else if latest.version.reviewee_comment}
    <p data-testid="padr-comment-read">{t("padr.comment")}: {latest.version.reviewee_comment}</p>
  {/if}

  {#if writes && latest.frozen}
    <button type="button" data-testid="padr-correct" disabled={blocked || hasDraft} onclick={() => void run(() => correctPadr(pid))}>{t("padr.correct")}</button>
    <p class="muted">{t("padr.correctHint")}</p>
  {/if}

  {#if earlier.length > 0}
    <h2>{t("padr.earlier")}</h2>
    {#each earlier as version (version.version.pid)}
      <details class="panel" data-testid="padr-earlier">
        <summary>{tf("padr.version", { version: version.version.version })}</summary>
        <PadrVersionView {version} {stepLabels} liveObjectives={[]} onchange={load} />
      </details>
    {/each}
  {/if}
{/if}

<style>
  .moved {
    margin-block-end: 1rem;
  }
  .kept {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  form label {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    margin-bottom: 0.75rem;
    min-width: 0;
    max-width: 100%;
  }
  form input,
  form select,
  form textarea {
    max-width: 100%;
    box-sizing: border-box;
  }
</style>

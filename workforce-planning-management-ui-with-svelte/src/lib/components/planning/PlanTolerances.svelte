<!--
  Tolerances on a plan (WPM-R140): the largest deviation the plan may have, per dimension, shown as a colour, a
  shape and a word so it never rests on colour alone, with an unknown shown as unknown. A breach is escalated and
  the decision recorded. Every change goes through `run`, which refreshes tolerances and escalation history.
-->
<script lang="ts">
  import TableScroll from "#lib/components/planning/TableScroll.svelte";
  import ServiceNote from "#lib/components/ServiceNote.svelte";
  import { sure } from "#lib/write.js";
  import { untrack } from "svelte";
  import { formatDateRange, formatNumber } from "#lib/locale-format.js";
  import {
    decideEscalation,
    raiseEscalationLevel,
    raisePlanEscalation,
    removePlanTolerance,
    setPlanTolerance,
    type Rag,
  } from "#lib/api/wpm.js";
  import type { planEscalations, planTolerances } from "#lib/api/wpm.js";
  import { t, tf, tv } from "#lib/i18n.svelte.js";
  import { toleranceBody, wholeToInput } from "#lib/withheld.js";

  type Tolerances = Awaited<ReturnType<typeof planTolerances>>;
  type Escalations = Awaited<ReturnType<typeof planEscalations>>;

  let {
    planPid,
    planName,
    busy,
    tolerances,
    escalations,
    editable,
    run,
  }: {
    planPid: string;
    planName: string;
    busy: boolean;
    tolerances: Tolerances | null;
    escalations: Escalations;
    /** An archived plan cannot be changed. */
    editable: boolean;
    /** Do a write, then read the plan again; a failure is the page's to show, and answers `false`. */
    run: (action: () => Promise<unknown>) => Promise<boolean>;
  } = $props();

  /** The dimension whose escalate or decide form is open, and what is typed in it. */
  let escalating = $state<string | null>(null);
  let deciding = $state<string | null>(null);
  let escNote = $state("");
  let decisionPick = $state("accept_deviation");
  let decisionNote = $state("");
  /** What is typed in each tolerance row, by dimension, before it is saved. */
  // A number field hands back a number, or null when it is empty.
  let draft = $state<Record<string, { limit: string | number | null; amber: string | number | null }>>({});

  // The page keys this component by plan. A failed tolerance read hides the table but retains
  // drafts for retry. A successful refresh replaces only untouched or still-as-submitted rows.
  const filled: Record<string, string> = {};
  let saving: { dimension: string; submitted: string } | null = null;

  $effect(() => {
    if (!tolerances) return;
    const { dimensions } = tolerances;
    untrack(() => {
      const next: typeof draft = {};
      for (const d of dimensions) {
        const saved = { limit: wholeToInput(d.limit), amber: wholeToInput(d.amber_percent) };
        const typed = draft[d.dimension];
        const baseline = saving?.dimension === d.dimension ? saving.submitted : filled[d.dimension];
        const keep = typed && JSON.stringify(typed) !== baseline;
        next[d.dimension] = keep ? { ...typed } : saved;
        filled[d.dimension] = JSON.stringify(saved);
      }
      draft = next;
    });
  });

  const RAG_SHAPE: Record<Rag, string> = { green: "●", amber: "▲", red: "■", unknown: "?", not_set: "–" };

  async function saveTolerance(dimension: string) {
    const row = draft[dimension];
    // A blank "amber from" is left out, so the service applies its default: it is never sent as 0 (WPM-T723).
    const body = row ? toleranceBody(row.limit, row.amber) : null;
    if (!body) return;
    saving = { dimension, submitted: JSON.stringify(draft[dimension]) };
    await run(() => setPlanTolerance(planPid, dimension, body));
    saving = null;
  }

  async function escalate(dimension: string) {
    const done = await run(() =>
      raisePlanEscalation(planPid, { dimension, ...(escNote.trim() ? { note: escNote.trim() } : {}) }),
    );
    if (!done) return;
    escalating = null;
    escNote = "";
  }

  function raiseLevel(dimension: string, pid: string) {
    if (sure(t("pages.planning.raise_level"), `${planName} · ${tv(dimension)}`)) {
      void run(() => raiseEscalationLevel(pid));
    }
  }

  async function decide(dimension: string, pid: string) {
    if (!sure(t("pages.planning.decide"), `${planName} · ${tv(dimension)} · ${tv(decisionPick)}`)) return;
    const done = await run(() => decideEscalation(pid, { decision: decisionPick, note: decisionNote }));
    if (!done) return;
    deciding = null;
    decisionNote = "";
  }

  async function dropTolerance(dimension: string) {
    saving = { dimension, submitted: JSON.stringify(draft[dimension]) };
    await run(() => removePlanTolerance(planPid, dimension));
    saving = null;
  }
</script>

{#snippet ragChip(rag: Rag)}
  <span class="chip rag rag-{rag}" data-rag={rag}><span class="shape" aria-hidden="true">{RAG_SHAPE[rag]}</span>{tv(rag === "unknown" ? "rag_unknown" : rag)}</span>
{/snippet}

{#if tolerances}
  <h3>{t("pages.planning.tolerances")} {@render ragChip(tolerances.overall)}</h3>
  <ServiceNote text={tolerances.derivation} testid="tolerance-derivation" />
  {#if tolerances.breaches_without_escalation > 0}
    <p class="warn" data-testid="breaches-without-escalation">
      {tf("pages.planning.breaches_without_escalation", { count: tolerances.breaches_without_escalation })}
    </p>
  {/if}
  <TableScroll label={t("pages.planning.tolerances")}>
  <table class="tolerances" data-testid="plan-tolerances">
    <thead>
      <tr>
        <th>{t("pages.planning.tolerances")}</th>
        <th>{t("pages.planning.deviation_now")}</th>
        <th>{t("pages.planning.tolerance_limit")}</th>
        <th>{t("pages.planning.amber_from")}</th>
        <th>{t("common.status")}</th>
        <th>{t("pages.planning.escalation")}</th>
        <th></th>
      </tr>
    </thead>
    <tbody>
      {#each tolerances.dimensions as d (d.dimension)}
        <tr data-testid="tolerance-{d.dimension}">
          <th scope="row" title={d.basis}>{tv(d.dimension)}</th>
          <td>{#if d.deviation === null}<span class="muted" title={d.reason ?? ""}>{tv("unknown")}</span>{:else}{formatNumber(d.deviation)} {tv(d.unit)}{/if}</td>
          <td>
            {#if draft[d.dimension]}
              <input type="number" readonly={!editable} min="0" step="1" aria-label="{tv(d.dimension)}: {t('pages.planning.tolerance_limit')}" bind:value={draft[d.dimension]!.limit} /> {tv(d.unit)}
            {/if}
          </td>
          <td>
            {#if draft[d.dimension]}
              <input type="number" readonly={!editable} min="1" max="99" step="1" aria-label="{tv(d.dimension)}: {t('pages.planning.amber_from')}" bind:value={draft[d.dimension]!.amber} />
            {/if}
          </td>
          <td>{@render ragChip(d.rag)}</td>
          <td data-testid="escalation-{d.dimension}">
            {#if d.escalation}
              <span class="chip">{t("pages.planning.level")} {d.escalation.level_number}: {tv(d.escalation.level)}</span>
              <span class="muted"
                >{d.escalation.days_open == null
                  ? tv("unknown")
                  : tf("pages.planning.days_open_calendar", { days: d.escalation.days_open })}</span
              >
              {#if d.escalation.level_number < 3}
                <button type="button" disabled={busy} onclick={() => raiseLevel(d.dimension, d.escalation!.pid)}>{t("pages.planning.raise_level")}</button>
              {/if}
              <button type="button" disabled={busy} onclick={() => { if (deciding !== d.escalation!.pid) { deciding = d.escalation!.pid; decisionNote = ""; decisionPick = "accept_deviation"; } }}>{t("pages.planning.decide")}</button>
              {#if deciding === d.escalation.pid}
                <div>
                  <label>{t("pages.planning.decision")}
                    <select disabled={busy} bind:value={decisionPick}>
                      {#each ["accept_deviation", "change_plan", "stop"] as option (option)}<option value={option}>{tv(option)}</option>{/each}
                    </select>
                  </label>
                  <label>{t("pages.planning.decision_note")} <input maxlength="500" disabled={busy} bind:value={decisionNote} /></label>
                  <button type="button" disabled={busy || decisionNote.trim() === ""} onclick={() => void decide(d.dimension, d.escalation!.pid)}>{t("pages.planning.decide")}</button>
                </div>
              {/if}
            {:else if d.set && (d.rag === "amber" || d.rag === "red") && editable}
              <button type="button" disabled={busy} onclick={() => { if (escalating !== d.dimension) { escalating = d.dimension; escNote = ""; } }}>{t("pages.planning.escalate")}</button>
              {#if escalating === d.dimension}
                <div>
                  <label>{t("pages.planning.escalation_note")} <input maxlength="500" disabled={busy} bind:value={escNote} /></label>
                  <button type="button" disabled={busy} onclick={() => void escalate(d.dimension)}>{t("pages.planning.escalate")}</button>
                </div>
              {/if}
            {/if}
          </td>
          <td>
            {#if editable}
              <button type="button" disabled={busy} onclick={() => void saveTolerance(d.dimension)}>{t("pages.planning.set_tolerance")}</button>
              {#if d.set}<button type="button" disabled={busy} onclick={() => void dropTolerance(d.dimension)}>{t("pages.planning.remove")}</button>{/if}
            {/if}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
  </TableScroll>
{/if}

{#if escalations.some((e) => e.status === "decided")}
  <h3>{t("pages.planning.escalation_history")}</h3>
  <ul data-testid="escalation-history">
    {#each escalations.filter((e) => e.status === "decided") as e (e.pid)}
      <li>
        {tv(e.dimension)} · {formatDateRange(e.raised_on, e.decided_on)} · {tv(e.decision)}{#if e.decision_note}{` — ${e.decision_note}`}{/if}
      </li>
    {/each}
  </ul>
{/if}


<style>
  .tolerances th:first-child {
    white-space: nowrap;
  }
  .tolerances td button {
    margin-block: 0.1rem;
  }
</style>

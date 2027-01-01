<!--
  A worker's conversion plan (WPM-R98, WPM-T164): what a person intends for a fixed-term or
  contractor engagement, with who proposed it and who approved it. A plan is a decision someone
  records, never an outcome of length of service. HR reads; the worker's line manager or a
  privileged caller proposes, approves, abandons and carries out (the service refuses anyone else
  and says why). Only "carry out" changes the worker. A caller who may not read plans (a line
  manager who is not HR) gets the proposal form alone, and is told it was sent without seeing the
  plan back. The worker themselves, and a permanent worker with no plan, see nothing.
-->
<script lang="ts">
  import { onDestroy } from "svelte";
  import { formatDate } from "#lib/locale-format.js";
  import { createLoader } from "#lib/loader.svelte.js";
  import { errorText, sure } from "#lib/write.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import {
    CONVERSION_FUNDING_KINDS,
    CONVERSION_INTENTS,
    moveConversionPlan,
    proposeConversionPlan,
    workerConversionPlans,
    type ConversionIntent,
    type ConversionPlan,
  } from "#lib/api/wpm.js";
  import { ApiError } from "#lib/api/client.js";
  import { t, tv } from "#lib/i18n.svelte.js";

  type Move = Parameters<typeof moveConversionPlan>[1];

  let {
    workerPid,
    workerNumber,
    employmentType,
    terminated = false,
    own = false,
    ondecision,
  }: {
    workerPid: string;
    workerNumber: string;
    employmentType: string;
    terminated?: boolean;
    own?: boolean;
    ondecision: (workerPid: string, move: Move) => Promise<void>;
  } = $props();

  let actionError = $state<string | null>(null);
  let pending = $state(false);
  // Do not start another audited read when a response arrives after leaving this record.
  let disposed = false;
  onDestroy(() => { disposed = true; });
  let sent = $state(false);

  let intent = $state<ConversionIntent>("convert");
  let targetOn = $state("");
  let fundingKind = $state("");
  let fundingEndsOn = $state("");
  let reviewOn = $state("");
  let reason = $state("");

  // A manager can propose without seeing HR's record. Neither a failed read nor a
  // missing worker is permission to start a new plan.
  const record = createLoader(async () => {
    try {
      return await workerConversionPlans(workerPid);
    } catch (cause) {
      if (cause instanceof ApiError) {
        if (cause.status === 403) return "proposeOnly" as const;
        if (cause.status === 401 || cause.status === 404) return null;
      }
      throw cause;
    }
  });

  $effect(() => {
    void workerPid;
    void record.load();
  });

  const answer = $derived(record.error || record.loading ? null : record.data);
  const plans = $derived(Array.isArray(answer) ? answer : null);
  const open = $derived(plans?.find((p) => p.status === "proposed" || p.status === "approved"));
  const past = $derived((plans ?? []).filter((p) => p !== open));
  const canPropose = $derived(!own && !open && !terminated && employmentType !== "permanent");
  const shown = $derived(plans !== null && (plans.length > 0 || canPropose));
  const showProposeOnly = $derived(answer === "proposeOnly" && canPropose);

  async function act(run: () => Promise<void>) {
    if (pending || record.loading) return;
    pending = true;
    actionError = null;
    sent = false;
    try {
      await run();
      // A proposal-only response is never used to display a plan or trigger another audited read.
      if (disposed) return;
      if (showProposeOnly) sent = true;
      else await record.load();
    } catch (cause) {
      actionError = errorText(cause);
    } finally {
      pending = false;
    }
  }

  function move(plan: ConversionPlan, verb: Move) {
    const about = [workerNumber, tv(plan.intent), formatDate(plan.target_on)].join(" · ");
    const confirmed = verb === "done"
      ? window.confirm([t("conversion.doneConfirm"), about].join("\n"))
      : sure(verb === "approve" ? t("conversion.approve") : t("conversion.abandon"), about);
    if (!confirmed) return;
    void act(async () => {
      await moveConversionPlan(plan.pid, verb);
      if (!disposed) await ondecision(plan.worker_pid, verb);
    });
  }

  async function propose(event: SubmitEvent) {
    event.preventDefault();
    await act(async () => {
      await proposeConversionPlan(workerPid, {
        intent,
        target_on: targetOn,
        ...(fundingKind ? { post_funding_kind: fundingKind } : {}),
        // Asked only for funding that ends: a date typed before the choice changed is not sent (WPM-T822).
        ...(fundingKind && fundingKind !== "core" && fundingEndsOn ? { post_funding_ends_on: fundingEndsOn } : {}),
        ...(reviewOn ? { review_on: reviewOn } : {}),
        ...(reason.trim() ? { reason: reason.trim() } : {}),
      });
      targetOn = fundingEndsOn = reviewOn = reason = "";
      fundingKind = "";
      intent = "convert";
    });
  }
</script>

{#snippet planView(plan: ConversionPlan)}
  <dl>
    <dt>{t("conversion.intent")}</dt>
    <dd data-testid="conversion-intent">{tv(plan.intent)}</dd>
    <dt>{t("common.status")}</dt>
    <dd data-testid="conversion-status">{tv(plan.status)}</dd>
    <dt>{t("conversion.target")}</dt>
    <dd>{formatDate(plan.target_on)}</dd>
    {#if plan.review_on}
      <dt>{t("conversion.review")}</dt>
      <dd>{formatDate(plan.review_on)}</dd>
    {/if}
    {#if plan.post_funding_kind}
      <dt>{t("conversion.funding")}</dt>
      <dd>
        {tv(plan.post_funding_kind)}{#if plan.post_funding_ends_on}
          · {t("engagement.fundingEnds")}: {formatDate(plan.post_funding_ends_on)}{/if}
      </dd>
    {/if}
    <dt>{t("conversion.proposedBy")}</dt>
    <dd>{plan.proposed_by ?? "—"}</dd>
    {#if plan.approved_by}
      <dt>{t("conversion.approvedBy")}</dt>
      <dd>{plan.approved_by}</dd>
    {/if}
    {#if plan.reason}
      <dt>{t("conversion.reason")}</dt>
      <dd>{plan.reason}</dd>
    {/if}
  </dl>
  {#if plan.flags.length > 0}
    <p data-testid="conversion-flags">
      {#each plan.flags as flag (flag)}
        <span class="chip"><span aria-hidden="true">⚠ </span>{tv(flag)}</span>
      {/each}
    </p>
  {/if}
{/snippet}

{#snippet proposeForm()}
  <form onsubmit={propose} oninput={() => (sent = false)} aria-busy={pending} data-testid="conversion-form">
    <h3>{t("conversion.propose")}</h3>
    <label>
      {t("conversion.intent")}
      <select disabled={pending} data-testid="conversion-intent-input" bind:value={intent}>
        {#each CONVERSION_INTENTS as i (i)}<option value={i}>{tv(i)}</option>{/each}
      </select>
    </label>
    <label>
      {t("conversion.target")}
      <input disabled={pending} data-testid="conversion-target-input" type="date" bind:value={targetOn} required />
    </label>
    <label>
      {t("conversion.funding")}
      <select disabled={pending} data-testid="conversion-funding-input" bind:value={fundingKind}>
        <option value="">—</option>
        {#each CONVERSION_FUNDING_KINDS as k (k)}<option value={k}>{tv(k)}</option>{/each}
      </select>
    </label>
    {#if fundingKind && fundingKind !== "core"}
      <label>
        {t("engagement.fundingEnds")}
        <input disabled={pending} type="date" bind:value={fundingEndsOn} />
      </label>
    {/if}
    <label>
      {t("conversion.review")}
      <input disabled={pending} type="date" bind:value={reviewOn} />
    </label>
    <label>
      {t("conversion.reasonInput")}
      <textarea disabled={pending} maxlength="500" rows="3" bind:value={reason}></textarea>
    </label>
    <button disabled={pending} type="submit" data-testid="conversion-propose">{t("conversion.propose")}</button>
  </form>
{/snippet}

{#if showProposeOnly}
  <section class="panel" data-testid="conversion-propose-only">
    <h2>{t("conversion.title")}</h2>
    <p class="muted">{t("conversion.proposeOnly")}</p>
    {#if actionError}
      <ErrorNote testid="conversion-action-error" message={actionError} />
    {/if}
    {#if sent}
      <p data-testid="conversion-sent" role="status">{t("conversion.sent")}</p>
    {/if}
    {@render proposeForm()}
  </section>
{:else if record.error}
  <ErrorNote testid="conversion-error" prefixed message={record.error} />
  <button type="button" data-testid="conversion-retry" disabled={record.loading || pending} onclick={record.load}>{t("common.retry")}</button>
{:else if shown && plans}
  <section class="panel" data-testid="conversion">
    <h2>{t("conversion.title")}</h2>
    <p class="muted">{t("conversion.hint")}</p>
    {#if actionError}
      <ErrorNote testid="conversion-action-error" message={actionError} />
    {/if}

    {#if open}
      <div data-testid="conversion-open">
        {@render planView(open)}
        <p>
          {#if open.status === "proposed" && open.intent !== "undecided"}
            <button type="button" disabled={pending} data-testid="conversion-approve" onclick={() => move(open, "approve")}>
              {t("conversion.approve")}
            </button>
          {/if}
          {#if open.status === "approved" && open.intent === "convert" && !terminated}
            <button type="button" disabled={pending} data-testid="conversion-done" onclick={() => move(open, "done")}>
              {t("conversion.done")}
            </button>
          {/if}
          <button type="button" disabled={pending} data-testid="conversion-abandon" onclick={() => move(open, "abandon")}>
            {t("conversion.abandon")}
          </button>
        </p>
      </div>
    {:else}
      <p class="muted" data-testid="conversion-none">{t("conversion.none")}</p>
    {/if}

    {#if canPropose}
      {@render proposeForm()}
    {/if}

    {#if past.length > 0}
      <h3>{t("conversion.history")}</h3>
      <ul data-testid="conversion-history">
        {#each past as plan (plan.pid)}
          <li>
            {tv(plan.intent)} · {tv(plan.status)} · {formatDate(plan.target_on)}{#if plan.settled_on}
              {" "}<span class="muted">· {formatDate(plan.settled_on)}</span>{/if}
          </li>
        {/each}
      </ul>
    {/if}
  </section>
{/if}

<style>
  form label {
    display: block;
    margin-block: 0.5rem;
  }
  form textarea {
    display: block;
    box-sizing: border-box;
    width: 100%;
    max-width: 40rem;
  }
</style>

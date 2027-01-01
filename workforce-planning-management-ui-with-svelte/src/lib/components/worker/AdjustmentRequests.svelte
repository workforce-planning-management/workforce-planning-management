<!--
  Reasonable adjustments (WPM-R33): the worker asks for a change in their own words; whoever decides agrees,
  declines or marks it in place. When the words are withheld from the viewer, only the category and status show.
-->
<script lang="ts">
  import { arrow } from "#lib/locale-format.js";
  import {
    ADJUSTMENT_CATEGORIES,
    createAdjustmentRequest,
    decideAdjustment,
    type AdjustmentRequest,
  } from "#lib/api/wpm.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import { t, tv } from "#lib/i18n.svelte.js";
  import { errorText, sure } from "#lib/write.js";

  let {
    pid,
    mine = false,
    canDecide = false,
    requests,
    error = null,
    onchange,
    onretry,
  }: {
    pid: string;
    /** The signed-in person's own record, written by `/me` (WPM-T783). */
    mine?: boolean;
    /** The caller may write this record, so the buttons that decide a request are shown (WPM-T761). */
    canDecide?: boolean;
    requests: AdjustmentRequest[];
    error?: string | null;
    /** Called after a change that the page should read again. */
    onchange: () => Promise<void>;
    onretry: () => Promise<void>;
  } = $props();

  let adjCategory = $state("quieter_workspace");
  let adjBarrier = $state("");
  let adjImpact = $state("");
  let adjChange = $state("");
  // Agreeing asks for a note in the page. Nothing is sent until Agree is pressed there; Cancel sends nothing (WPM-R326).
  let agreeing = $state<string | null>(null);
  let agreeNote = $state("");

  let pending = $state(false);
  let writeError = $state<string | null>(null);
  let revision = 0;
  // An unrelated reload may have removed the request or changed who can decide it.
  const busy = $derived(pending || (canDecide && requests.some((r) => r.pid === agreeing && r.status === "requested")));

  async function act(action: () => Promise<unknown>) {
    if (pending) return;
    pending = true;
    writeError = null;
    try {
      await action();
      await onchange();
    } catch (cause) {
      writeError = errorText(cause);
    } finally {
      pending = false;
    }
  }

  async function ask() {
    const sent = revision;
    await createAdjustmentRequest(pid, {
      category: adjCategory,
      barrier: adjBarrier.trim(),
      impact: adjImpact.trim(),
      adjustment: adjChange.trim(),
    }, mine);
    if (sent === revision) adjBarrier = adjImpact = adjChange = "";
  }

  function finish(request: AdjustmentRequest, status: "declined" | "in_place") {
    const action = status === "declined" ? t("adj.decline") : t("adj.inPlace");
    if (sure(action, tv(request.category))) void act(() => decideAdjustment(request.pid, status));
  }
</script>

<h2>{t("adj.title")}</h2>
<div class="panel" data-testid="adjustments">
  <p class="muted">{t("adj.hint")}</p>
  {#if writeError}<ErrorNote testid="adjustment-error" message={writeError} />{/if}
  <form
    class="answers"
    oninput={() => revision++}
    onsubmit={(event) => {
      event.preventDefault();
      if (!busy) void act(ask);
    }}
  >
    <label>
      {t("labels.adjustmentCategory")}
      <select bind:value={adjCategory}>
        {#each ADJUSTMENT_CATEGORIES as category (category)}
          <option value={category}>{tv(category)}</option>
        {/each}
      </select>
    </label>
    <label>{t("adj.barrier")} <input bind:value={adjBarrier} /></label>
    <label>{t("adj.impact")} <input bind:value={adjImpact} /></label>
    <label>{t("adj.change")} <input bind:value={adjChange} /></label>
    <button type="submit" disabled={busy || !adjBarrier.trim() || !adjImpact.trim() || !adjChange.trim()}>{t("adj.new")}</button>
  </form>
  {#if error}
    <ErrorNote testid="panel-error-adjustments" prefixed message={error} />
    <button type="button" data-testid="adjustment-retry" disabled={pending} onclick={onretry}>{t("common.retry")}</button>
  {/if}
  <ul>
    {#each requests as request (request.pid)}
      <li>
        <span class="chip">{tv(request.category)}</span>
        <span class="chip">{tv(request.status)}</span>
        {#if !request.words_withheld}
          <br />{request.barrier} {arrow()} {request.adjustment}
          {#if request.decision_note}<br /><span class="muted">{request.decision_note}</span>{/if}
        {/if}
        {#if canDecide && request.status === "requested"}
          {#if agreeing === request.pid}
            <form
              data-testid="adjustment-agree"
              onsubmit={(event) => {
                event.preventDefault();
                void act(async () => {
                  await decideAdjustment(request.pid, "agreed", agreeNote.trim() || undefined);
                  agreeing = null;
                });
              }}
            >
              <label>{t("adj.note")} <input disabled={pending} bind:value={agreeNote} /></label>
              <button type="submit" disabled={pending}>{t("adj.agree")}</button>
              <button type="button" disabled={pending} onclick={() => { agreeing = null; writeError = null; }}>{t("comp.frameworkRolePanel.cancel")}</button>
            </form>
          {:else}
            <button
              disabled={busy}
              onclick={() => {
                agreeNote = "";
                agreeing = request.pid;
              }}
            >{t("adj.agree")}</button>
            <button disabled={busy} onclick={() => finish(request, "declined")}>{t("adj.decline")}</button>
          {/if}
        {:else if canDecide && request.status === "agreed"}
          <button disabled={busy} onclick={() => finish(request, "in_place")}>{t("adj.inPlace")}</button>
        {/if}
      </li>
    {/each}
  </ul>
</div>


<style>
  .answers {
    display: grid;
    gap: 0.75rem;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 17rem), 1fr));
    align-items: end;
  }
  label {
    display: grid;
    gap: 0.25rem;
    min-inline-size: 0;
  }
  input, select {
    min-inline-size: 0;
  }
  button {
    justify-self: start;
  }
  li form {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: 0.5rem;
    margin-block: 0.5rem;
  }
</style>

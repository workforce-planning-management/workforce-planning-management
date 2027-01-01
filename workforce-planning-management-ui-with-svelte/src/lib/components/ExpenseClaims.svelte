<!--
  A worker's own expense claims: start a claim, add items, submit it, and see how
  it was decided. Only the claimant, their manager and HR can see a claim, so the
  panel renders nothing for anyone else (the service refuses the read with 403).
  The person who decides is never the claimant — that is the service's rule, shown
  here only as the absence of Approve.
-->
<script lang="ts">
  import { guardedLoad } from "#lib/loader.svelte.js";
  import { errorText } from "#lib/write.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import { createExpenseClaim, listExpenseClaims, money } from "#lib/api/wpm.js";
  import { ApiError } from "#lib/api/client.js";
  import type { ExpenseClaimSummary } from "#lib/api/types.js";
  import ExpenseClaimView from "#lib/components/ExpenseClaimView.svelte";
  import { t, tp, i18n } from "#lib/i18n.svelte.js";
  import { currencyCode } from "#lib/money.js";

  /** `mine`: the signed-in person's own record, written by `/me` (WPM-T761). */
  let { workerPid, mine = false }: { workerPid: string; mine?: boolean } = $props();

  const ICON: Record<string, string> = {
    draft: "○",
    submitted: "●",
    approved: "✓",
    rejected: "▲",
    reimbursed: "✓",
    cancelled: "—",
  };

  let claims = $state<ExpenseClaimSummary[] | null>(null);
  let pending = $state(false);
  let revision = 0;
  let readError = $state<string | null>(null);
  let allowed = $state(true);
  let error = $state<string | null>(null);
  let open = $state<string | null>(null);
  let title = $state("");
  // No currency is assumed: the person names the one they spent (WPM-T376).
  let currency = $state("");

  const load = guardedLoad(
    () => listExpenseClaims(workerPid),
    (rows) => {
      readError = null;
      claims = rows;
      allowed = true;
    },
    (cause) => {
      claims = null;
      // Not the claimant, their manager or HR: not an error, just not theirs to see.
      if (cause instanceof ApiError && (cause.status === 403 || cause.status === 401)) {
        allowed = false;
      } else {
        readError = errorText(cause);
      }
    },
  );

  $effect(() => {
    void workerPid;
    void load();
  });

  async function start(event: SubmitEvent) {
    event.preventDefault();
    if (pending) return;
    error = null;
    const code = currencyCode(currency);
    if (code === null) {
      error = t("expenses.currencyNeeded");
      return;
    }
    pending = true;
    const sent = revision;
    try {
      const made = await createExpenseClaim(workerPid, { title: title.trim(), currency: code }, mine);
      if (sent === revision) title = "";
      claims = null;
      open = made.pid;
      await load();
    } catch (cause) {
      error = errorText(cause);
    } finally {
      pending = false;
    }
  }
</script>

{#if allowed}
  <section class="panel" data-testid="expense-claims">
    <h2>{t("expenses.title")}</h2>
    <p class="muted">{t("expenses.panelHint")}</p>
    {#if error}<ErrorNote testid="expense-create-error" message={error} />{/if}
    {#if readError}
      <ErrorNote testid="error" message={readError} />
      <button type="button" data-testid="expense-list-retry" disabled={pending} onclick={load}>{t("common.retry")}</button>
    {:else if claims?.length === 0}
      <p class="muted" data-testid="expense-none">{t("expenses.none")}</p>
    {:else if claims}
      <ul data-testid="expense-list">
        {#each claims as c (c.pid)}
          <li>
            <button type="button" class="cx-link" disabled={pending} onclick={() => (open = open === c.pid ? null : c.pid)}>
              {c.title}
            </button>
            — {money(c.total_minor, c.currency, i18n.locale)}
            <span class="chip">{ICON[c.status]} {tp(`expenses.statuses.${c.status}`)}</span>
          </li>
        {/each}
      </ul>
    {/if}
    {#if open}
      <!-- A new view for each claim: one kept from the last claim could show it, and approve this one. -->
      {#key open}
        <ExpenseClaimView claimPid={open} {mine} bind:pending onchange={load} />
      {/key}
    {/if}
    <h3>{t("expenses.newClaim")}</h3>
    <form class="cx-form" onsubmit={start} oninput={() => revision++} data-testid="expense-new">
      <label>
        {t("expenses.claimTitle")}
        <input data-testid="expense-title" bind:value={title} required />
      </label>
      <label>
        {t("expenses.currency")}
        <input data-testid="expense-currency" size="4" maxlength="3" bind:value={currency} />
      </label>
      <button type="submit" data-testid="expense-create" disabled={pending}>{t("expenses.create")}</button>
    </form>
  </section>
{/if}

<style>
  .cx-link {
    background: none;
    border: none;
    padding: 0;
    text-decoration: underline;
    cursor: pointer;
    font: inherit;
    color: inherit;
  }
  .cx-form {
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem 1rem;
    align-items: flex-end;
    margin-top: 0.75rem;
  }
  .cx-form label {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    min-width: 0;
    max-width: 100%;
  }
</style>

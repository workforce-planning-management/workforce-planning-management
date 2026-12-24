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

  let claims = $state<ExpenseClaimSummary[]>([]);
  let allowed = $state(true);
  let error = $state<string | null>(null);
  /** The list has been read: until then, and when it could not be, nothing is said about there being none. */
  let read = $state(false);
  let open = $state<string | null>(null);
  let title = $state("");
  // No currency is assumed: the person names the one they spent (WPM-T376).
  let currency = $state("");

  const message = (cause: unknown) => (errorText(cause));

  const load = guardedLoad(
    () => listExpenseClaims(workerPid),
    (rows) => {
      read = true;
      claims = rows;
      allowed = true;
    },
    (cause) => {
      // Not the claimant, their manager or HR: not an error, just not theirs to see.
      if (cause instanceof ApiError && (cause.status === 403 || cause.status === 401)) {
        allowed = false;
      } else {
        error = message(cause);
      }
    },
  );

  $effect(() => {
    void workerPid;
    void load();
  });

  async function start(event: SubmitEvent) {
    event.preventDefault();
    error = null;
    const code = currencyCode(currency);
    if (code === null) {
      error = t("expenses.currencyNeeded");
      return;
    }
    try {
      const made = await createExpenseClaim(workerPid, { title: title.trim(), currency: code }, mine);
      title = "";
      open = made.pid;
      await load();
    } catch (cause) {
      error = message(cause);
    }
  }
</script>

{#if allowed}
  <section class="panel" data-testid="expense-claims">
    <h2>{t("expenses.title")}</h2>
    <p class="muted">{t("expenses.panelHint")}</p>
    {#if error}<ErrorNote testid="error" message={error} />{/if}
    {#if claims.length === 0}
      {#if read}<p class="muted" data-testid="expense-none">{t("expenses.none")}</p>{/if}
    {:else}
      <ul data-testid="expense-list">
        {#each claims as c (c.pid)}
          <li>
            <button type="button" class="cx-link" onclick={() => (open = open === c.pid ? null : c.pid)}>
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
        <ExpenseClaimView claimPid={open} {mine} onchange={load} />
      {/key}
    {/if}
    <h3>{t("expenses.newClaim")}</h3>
    <form class="cx-form" onsubmit={start} data-testid="expense-new">
      <label>
        {t("expenses.claimTitle")}
        <input data-testid="expense-title" bind:value={title} required />
      </label>
      <label>
        {t("expenses.currency")}
        <input data-testid="expense-currency" size="4" maxlength="3" bind:value={currency} />
      </label>
      <button type="submit" data-testid="expense-create">{t("expenses.create")}</button>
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

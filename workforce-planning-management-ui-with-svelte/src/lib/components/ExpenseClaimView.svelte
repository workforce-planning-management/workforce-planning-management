<!--
  One expense claim in full: its items, and whatever the caller may do with it.
  The actions shown come from the service's `can` flags, never from guessing who the
  caller is — so the claimant never sees Approve on their own claim, and a manager
  never sees Add item. A possible duplicate is flagged (▲), not refused.
-->
<script lang="ts">
  import { formatDate } from "#lib/locale-format.js";
  import { guardedLoad } from "#lib/loader.svelte.js";
  import { errorText, sure } from "#lib/write.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import {
    addExpenseItem,
    getExpenseClaim,
    moveExpenseClaim,
    moveMyExpenseClaim,
    money,
    removeExpenseItem,
  } from "#lib/api/wpm.js";
  import type { ExpenseClaim } from "#lib/api/types.js";
  import { t, tp, i18n } from "#lib/i18n.svelte.js";
  import { toMinor } from "#lib/money.js";
  import DataTable from "#lib/components/DataTable.svelte";
  import type {
    DataGridColumn,
    DataGridRow,
  } from "@lilydesignsystem/svelte-data-grid";

  let {
    claimPid,
    mine = false,
    pending = $bindable(false),
    onchange,
  }: {
    claimPid: string;
    /** The signed-in person's own claim, written by `/me` (WPM-T761). */
    mine?: boolean;
    pending?: boolean;
    onchange?: () => Promise<void>;
  } = $props();

  const move = (verb: "submit" | "withdraw" | "cancel") =>
    mine ? moveMyExpenseClaim(claimPid, verb) : moveExpenseClaim(claimPid, verb);

  const CATEGORIES = [
    "travel",
    "accommodation",
    "meals",
    "equipment",
    "training",
    "subscriptions",
    "other",
  ];
  const ICON: Record<string, string> = {
    draft: "○",
    submitted: "●",
    approved: "✓",
    rejected: "▲",
    reimbursed: "✓",
    cancelled: "—",
  };

  let claim = $state<ExpenseClaim | null>(null);
  let revision = 0;
  let readError = $state<string | null>(null);
  let error = $state<string | null>(null);
  let date = $state("");
  let category = $state("travel");
  let amount = $state("");
  let description = $state("");
  let receipt = $state("");
  let note = $state("");
  let paidOn = $state("");

  type Item = ExpenseClaim["items"][number];
  const item = (row: DataGridRow) => row as unknown as Item;
  const itemColumns = $derived<DataGridColumn[]>([
    { id: "incurred_on", type: "date", header: t("expenses.date"), sortable: true },
    {
      id: "category",
      header: t("expenses.category"),
      sortable: true,
      format: (v) => tp(`expenses.categories.${v}`) ?? String(v),
    },
    {
      id: "amount_minor",
      header: t("expenses.amount"),
      sortable: true,
      align: "end",
      format: (_v, r) => money(item(r).amount_minor, claim?.currency ?? "", i18n.locale),
    },
    { id: "description", header: t("expenses.description"), cell: descriptionCell },
    { id: "remove", header: t("common.actions"), cell: removeCell },
  ]);

  const load = guardedLoad(
    () => getExpenseClaim(claimPid),
    (found) => {
      readError = null;
      claim = found;
    },
    (cause) => {
      claim = null;
      readError = errorText(cause);
    },
  );

  $effect(() => {
    void claimPid;
    void load();
  });

  // Hold the claim and its parent controls until both reads finish. Each read
  // handles its own failure, so retrying it never repeats a completed write.
  async function run(action: () => Promise<unknown>, confirmLabel?: string) {
    if (!claim || pending) return;
    if (confirmLabel && !sure(confirmLabel, claim.title)) return;
    pending = true;
    error = null;
    try {
      await action();
      await Promise.all([load(), onchange?.()]);
    } catch (cause) {
      error = errorText(cause);
    } finally {
      pending = false;
    }
  }

  function addItem(event: SubmitEvent) {
    event.preventDefault();
    if (!claim || pending) return;
    // Read in the page's own number format ("12,50" in German) and the claim's own minor unit.
    const minor = toMinor(amount, claim.currency, i18n.locale);
    if (!date || minor === null || minor <= 0) {
      error = t("expenses.badAmount");
      return;
    }
    const body = {
      incurred_on: date,
      category,
      amount_minor: minor,
      ...(description.trim() && { description: description.trim() }),
      ...(receipt.trim() && { receipt_ref: receipt.trim() }),
    };
    const sent = revision;
    void run(async () => {
      await addExpenseItem(claimPid, body, mine);
      if (revision === sent) {
        amount = "";
        description = "";
        receipt = "";
      }
    });
  }

  function reject() {
    if (!note.trim()) {
      error = t("expenses.rejectNeedsNote");
      return;
    }
    void run(() => moveExpenseClaim(claimPid, "reject", { note: note.trim() }), t("expenses.reject"));
  }
</script>

{#snippet descriptionCell({ row }: { row: DataGridRow })}
  {item(row).description ?? ""}
  {#if item(row).receipt_ref}<span class="muted">({item(row).receipt_ref})</span>{/if}
  {#if item(row).possible_duplicate}
    <span class="chip" data-testid="expense-duplicate">▲ {t("expenses.possibleDuplicate")}</span>
  {/if}
{/snippet}

{#snippet removeCell({ row }: { row: DataGridRow })}
  {#if claim?.can.edit}
    <button type="button" data-testid="expense-remove" disabled={pending} onclick={() => run(() => removeExpenseItem(item(row).pid, mine))}>
      {t("expenses.remove")}
    </button>
  {/if}
{/snippet}

{#if error}<ErrorNote testid="expense-error" message={error} />{/if}
{#if readError}
  <ErrorNote testid="expense-read-error" message={readError} />
  <button type="button" data-testid="expense-detail-retry" disabled={pending} onclick={load}>{t("common.retry")}</button>
{:else if claim}
  <div class="cx-claim" data-testid="expense-claim">
    <p>
      <strong>{claim.title}</strong>
      <span class="chip" data-testid="expense-status">
        {ICON[claim.status]}
        {tp(`expenses.statuses.${claim.status}`)}
      </span>
      · {t("expenses.claimant")}: {claim.worker_name}
    </p>
    {#if claim.description}<p class="muted">{claim.description}</p>{/if}
    {#if claim.decision_note}
      <p data-testid="expense-decision-note">
        {t("expenses.decisionNote")}: {claim.decision_note}
      </p>
    {/if}
    {#if claim.reimbursed_on}
      <p>✓ {t("expenses.reimbursedOn")} {formatDate(claim.reimbursed_on)}</p>
    {/if}

    <DataTable
      testid="expense-items"
      label={t("expenses.itemsHeading")}
      columns={itemColumns}
      rows={claim.items as unknown as DataGridRow[]}
      rowId={(row) => String(row.pid)}
    >
      {#snippet empty()}<span class="muted">{t("expenses.noItems")}</span>{/snippet}
      {#snippet footer()}
        {#if claim}
          <tr>
            <th colspan="2">{t("expenses.total")}</th>
            <td data-testid="expense-total">{money(claim.total_minor, claim.currency, i18n.locale)}</td>
            <td colspan="2"></td>
          </tr>
        {/if}
      {/snippet}
    </DataTable>

    {#if claim.can.edit}
      <form class="cx-form" onsubmit={addItem} oninput={() => revision++} data-testid="expense-item-form">
        <label>{t("expenses.date")}<input type="date" data-testid="expense-date" bind:value={date} /></label>
        <label>
          {t("expenses.category")}
          <select data-testid="expense-category" bind:value={category}>
            {#each CATEGORIES as c (c)}<option value={c}>{tp(`expenses.categories.${c}`)}</option>{/each}
          </select>
        </label>
        <label>
          {t("expenses.amount")}
          <input inputmode="decimal" data-testid="expense-amount" bind:value={amount} />
        </label>
        <label>
          {t("expenses.description")}
          <input data-testid="expense-description" bind:value={description} />
        </label>
        <label>
          {t("expenses.receipt")}
          <input data-testid="expense-receipt" bind:value={receipt} />
        </label>
        <button type="submit" data-testid="expense-add" disabled={pending}>{t("expenses.add")}</button>
      </form>
    {/if}

    <p class="cx-actions">
      {#if claim.can.submit}
        <button data-testid="expense-submit" disabled={pending} onclick={() => run(() => move("submit"))}>
          {t("expenses.submit")}
        </button>
      {/if}
      {#if claim.can.withdraw}
        <button data-testid="expense-withdraw" disabled={pending} onclick={() => run(() => move("withdraw"))}>
          {t("expenses.withdraw")}
        </button>
      {/if}
      {#if claim.can.cancel}
        <button data-testid="expense-cancel" disabled={pending} onclick={() => run(() => move("cancel"), t("expenses.cancel"))}>
          {t("expenses.cancel")}
        </button>
      {/if}
    </p>

    {#if claim.can.decide}
      <div class="cx-form" data-testid="expense-decide">
        <label>
          {t("expenses.note")}
          <input data-testid="expense-note" disabled={pending} bind:value={note} />
        </label>
        <button data-testid="expense-approve" disabled={pending} onclick={() => run(() => moveExpenseClaim(claimPid, "approve", note.trim() ? { note: note.trim() } : {}), t("expenses.approve"))}>
          {t("expenses.approve")}
        </button>
        <button data-testid="expense-reject" disabled={pending} onclick={reject}>{t("expenses.reject")}</button>
      </div>
    {/if}
    {#if claim.can.reimburse}
      <div class="cx-form" data-testid="expense-pay">
        <label>
          {t("expenses.reimbursedOn")}
          <input type="date" data-testid="expense-paid-on" disabled={pending} bind:value={paidOn} />
        </label>
        <button
          data-testid="expense-reimburse" disabled={pending}
          onclick={() => run(() => moveExpenseClaim(claimPid, "reimburse", paidOn ? { reimbursed_on: paidOn } : {}), t("expenses.reimburse"))}
        >
          {t("expenses.reimburse")}
        </button>
      </div>
    {/if}
  </div>
{/if}

<style>
  .cx-claim {
    border-inline-start: 3px solid currentColor;
    padding-inline-start: 0.75rem;
    margin: 0.75rem 0;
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
  .cx-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
</style>

<!--
  Learning spend against budget (WPM-R227): recorded fees per department and currency, never converted. A completion with no
  single fee is counted, not priced, and no other actual is invented.
-->
<script lang="ts">
  import { guardedLoad } from "#lib/loader.svelte.js";
  import { ApiError } from "#lib/api/client.js";
  import { errorText } from "#lib/write.js";
  import { requiredAmount } from "#lib/typed.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import OrgPicker from "#lib/components/OrgPicker.svelte";
  import { offeredOrganizations } from "#lib/offered-organization.svelte.js";
  import { learningBudget, money, setLearningBudget, type LearningBudgetView } from "#lib/api/wpm.js";
  import { t, tf } from "#lib/i18n.svelte.js";

  // Budgets are for HR and payroll; for anyone else the panel is simply not there.
  const organizations = offeredOrganizations();
  const organization = $derived(organizations.current);
  /** Null while the field is empty. */
  let year = $state<number | null>(new Date().getFullYear());
  let view = $state<LearningBudgetView | null>(null);
  let error = $state<string | null>(null);
  let department = $state("");
  let amount = $state("");
  let currency = $state("");

  const load = guardedLoad(
    async () => (organization && Number.isInteger(year) ? await learningBudget(organization, year ?? 0) : null),
    (found) => {
      view = found;
    },
    (cause) => {
      view = null;
      if (cause instanceof ApiError && cause.status === 403) organizations.refuse(organization);
      else error = errorText(cause);
    },
  );

  $effect(() => {
    void organization;
    void year;
    view = null;
    error = null;
    void load();
  });

  async function set(event: SubmitEvent) {
    event.preventDefault();
    error = null;
    if (year === null) return;
    try {
      const budget = requiredAmount(amount, currency, {
        amount: t("economics.amount"),
        currency: t("economics.currency"),
      });
      await setLearningBudget({
        organization_ref: organization,
        department: department.trim(),
        year,
        amount_minor: budget.minor,
        currency: budget.currency,
      });
      amount = "";
      await load();
    } catch (cause) {
      error = errorText(cause);
    }
  }
</script>

{#if organization}
  <section class="panel" data-testid="learning-budget">
    <h2>{t("economics.budgetTitle")}</h2>
    {#if error}<ErrorNote testid="error" message={error} />{/if}
    {#if organizations.offered.length > 1}<OrgPicker bind:value={organizations.current} offered={organizations.offered} />{/if}
    <label>{t("economics.year")} <input type="number" min="2000" max="2200" bind:value={year} required form="budget-form" /></label>
    {#if view}
      <table>
        <thead>
          <tr>
            <th scope="col">{t("economics.department")}</th>
            <th scope="col">{t("economics.budget")}</th>
            <th scope="col">{t("economics.spent")}</th>
            <th scope="col">{t("economics.remaining")}</th>
          </tr>
        </thead>
        <tbody>
          {#each view.departments as row (row.department)}
            {#each row.lines as line (line.currency)}
              <tr data-testid="budget-line">
                <th scope="row">{row.department}</th>
                <td>{money(line.budget_minor, line.currency)}</td>
                <td>{money(line.spent_minor, line.currency)}</td>
                <td>{money(line.remaining_minor, line.currency)}</td>
              </tr>
            {/each}
            {#if row.completions_without_fee > 0}
              <tr data-testid="budget-no-fee">
                <th scope="row">{row.department}</th>
                <td colspan="3" class="muted">
                  {tf("economics.completionsWithoutFee", { count: row.completions_without_fee })}
                </td>
              </tr>
            {/if}
          {:else}
            <tr><td colspan="4" class="muted">{t("economics.budgetNone")}</td></tr>
          {/each}
        </tbody>
      </table>
    {/if}
    <form id="budget-form" onsubmit={set}>
      <label>{t("economics.department")} <input bind:value={department} required maxlength="200" /></label>
      <label>{t("economics.amount")} <input inputmode="decimal" bind:value={amount} required data-testid="budget-amount" /></label>
      <label>{t("economics.currency")} <input bind:value={currency} required maxlength="3" /></label>
      <button type="submit" data-testid="budget-set">{t("economics.setBudget")}</button>
    </form>
  </section>
{/if}

<script lang="ts">
  import { formatDateRange, formatInteger } from "#lib/locale-format.js";
  import { errorText, sure } from "#lib/write.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import { page } from "$app/state";
  import {
    getRun,
    minimumWageCheck,
    payrollExceptions,
    money,
    runAction,
    runPayslips,
  } from "#lib/api/wpm.js";
  import { i18n, t, l, tv, type StringKey } from "#lib/i18n.svelte.js";
  import { payslipAmount, payslipWithheld, type PayslipAmountField } from "#lib/withheld.js";
  import { createLoader } from "#lib/loader.svelte.js";
  import type {
    BenefitNotDeducted,
    MinimumWageCheck,
    MinimumWageRow,
    Payslip,
    PayrollLeftOff,
    PayrollRun,
  } from "#lib/api/types.js";
  import DataTable from "#lib/components/DataTable.svelte";
  import LoadMore from "#lib/components/LoadMore.svelte";
  import { createPagedLoader } from "#lib/paged.svelte.js";
  import OvertimeCheck from "#lib/components/OvertimeCheck.svelte";
  import type {
    DataGridColumn,
    DataGridRow,
  } from "@lilydesignsystem/svelte-data-grid";

  type Action = "calculate" | "approve" | "pay" | "reopen";
  /** The action(s) each run status offers (WPM-D5: derive, approve, pay). */
  const ACTIONS: Record<string, Action[]> = {
    draft: ["calculate"],
    calculated: ["approve", "reopen"],
    approved: ["pay"],
    paid: [],
  };
  /** Each action's name on its button, from the catalogue (WPM-T724). */
  const ACTION_LABELS: Record<Action, StringKey> = {
    calculate: "pay.calculate",
    approve: "pay.approve",
    pay: "pay.pay",
    reopen: "pay.reopen",
  };

  let actionError = $state<string | null>(null);
  let sending = $state(false);
  let generation = 0;
  // The check is an audited read, so it runs only when asked, and is dropped when the run changes.
  let wage = $state<MinimumWageCheck | null>(null);
  let wageError = $state<string | null>(null);
  let wageBusy = $state(false);

  const pid = $derived(page.params.pid ?? "");

  // Going from one run to another drops a slow answer for the first.
  const loader = createLoader(async () => {
    const asked = pid;
    const found: PayrollRun = await getRun(asked);
    if (found.pid !== asked) throw new Error(t("errors.conflict"));
    const { body: slips, header: revision } = found.status === "draft"
      ? {body: [] as Payslip[], header: null}
      : await runPayslips(asked);
    const exceptions = createPagedLoader<PayrollLeftOff | BenefitNotDeducted>(() =>
      (limit,cursor) => payrollExceptions(asked,revision ?? "",limit,cursor));
    if (found.status === "calculated" && revision) await exceptions.load();
    return { run: found, payslips: slips, revision, exceptions };
  });
  const current = $derived(!loader.loading && loader.data?.run.pid === pid ? loader.data : null);
  const run = $derived(current?.run ?? null);
  const payslips = $derived(current?.payslips ?? []);
  const exceptions = $derived(current?.exceptions);
  const leftOff = $derived((exceptions?.items ?? []).filter(item => "reason" in item));
  const notDeducted = $derived((exceptions?.items ?? []).filter(item => "plan" in item));
  const ready = $derived(!!current?.revision && !!exceptions?.items && !exceptions.more && !exceptions.error);
  // The employer cost of the run, per currency: a total never mixes currencies. A line that could not be resolved adds nothing, and the
  // payslip says so beside it.
  // A payslip whose amounts are withheld from this reader adds nothing it could: the total is then withheld too, never a
  // smaller sum (WPM-T723).
  const anyWithheld = $derived(payslips.some((slip) => payslipWithheld(slip)));
  /** One amount of a payslip: the catalogue's word when it is withheld, never 0.00. */
  const amount = (slip: Payslip, field: PayslipAmountField) => {
    const minor = payslipAmount(slip, field);
    return minor === null ? t("pay.withheld") : money(minor, slip.currency, i18n.locale);
  };
  // A sortable amount column sorts on the amount itself, and a withheld one is missing, not 0: the table puts missing
  // values last in both directions and writes the column's `emptyValue` for them (WPM-D260).
  const amountColumn = (field: PayslipAmountField) => ({
    accessor: (r: DataGridRow) => payslipAmount(r as unknown as Payslip, field),
    emptyValue: t("pay.withheld"),
    format: (_v: unknown, r: DataGridRow) => amount(r as unknown as Payslip, field),
  });
  const employerTotals = $derived.by(() => {
    const totals = new Map<string, number>();
    for (const slip of payslips) {
      const cost = payslipAmount(slip, "employer_cost_minor");
      if (cost !== null && cost > 0) {
        totals.set(slip.currency, (totals.get(slip.currency) ?? 0) + cost);
      }
    }
    return [...totals];
  });
  const error = $derived(loader.error);
  function load() {
    generation++;
    wage = null;
    wageError = null;
    wageBusy = false;
    actionError = null;
    sending = false;
    return loader.load();
  }

  $effect(() => {
    if (pid) void load();
  });

  async function checkWage() {
    const asked = pid;
    const ticket = generation;
    wageBusy = true;
    wageError = null;
    wage = null;
    try {
      const answer = await minimumWageCheck(asked);
      if (asked === pid && ticket === generation) wage = answer;
    } catch (cause) {
      if (asked === pid && ticket === generation) wageError = errorText(cause);
    } finally {
      if (ticket === generation) wageBusy = false;
    }
  }

  /** A reason or band the locale has no words for falls back to its own name, never to nothing. */
  const words = (value: string | null) => (value === null ? "—" : tv(value));

  async function act(action: Action) {
    const reviewed = current;
    if (!reviewed || sending || reviewed.run.pid !== pid) return;
    const { run: shown, revision } = reviewed;
    if (action === "approve" && (!ready || !revision)) return;
    if ((action === "approve" || action === "pay") &&
        !sure(t(ACTION_LABELS[action]), `${shown.organization_ref} · ${formatDateRange(shown.period_start, shown.period_end)}`)) return;
    const ticket = generation;
    actionError = null;
    sending = true;
    try {
      if (action === "approve") {
        if (revision) await runAction(shown.pid, action, revision);
      } else await runAction(shown.pid, action);
      // A committed replay can omit the calculation body. Always read the current revision.
      if (ticket === generation && shown.pid === pid) await load();
    } catch (cause) {
      if (ticket === generation && shown.pid === pid) actionError = errorText(cause);
    } finally {
      if (ticket === generation) sending = false;
    }
  }

  const wageColumns = $derived<DataGridColumn[]>([
    {
      id: "worker_pid",
      header: t("nav.workers"),
      sortable: true,
      accessor: (r) => String((r as unknown as MinimumWageRow).worker_pid).slice(0, 8),
      cell: wageWorkerCell,
    },
    {
      id: "outcome",
      header: t("minWage.result"),
      sortable: true,
      accessor: (r) => t(`minWage.${(r as unknown as MinimumWageRow).outcome}`),
    },
    {
      id: "reason",
      header: t("minWage.why"),
      accessor: (r) => words((r as unknown as MinimumWageRow).reason),
    },
    {
      id: "band",
      header: t("payScales.band"),
      accessor: (r) => words((r as unknown as MinimumWageRow).band),
    },
  ]);

  const columns = $derived<DataGridColumn[]>([
    {
      id: "worker_pid",
      header: t("nav.workers"),
      sortable: true,
      accessor: (r) => String((r as unknown as Payslip).worker_pid).slice(0, 8),
      cell: workerCell,
    },
    {
      id: "gross_minor",
      header: t("pay.gross"),
      sortable: true,
      align: "end",
      ...amountColumn("gross_minor"),
    },
    {
      id: "statutory_overtime_minor",
      header: t("pay.statutoryOvertime"),
      align: "end",
      ...amountColumn("statutory_overtime_minor"),
    },
    { id: "deductions", header: t("pay.deductions"), cell: deductionsCell },
    { id: "employer_costs", header: t("pay.employerCost"), cell: employerCostCell },
    {
      id: "net_minor",
      header: t("pay.net"),
      sortable: true,
      align: "end",
      ...amountColumn("net_minor"),
    },
  ]);
</script>

<svelte:head><title>{page.data.title}</title></svelte:head>

{#snippet workerCell({ row, formatted }: { row: DataGridRow; formatted: string })}
  {const slip = $derived(row as unknown as Payslip)}
  <a href={l(`/workers/${slip.worker_pid}`)}>{formatted}</a>
{/snippet}

{#snippet wageWorkerCell({ row, formatted }: { row: DataGridRow; formatted: string })}
  {const entry = $derived(row as unknown as MinimumWageRow)}
  <a href={l(`/workers/${entry.worker_pid}`)}>{formatted}</a>
{/snippet}

{#snippet employerCostCell({ row }: { row: DataGridRow })}
  {const slip = $derived(row as unknown as Payslip)}
  {#if payslipWithheld(slip)}
    <span class="muted">{t("pay.withheld")}</span>
  {:else}
    {#each slip.employer_costs ?? [] as line, i (i)}
      <span class="chip"
        >{line.name}: {line.unresolved
          ? t("pay.employerUnresolved")
          : line.amount_minor == null
            ? "—"
            : money(line.amount_minor, slip.currency, i18n.locale)}</span
      >
    {/each}
  {/if}
{/snippet}

{#snippet deductionsCell({ row }: { row: DataGridRow })}
  {const slip = $derived(row as unknown as Payslip)}
  {#if payslipWithheld(slip)}
    <span class="muted">{t("pay.withheld")}</span>
  {:else}
    {#each slip.deductions ?? [] as deduction, i (i)}
      <span class="chip">{deduction.label}: {money(deduction.amount_minor, slip.currency, i18n.locale)}</span>
    {/each}
  {/if}
{/snippet}

{#if error}
  <ErrorNote testid="error" prefixed message={error} />
{:else if run === null}
  <p>{t("common.loading")}</p>
{:else}
  <h1>
    {run.organization_ref} · {formatDateRange(run.period_start, run.period_end)}
    <span class="chip" data-testid="run-status">{tv(run.status)}</span>
  </h1>
  <div class="panel">
    {#each ACTIONS[run.status] ?? [] as action (action)}
      <button disabled={sending || (action === "approve" && !ready)} data-testid={`action-${action}`} onclick={() => void act(action)}>
        {t(ACTION_LABELS[action])}
      </button>
    {/each}
    {#if actionError}
      <ErrorNote testid="action-error" message={actionError} />
    {/if}
    {#if run.status === "calculated" && !current?.revision}
      <ErrorNote testid="exceptions-error" message={`${t("pay.leftOff")} · ${t("errors.conflict")} · ${t("pay.reopen")}`} />
    {:else if exceptions?.error || exceptions?.moreError}
      <ErrorNote testid="exceptions-error" message={`${t("pay.leftOff")} · ${exceptions.error ?? exceptions.moreError}`} />
    {/if}
    {#if leftOff.length > 0}
      <h2>{t("pay.leftOff")}</h2>
      <ul data-testid="left-off">
        {#each leftOff as person (person.worker_pid)}
          <li>
            <a href={l(`/workers/${person.worker_pid}`)}>{person.worker_number}</a>:
            {t(`pay.leftOffReason.${person.reason}`)}
          </li>
        {/each}
      </ul>
    {/if}
    {#if notDeducted.length > 0}
      <h2>{t("pay.benefitsNotDeducted")}</h2>
      <ul data-testid="benefits-not-deducted">
        {#each notDeducted as cost, i (i)}
          <li>
            <a href={l(`/workers/${cost.worker_pid}`)}>{cost.worker_number}</a>: {cost.plan} ({cost.currency})
          </li>
        {/each}
      </ul>
    {/if}
    {#if exceptions?.more}
      <LoadMore more loading={exceptions.loadingMore} onmore={() => exceptions?.showMore()} />
    {/if}
  </div>

  <h2>{t("emp.payslips")}</h2>
  <DataTable
    testid="payslips"
    label={t("emp.payslips")}
    columns={columns}
    rows={payslips as unknown as DataGridRow[]}
    rowId={(row) => String(row.pid)}
    pageSize={25}
  />
  {#if anyWithheld}
    <p data-testid="employer-total">{t("pay.employerTotal")}: <span class="muted">{t("pay.withheld")}</span></p>
  {:else if employerTotals.length > 0}
    <p data-testid="employer-total">
      {t("pay.employerTotal")}:
      {#each employerTotals as [currency, minor], i (currency)}{i > 0 ? ", " : ""}{money(minor, currency, i18n.locale)}{/each}
    </p>
  {/if}

  {#if run.status !== "draft"}
    <h2>{t("minWage.title")}</h2>
    <div class="panel" data-testid="min-wage">
      <button data-testid="min-wage-run" disabled={wageBusy} onclick={() => void checkWage()}>
        {t("minWage.run")}
      </button>
      {#if wageError}
        <ErrorNote testid="min-wage-error" message={wageError} />
      {/if}
      {#if wage}
        <p data-testid="min-wage-note">{wage.note}</p>
        <p>
          {#each Object.entries(wage.counts) as [outcome, count] (outcome)}
            <span class="chip" data-testid={`min-wage-count-${outcome}`}
              >{t(`minWage.${outcome}` as "minWage.ok")}: {formatInteger(count)}</span
            >
          {/each}
        </p>
        <DataTable
          testid="min-wage-rows"
          label={t("minWage.title")}
          columns={wageColumns}
          rows={wage.workers as unknown as DataGridRow[]}
          rowId={(row) => String(row.worker_pid)}
          pageSize={25}
        />
      {/if}
    </div>
  {/if}

  {#if run.status !== "draft"}
    <OvertimeCheck {pid} />
  {/if}
{/if}

<!--
  My time off (WPM-R129): allowances and days remaining per kind, this year's requests and past absence, in
  calendar days. A kind with no allowance has no remaining figure (unknown, not zero); sick leave has no reason.
  A request is made here and a person decides it; one awaiting a decision, or approved and not started, can be cancelled.
-->
<script lang="ts">
  import { formatDateRange, formatNumber } from "#lib/locale-format.js";
  import { createLoader } from "#lib/loader.svelte.js";
  import { errorText, sure } from "#lib/write.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import {
    cancelMyLeave,
    getMyTimeOff,
    requestMyLeave,
    type MyTimeOff,
  } from "#lib/api/wpm.js";
  import { t, tf, tv } from "#lib/i18n.svelte.js";

  /** Which of the person's own records (WPM-D269). */
  let { workerPid }: { workerPid: string } = $props();

  const KINDS = ["annual", "public_holiday", "sick", "parental", "unpaid", "other"];

  const time = createLoader(() => getMyTimeOff(workerPid));
  const view = $derived(time.error || time.loading ? null : time.data);
  let pending = $state(false);
  let revision = 0;
  let tableWidth = $state(0);
  let panelWidth = $state(0);
  let error = $state<string | null>(null);
  let kind = $state("annual");
  let startOn = $state("");
  let endOn = $state("");
  let reason = $state("");

  // Cancellable by the worker: awaiting a decision, or approved and not yet started (the service checks too).
  const cancellable = (r: MyTimeOff["requests"][number]) =>
    r.status === "requested" || (r.status === "approved" && view !== null && r.start_on > view.as_of);

  $effect(() => void time.load());

  async function run(action: () => Promise<unknown>) {
    if (pending || time.loading) return;
    pending = true;
    error = null;
    try {
      await action();
      await time.load();
    } catch (cause) {
      error = errorText(cause);
    } finally {
      pending = false;
    }
  }

  async function request() {
    const sent = revision;
    await requestMyLeave(workerPid, {
      kind,
      start_on: startOn,
      end_on: endOn,
      ...(kind !== "sick" && reason.trim() ? { reason: reason.trim() } : {}),
    });
    if (sent === revision) startOn = endOn = reason = "";
  }

  function cancel(r: MyTimeOff["requests"][number]) {
    const about = `${tv(r.kind)} ${formatDateRange(r.start_on, r.end_on)}`;
    if (sure(t("details.time.cancel"), about)) void run(() => cancelMyLeave(workerPid, r.pid));
  }
</script>

<section class="panel" data-testid="my-time-off">
  <h2>{t("details.time.title")}</h2>
  {#if error}<ErrorNote testid="time-error" message={error} />{/if}
  {#if time.error}
    <ErrorNote testid="time-read-error" message={time.error} />
    <button type="button" data-testid="time-retry" disabled={pending || time.loading} onclick={time.load}>{t("common.retry")}</button>
  {:else if view}
    <!-- The scroll area needs keyboard focus only when some columns are out of view. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex (WCAG 2.1.1, tested with the arrow keys) -->
    <div
      class="scroll"
      role="region"
      aria-label={t("emp.balances")}
      bind:clientWidth={panelWidth}
      tabindex={tableWidth > panelWidth ? 0 : undefined}
    >
      <table data-testid="time-balances" bind:offsetWidth={tableWidth}>
        <thead>
          <tr>
            <th>{t("details.time.kind")}</th>
            <th>{t("details.time.entitled")}</th>
            <th>{t("details.time.taken")}</th>
            <th>{t("details.time.booked")}</th>
            <th>{t("details.time.requested")}</th>
            <th>{t("details.time.remaining")}</th>
          </tr>
        </thead>
        <tbody>
          {#each view.balances as b (b.kind)}
            <tr>
              <td>{tv(b.kind)}</td>
              <td>{b.entitled == null ? t("common.unknown") : formatNumber(b.entitled)}</td>
              <td>{formatNumber(b.taken)}</td>
              <td>{formatNumber(b.booked)}</td>
              <td>{formatNumber(b.requested)}</td>
              <td>{b.remaining == null ? t("common.unknown") : formatNumber(b.remaining)}</td>
            </tr>
          {:else}
            <tr><td colspan="6" class="muted">{t("details.time.no_allowance")}</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
    <p class="muted">{tf("details.time.unit", { year: formatNumber(view.year, { useGrouping: false }) })}</p>
    <ul data-testid="time-requests">
      {#each view.requests as r (r.pid)}
        <li>
          {tv(r.kind)}: {formatDateRange(r.start_on, r.end_on)} ({formatNumber(r.days)}) <span class="muted">— {tv(r.status)}</span>
          {#if r.kind !== "sick" && r.reason}<span class="muted">— {r.reason}</span>{/if}
          {#if cancellable(r)}
            <button type="button" data-testid="leave-cancel" disabled={pending} onclick={() => cancel(r)}>
              {t("details.time.cancel")}
            </button>
          {/if}
        </li>
      {:else}
        <li class="muted">{t("details.time.no_requests")}</li>
      {/each}
    </ul>
    {#if view.history.length > 0}
      <h3>{t("details.time.history")}</h3>
      <ul data-testid="time-history">
        {#each view.history as h (h.year)}
          <li>
            {formatNumber(h.year, { useGrouping: false })}:
            {#each h.absences as a, i (a.kind)}{i > 0 ? ", " : ""}{tv(a.kind)} {formatNumber(a.days)}{/each}
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
  <h3>{t("details.time.request")}</h3>
  <form
    class="row"
    oninput={() => revision++}
    onsubmit={(event) => {
      event.preventDefault();
      void run(request);
    }}
  >
    <label>
      {t("details.time.kind")}
      <select data-testid="leave-kind" bind:value={kind}>{#each KINDS as k (k)}<option value={k}>{tv(k)}</option>{/each}</select>
    </label>
    <label>{t("details.time.from")} <input data-testid="leave-from" type="date" bind:value={startOn} required /></label>
    <label>{t("details.time.to")} <input data-testid="leave-to" type="date" bind:value={endOn} required /></label>
    {#if kind !== "sick"}
      <label>{t("details.time.reason")} <input data-testid="leave-reason" bind:value={reason} /></label>
    {:else}
      <p class="muted">{t("details.time.sick_no_reason")}</p>
    {/if}
    <button type="submit" data-testid="leave-submit" disabled={pending || time.loading}>{t("details.time.send")}</button>
  </form>
</section>

<style>
  /* A phone is too narrow for six columns: the table scrolls sideways and a heading never breaks mid-word. */
  form.row {
    align-items: end;
  }
  label {
    display: grid;
    gap: 0.25rem;
    max-inline-size: 100%;
  }
  input, select {
    min-inline-size: 0;
  }
  .scroll {
    overflow-x: auto;
  }
  .scroll th,
  .scroll td:first-child {
    white-space: nowrap;
  }
</style>

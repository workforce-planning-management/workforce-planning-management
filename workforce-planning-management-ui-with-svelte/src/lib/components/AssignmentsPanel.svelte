<!--
  A worker's assignments and recorded grades (WPM-R255, WPM-D208, WPM-T558).
  Visible to the worker and HR; renders nothing when the service refuses with 403/401. Any other failed read is said.
  HR can set or clear the grade on a current assignment via POST /api/assignments/{pid}/change.
-->
<script lang="ts">
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import { ApiError } from "#lib/api/client.js";
  import {
    changeAssignment,
    getWorkerAssignments,
    type AssignmentSummary,
  } from "#lib/api/wpm.js";
  import { t, tf } from "#lib/i18n.svelte.js";
  import { DASH, formatCentiFte } from "#lib/locale-format.js";
  import { guardedLoad } from "#lib/loader.svelte.js";
  import { errorText } from "#lib/write.js";
  import { todayIso } from "#lib/reader-calendar.js";

  let {
    workerPid,
    canWrite = false,
  }: { workerPid: string; canWrite?: boolean } = $props();

  let data = $state<{
    worker_pid: string;
    fte_total: number;
    assignments: AssignmentSummary[];
  } | null>(null);
  let allowed = $state(true);
  let error = $state<string | null>(null);
  let actionError = $state<string | null>(null);

  let selectedPid = $state("");
  let scale = $state("national-2026-27");
  let band = $state("");
  let payPoint = $state<number | null>(null);

  const currentAssignments = $derived(
    (data?.assignments ?? []).filter((a) => a.current),
  );

  $effect(() => {
    if (
      !selectedPid ||
      !currentAssignments.some((a) => a.pid === selectedPid)
    ) {
      selectedPid = currentAssignments[0]?.pid ?? "";
    }
  });

  const load = guardedLoad(
    () => getWorkerAssignments(workerPid),
    (found) => {
      data = found;
      allowed = true;
      error = null;
    },
    (cause) => {
      if (
        cause instanceof ApiError &&
        (cause.status === 403 || cause.status === 401)
      ) {
        allowed = false;
      } else {
        data = null;
        error = errorText(cause);
      }
    },
  );

  $effect.pre(() => {
    void workerPid;
    data = null;
    error = null;
    actionError = null;
    allowed = true;
  });

  $effect(() => {
    void workerPid;
    void load();
  });

  // The service ends the old assignment the day before a change takes effect, so one that started today (or has not yet
  // started) cannot be changed until the day after it starts (`end_for_change`).
  const startedToday = $derived(
    currentAssignments.some(
      (a) =>
        a.pid === selectedPid &&
        a.starts_on !== undefined &&
        a.starts_on >= todayIso(),
    ),
  );

  function formatAssignmentGrade(a: AssignmentSummary): string {
    if (!a.grade_scale) return DASH;
    return [a.grade_scale, a.grade_band, a.grade_pay_point]
      .filter((x) => x !== null && x !== undefined)
      .join(":");
  }

  async function saveGrade(event: SubmitEvent) {
    event.preventDefault();
    if (!selectedPid) return;
    actionError = null;
    try {
      await changeAssignment(selectedPid, {
        grade: {
          scale: scale.trim(),
          band: band.trim(),
          ...(payPoint ? { pay_point: payPoint } : {}),
        },
      });
      await load();
    } catch (cause) {
      actionError = errorText(cause);
    }
  }

  async function clearGrade() {
    if (!selectedPid) return;
    actionError = null;
    try {
      await changeAssignment(selectedPid, { clear_grade: true });
      await load();
    } catch (cause) {
      actionError = errorText(cause);
    }
  }
</script>

{#if allowed && (data !== null || error !== null)}
  <section class="panel" data-testid="assignments-panel">
    <h2>{t("assignments.title")}</h2>
    <p class="muted">{t("assignments.lead")}</p>
    {#if error}
      <ErrorNote testid="assignments-error" message={error} />
      <button type="button" onclick={() => void load()}>{t("common.retry")}</button>
    {:else if data !== null}
      <p data-testid="assignments-fte-total">
        {tf("assignments.totalFte", { fte: formatCentiFte(data.fte_total) })}
      </p>
      {#if data.assignments.length === 0}
        <p class="muted" data-testid="assignments-none">
          {t("assignments.none")}
        </p>
      {:else}
        <div class="table-wrap">
          <table data-testid="assignments-table">
            <thead>
              <tr>
                <th scope="col">{t("assignments.colTitle")}</th>
                <th scope="col">{t("assignments.colDepartment")}</th>
                <th scope="col" class="num">{t("assignments.colFte")}</th>
                <th scope="col">{t("assignments.colState")}</th>
                <th scope="col">{t("assignments.colGrade")}</th>
              </tr>
            </thead>
            <tbody>
              {#each data.assignments as a (a.pid)}
                <tr data-testid={`assignment-row-${a.pid}`}>
                  <td>{a.job_title}</td>
                  <td>{a.department}</td>
                  <td class="num">{formatCentiFte(a.fte_percent)}</td>
                  <td>
                    {a.current
                      ? t("assignments.current")
                      : t("assignments.ended")}
                  </td>
                  <td><code>{formatAssignmentGrade(a)}</code></td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}

      {#if canWrite && currentAssignments.length > 0}
        <h3>{t("assignments.gradeHeading")}</h3>
        {#if startedToday}
          <p class="muted" data-testid="assignment-grade-from-tomorrow">
            {t("assignments.gradeFromTomorrow")}
          </p>
        {/if}
        {#if actionError}
          <ErrorNote testid="assignment-grade-error" message={actionError} />
        {/if}
        <form
          class="form"
          data-testid="assignment-grade-form"
          onsubmit={(e) => void saveGrade(e)}
        >
          <label>
            {t("assignments.chooseAssignment")}
            <select bind:value={selectedPid} data-testid="assignment-select">
              {#each currentAssignments as a (a.pid)}
                <option value={a.pid}>{a.job_title} ({a.department})</option>
              {/each}
            </select>
          </label>
          <label>
            {t("pages.positions.scale")}
            <input
              bind:value={scale}
              required
              data-testid="assignment-grade-scale"
            />
          </label>
          <label>
            {t("pages.positions.band")}
            <input
              bind:value={band}
              required
              maxlength="8"
              data-testid="assignment-grade-band"
            />
          </label>
          <label>
            {t("pages.positions.pay_point")}
            <input
              type="number"
              min="1"
              bind:value={payPoint}
              data-testid="assignment-grade-pay-point"
            />
          </label>
          <button type="submit" data-testid="assignment-grade-save">
            {t("pages.positions.set_grade")}
          </button>
          <button
            type="button"
            data-testid="assignment-grade-clear"
            onclick={() => void clearGrade()}
          >
            {t("pages.positions.clear_grade")}
          </button>
        </form>
      {/if}
    {/if}
  </section>
{/if}

<style>
  .table-wrap {
    overflow-x: auto;
  }
  .num {
    text-align: end;
    font-variant-numeric: tabular-nums;
  }
</style>

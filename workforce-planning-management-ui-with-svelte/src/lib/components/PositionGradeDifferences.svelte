<!--
  Post grade vs holder pay-position differences (WPM-R255, WPM-D208, WPM-T558):
  HR-only evidence showing where a held position's recorded grade differs from its holder's own band or step.
  Never reconciled automatically (protected pay, acting up, and trainees are legitimate reasons for a difference).
  Hidden from a caller the service refuses (401, 403); any other failed read is said, and can be tried again (WPM-T885).
-->
<script lang="ts">
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import { ApiError } from "#lib/api/client.js";
  import {
    positionGradeDifferences,
    type PositionGradeDifferencesReport,
  } from "#lib/api/wpm.js";
  import { l, t, tf } from "#lib/i18n.svelte.js";
  import { DASH, formatInteger } from "#lib/locale-format.js";
  import { guardedLoad } from "#lib/loader.svelte.js";
  import { errorText } from "#lib/write.js";

  let {
    organization,
    revision = 0,
  }: { organization: string; revision?: number } = $props();

  let report = $state<PositionGradeDifferencesReport | null>(null);

  let error = $state<string | null>(null);

  const load = guardedLoad(
    () => positionGradeDifferences(organization),
    (found) => {
      report = found;
      error = null;
    },
    (cause) => {
      report = null;
      const refused =
        cause instanceof ApiError &&
        (cause.status === 401 || cause.status === 403);
      error = refused ? null : errorText(cause);
    },
  );

  // These rows name workers: they are never left on screen under another organization.
  $effect.pre(() => {
    void organization;
    report = null;
    error = null;
  });

  $effect(() => {
    void organization;
    void revision;
    void load();
  });

  function formatGrade(
    scale: string | null,
    band: string | null,
    point: number | null,
  ): string {
    if (!scale) return DASH;
    return [scale, band, point]
      .filter((x) => x !== null && x !== undefined)
      .join(":");
  }
</script>

{#if error}
  <section data-testid="grade-differences-unread">
    <h2>{t("pages.positions.grade_differences")}</h2>
    <ErrorNote testid="grade-differences-error" message={error} />
    <button type="button" onclick={() => void load()}>{t("common.retry")}</button>
  </section>
{:else if report}
  <section data-testid="grade-differences">
    <h2>{t("pages.positions.grade_differences")}</h2>
    <p class="muted">{t("pages.positions.grade_differences_note")}</p>
    <p data-testid="grade-differences-summary">
      {tf("pages.positions.grade_differences_summary", {
        held: formatInteger(report.summary.held_positions),
        matched: formatInteger(report.summary.matched),
        bandDiffers: formatInteger(report.summary.band_differs),
        payPointDiffers: formatInteger(report.summary.pay_point_differs),
        unknownPost: formatInteger(report.summary.unknown_post_grade),
        unknownHolder: formatInteger(report.summary.unknown_holder_pay_position),
      })}
    </p>
    {#if report.differences.length === 0}
      <p class="muted" data-testid="grade-differences-none">
        {t("pages.positions.grade_differences_none")}
      </p>
    {:else}
      <div class="table-wrap">
        <table data-testid="grade-differences-table">
          <thead>
            <tr>
              <th scope="col">{t("pages.positions.cost_centre")}</th>
              <th scope="col">{t("pages.positions.seat")}</th>
              <th scope="col">{t("pages.positions.holder")}</th>
              <th scope="col">{t("pages.positions.post_grade_col")}</th>
              <th scope="col">{t("pages.positions.holder_pay_col")}</th>
              <th scope="col">{t("pages.positions.difference_col")}</th>
            </tr>
          </thead>
          <tbody>
            {#each report.differences as row (row.position_pid)}
              <tr data-testid={`grade-diff-${row.position_pid}`}>
                <td>{row.cost_centre}</td>
                <td>{row.position_number ?? row.title}</td>
                <td>
                  <a href={l(`/workers/${row.worker_pid}`)}>{row.worker_number}</a>
                </td>
                <td>
                  <code>
                    {formatGrade(
                      row.post_grade.scale,
                      row.post_grade.band,
                      row.post_grade.pay_point,
                    )}
                  </code>
                </td>
                <td>
                  <code>
                    {formatGrade(
                      row.holder_pay_position.scale,
                      row.holder_pay_position.band,
                      row.holder_pay_position.step,
                    )}
                  </code>
                </td>
                <td>{t(`pages.positions.grade_diff_${row.difference}`)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  </section>
{/if}

<style>
  .table-wrap {
    overflow-x: auto;
  }
</style>

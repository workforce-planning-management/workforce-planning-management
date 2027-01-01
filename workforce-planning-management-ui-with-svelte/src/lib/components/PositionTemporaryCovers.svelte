<!--
  The temporary cover of one post (WPM-R291, WPM-D131, WPM-D302): each arrangement with its dates and end plan, and a control to
  record when it ended, or to correct that. Cover never fills a vacancy, and no person is named. A refused read shows nothing.
-->
<script lang="ts">
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import WriteResult from "#lib/components/WriteResult.svelte";
  import { ApiError } from "#lib/api/client.js";
  import {
    endTemporaryCover,
    temporaryCovers,
    type TemporaryCover,
  } from "#lib/api/wpm.js";
  import { t, tf } from "#lib/i18n.svelte.js";
  import { DASH, formatDate } from "#lib/locale-format.js";
  import { latestOnly, unreadText } from "#lib/loader.svelte.js";
  import { todayIso } from "#lib/reader-calendar.js";
  import { attempt, sure, type Failure } from "#lib/write.js";

  let { pid, title }: { pid: string; title: string } = $props();

  const PLANS = ["return", "recruit", "abolish", "not_decided"] as const;

  let covers = $state<TemporaryCover[] | null>(null);
  let loadError = $state<string | null>(null);
  let reload = $state(0);
  let ending = $state<TemporaryCover | null>(null);
  let endedOn = $state("");
  let endPlan = $state<TemporaryCover["end_plan"]>("not_decided");
  let badDate = $state<string | null>(null);
  let failed = $state<Failure | null>(null);

  const guard = latestOnly();

  // One post's arrangements are never left under another's name.
  $effect.pre(() => {
    void pid;
    covers = null;
    loadError = null;
    ending = null;
    failed = null;
  });

  $effect(() => {
    const seat = pid;
    void reload;
    const current = guard.begin();
    void (async () => {
      try {
        const found = await temporaryCovers(seat);
        if (!current()) return;
        covers = found.covers;
        loadError = null;
      } catch (cause) {
        if (!current()) return;
        covers = null;
        const refused =
          cause instanceof ApiError &&
          (cause.status === 401 || cause.status === 403);
        loadError = refused ? null : unreadText(cause);
      }
    })();
  });

  const day = (value: string | null) => (value ? formatDate(value) : DASH);

  const planWords = (plan: TemporaryCover["end_plan"]) =>
    plan === "return"
      ? t("pages.positions.cover.planReturn")
      : t(`values.${plan}`);

  function open(cover: TemporaryCover) {
    ending = cover;
    endedOn = cover.actual_ended_on ?? "";
    endPlan = cover.end_plan;
    badDate = null;
    failed = null;
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    const cover = ending;
    if (!cover) return;
    const today = todayIso();
    if (!endedOn || endedOn < cover.starts_on || endedOn > today) {
      badDate = tf("pages.positions.cover.badDate", {
        from: formatDate(cover.starts_on),
        to: formatDate(today),
      });
      return;
    }
    badDate = null;
    // A recorded end can be corrected but not taken away, so the first one is asked about (WPM-T828).
    if (
      cover.actual_ended_on === null &&
      !sure(t("pages.positions.cover.endConfirm"), title)
    )
      return;
    failed = await attempt(async () => {
      await endTemporaryCover(cover.pid, {
        actual_ended_on: endedOn,
        end_plan: endPlan,
      });
      ending = null;
      reload += 1;
    });
  }
</script>

{#if covers !== null || loadError}
  <section data-testid="position-covers">
    <h3>{tf("pages.positions.cover.title", { title })}</h3>
    <p class="muted">{t("pages.positions.cover.note")}</p>
    {#if loadError}
      <ErrorNote testid="covers-error" message={loadError} />
      <button type="button" onclick={() => (reload += 1)}>
        {t("common.retry")}
      </button>
    {:else if covers?.length === 0}
      <p class="muted" data-testid="covers-none">
        {t("pages.positions.cover.none")}
      </p>
    {:else if covers}
      <div class="cx-covers">
        <table data-testid="covers-table">
          <thead>
            <tr>
              <th scope="col">{t("pages.positions.cover.kind")}</th>
              <th scope="col">{t("pages.positions.started")}</th>
              <th scope="col">{t("pages.positions.cover.plannedEnd")}</th>
              <th scope="col">{t("pages.positions.cover.endedOn")}</th>
              <th scope="col">{t("pages.positions.cover.endPlan")}</th>
              <th scope="col">{t("common.actions")}</th>
            </tr>
          </thead>
          <tbody>
            {#each covers as cover (cover.pid)}
              <tr data-testid={`cover-${cover.pid}`}>
                <td>{t(`values.${cover.category}`)}</td>
                <td>{day(cover.starts_on)}</td>
                <td>{day(cover.ends_on)}</td>
                <td>
                  {cover.actual_ended_on
                    ? day(cover.actual_ended_on)
                    : t("pages.positions.cover.notEnded")}
                </td>
                <td>{planWords(cover.end_plan)}</td>
                <td>
                  <button
                    type="button"
                    aria-expanded={ending?.pid === cover.pid}
                    data-testid={`cover-end-${cover.pid}`}
                    onclick={() =>
                      ending?.pid === cover.pid
                        ? (ending = null)
                        : open(cover)}
                  >
                    {cover.actual_ended_on
                      ? t("pages.positions.cover.correct")
                      : t("pages.positions.cover.end")}
                  </button>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
    {#if ending}
      <form
        class="form"
        novalidate
        data-testid="cover-end-form"
        onsubmit={(e) => void save(e)}
      >
        <p>
          {t(`values.${ending.category}`)} · {day(ending.starts_on)}
        </p>
        <label>
          {t("pages.positions.cover.endedOn")}
          <input type="date" bind:value={endedOn} data-testid="cover-ended-on" />
        </label>
        <label>
          {t("pages.positions.cover.endPlan")}
          <select bind:value={endPlan} data-testid="cover-end-plan">
            {#each PLANS as plan (plan)}
              <option value={plan}>{planWords(plan)}</option>
            {/each}
          </select>
        </label>
        <button type="submit">{t("common.save")}</button>
      </form>
    {/if}
    {#if badDate}<ErrorNote testid="cover-bad-date" message={badDate} />{/if}
    <WriteResult {failed} />
  </section>
{/if}

<style>
  .cx-covers {
    overflow-x: auto;
  }
</style>

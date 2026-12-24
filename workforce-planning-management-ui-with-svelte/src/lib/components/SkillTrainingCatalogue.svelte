<!--
  The training catalogue for one skill: the courses that build it (hours, and
  how many levels each typically adds) and the skill's own hours-per-level
  planning figure. Recommendations prefer these courses; without any they use
  the per-level estimate and say so. Changes are for whoever owns the skills
  catalogue (the service enforces it).
-->
<script lang="ts">
  import { formatNumber } from "#lib/locale-format.js";
  import { guardedLoad } from "#lib/loader.svelte.js";
  import { errorText } from "#lib/write.js";
  import { typedAmount } from "#lib/typed.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import {
    addSkillCourse,
    listSkills,
    money,
    removeSkillCourse,
    setSkillTrainingHours,
    skillCourses,
  } from "#lib/api/wpm.js";
  import type { SkillCourse } from "#lib/api/types.js";
  import { t } from "#lib/i18n.svelte.js";

  let skills = $state<Array<{ pid: string; name: string }>>([]);
  let chosen = $state("");
  let courses = $state<SkillCourse[]>([]);
  let perLevel = $state<number | null>(null);
  let defaultPerLevel = $state(30);
  let error = $state<string | null>(null);
  /** The skill the courses and hours on the page belong to: another skill's are never shown, or saved, under this one's name. */
  let readFor = $state("");
  let ref = $state("");
  let title = $state("");
  let hours = $state<number | null>(null);
  let levels = $state(1);
  let fee = $state("");
  let feeCurrency = $state("");

  const message = (cause: unknown) => (errorText(cause));

  $effect(() => {
    void (async () => {
      try {
        skills = await listSkills();
      } catch (cause) {
        error = message(cause);
      }
    })();
  });

  const load = guardedLoad(
    async () => (chosen ? { pid: chosen, view: await skillCourses(chosen) } : null),
    (found) => {
      if (!found) return;
      const { view } = found;
      readFor = found.pid;
      courses = view.courses;
      perLevel = view.hours_per_level;
      defaultPerLevel = view.default_hours_per_level;
    },
    (cause) => {
      error = message(cause);
    },
  );

  $effect(() => {
    void chosen;
    error = null;
    void load();
  });

  async function run(action: () => Promise<unknown>) {
    error = null;
    try {
      await action();
      await load();
    } catch (cause) {
      error = message(cause);
    }
  }
</script>

<section class="panel" data-testid="skill-catalogue">
  <h2>{t("training.catalogueTitle")}</h2>
  {#if error}<ErrorNote testid="error" message={error} />{/if}
  <select bind:value={chosen} data-testid="catalogue-skill" aria-label={t("nav.skills")}>
    <option value="" disabled>{t("training.pickSkill")}</option>
    {#each skills as s (s.pid)}<option value={s.pid}>{s.name}</option>{/each}
  </select>

  {#if chosen && readFor !== chosen}
    {#if !error}<p>{t("common.loading")}</p>{/if}
  {:else if chosen}
    <form
      onsubmit={(event) => {
        event.preventDefault();
        void run(() => setSkillTrainingHours(chosen, perLevel));
      }}
    >
      <label>
        {t("training.hoursPerLevel")}
        <input type="number" min="1" max="500" placeholder={String(defaultPerLevel)} bind:value={perLevel} data-testid="catalogue-hpl" />
      </label>
      <button type="submit" data-testid="catalogue-save-hours">{t("training.saveHours")}</button>
    </form>

    <ul data-testid="catalogue-courses">
      {#each courses as c (c.pid)}
        <li>
          <strong>{c.title}</strong>
          <span class="muted">· {c.course_ref} · {formatNumber(c.hours)} {t("training.hours")} · +{c.levels}</span>
          <span class="muted" data-testid="course-fee">
            · {c.fee_minor === null ? t("training.noFee") : money(c.fee_minor, c.fee_currency)}
          </span>
          <button type="button" onclick={() => void run(() => removeSkillCourse(c.pid))}>{t("training.removeCourse")}</button>
        </li>
      {:else}
        <li class="muted">{t("training.noCourses")}</li>
      {/each}
    </ul>

    <form
      onsubmit={(event) => {
        event.preventDefault();
        void run(async () => {
          const charged = typedAmount(fee, feeCurrency, {
            amount: t("training.fee"),
            currency: t("training.feeCurrency"),
          });
          await addSkillCourse(chosen, {
            course_ref: ref.trim(),
            title: title.trim(),
            hours: hours ?? 0,
            levels,
            ...(charged ? { fee_minor: charged.minor, fee_currency: charged.currency } : {}),
          });
          ref = title = fee = feeCurrency = "";
          hours = null;
          levels = 1;
        });
      }}
    >
      <label>{t("training.courseRef")} <input bind:value={ref} required maxlength="200" data-testid="course-ref" /></label>
      <label>{t("training.courseTitle")} <input bind:value={title} required maxlength="200" data-testid="course-title" /></label>
      <label>{t("training.courseHours")} <input type="number" min="1" max="1000" bind:value={hours} required data-testid="course-hours" /></label>
      <label>{t("training.courseLevels")} <input type="number" min="1" max="4" bind:value={levels} /></label>
      <label>{t("training.fee")} <input inputmode="decimal" bind:value={fee} required={feeCurrency.trim() !== ""} data-testid="course-fee-amount" /></label>
      <label>{t("training.feeCurrency")} <input bind:value={feeCurrency} required={fee.trim() !== ""} maxlength="3" data-testid="course-fee-currency" /></label>
      <button type="submit" data-testid="course-add">{t("training.addCourse")}</button>
    </form>
  {/if}
</section>

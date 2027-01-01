<!--
  Backups: the colleague(s) who cover for the worker when they are out sick
  or on leave, in the order to ask, optionally for a dated window. Visible
  to anyone who can see the worker; the worker and HR change them. Also
  says who is covering today, or that nobody can — never a guess.
-->
<script lang="ts">
  import { createPeople } from "#lib/people.svelte.js";
  import MorePeople from "#lib/components/MorePeople.svelte";
  import { formatDateRange } from "#lib/locale-format.js";
  import { createSections, section, unreadText } from "#lib/loader.svelte.js";
  import { errorText } from "#lib/write.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import {
    addBackup,
    listBackups,
    removeBackup,
    workerCover,
  } from "#lib/api/wpm.js";
  import type { Backup, Cover, Worker } from "#lib/api/types.js";
  import { t } from "#lib/i18n.svelte.js";

  /** `mine`: the signed-in person's own record, written by `/me` (WPM-T760). */
  let { workerPid, mine = false }: { workerPid: string; mine?: boolean } = $props();

  let backups = $state<Backup[] | null>(null);
  let cover = $state<Cover | null>(null);
  let everyone = $state<Worker[] | null>(null);
  let error = $state<string | null>(null);
  let pending = $state(false);
  let revision = 0;
  let choice = $state("");
  let from = $state("");
  let until = $state("");
  let note = $state("");

  const candidates = $derived(
    (everyone ?? []).filter((w) => w.pid !== workerPid && !backups?.some((b) => b.backup_pid === w.pid)),
  );

  const roster = createPeople();
  type Part = "list" | "today" | "people";
  const failed = $state<Record<Part, string | null>>({ list: null, today: null, people: null });
  const parts = createSections<Part>(
    {
      list: section<Backup[] | null>(() => listBackups(workerPid), (rows) => (backups = rows), () => null),
      today: section<Cover | null>(() => workerCover(workerPid), (answer) => (cover = answer), () => null),
      people: section<Worker[] | null>(roster.load, (workers) => (everyone = workers), () => null),
    },
    (name, message, cause) => {
      failed[name] = message === null ? null : unreadText(cause);
    },
  );

  $effect(() => {
    void workerPid;
    parts.reset();
    void parts.refresh();
  });

  function retry() {
    const missing = (Object.keys(failed) as Part[]).filter((name) => failed[name]);
    if (missing.length) void parts.refresh(...missing);
  }

  async function run(action: () => Promise<unknown>) {
    if (pending) return;
    pending = true;
    error = null;
    try {
      await action();
      backups = null;
      cover = null;
      await parts.refresh("list", "today");
    } catch (cause) {
      error = errorText(cause);
    } finally {
      pending = false;
    }
  }
</script>

<section class="panel" data-testid="backups">
  <h2>{t("backups.title")}</h2>
  <p class="muted">{t("backups.hint")}</p>
  {#if error}<ErrorNote testid="error" message={error} />{/if}
  {#if failed.list || failed.today || failed.people}
    <button type="button" disabled={pending} onclick={retry}>{t("common.retry")}</button>
  {/if}
  {#if failed.today}<ErrorNote testid="cover-error" message={failed.today} />{/if}
  {#if cover && cover.backups_named > 0}
    <p data-testid="cover-today">
      {#if cover.covered_by_name}
        {t("backups.coverToday")} <strong>{cover.covered_by_name}</strong>
      {:else}
        <span class="muted">{t("backups.nobodyToday")}</span>
      {/if}
    </p>
  {/if}
  {#if failed.list}<ErrorNote testid="error" message={failed.list} />{/if}
  <ol data-testid="backup-list">
    {#each backups ?? [] as b (b.pid)}
      <li>
        <strong>{b.backup_name ?? b.backup_pid}</strong>
        {#if b.backup_title}<span class="muted">— {b.backup_title}</span>{/if}
        {#if b.starts_on || b.ends_on}
          <span class="muted">({formatDateRange(b.starts_on, b.ends_on)})</span>
        {/if}
        {#if b.note}<span class="muted">— {b.note}</span>{/if}
        <button type="button" disabled={pending} onclick={() => void run(() => removeBackup(b.pid, mine))}>
          {t("backups.remove")}
        </button>
      </li>
    {:else}
      {#if backups}<li class="muted">{t("backups.none")}</li>{/if}
    {/each}
  </ol>
  {#if failed.people}<ErrorNote testid="people-error" message={failed.people} />{/if}
  {#if everyone}
    <form
      oninput={() => revision++}
      onsubmit={(event) => {
        event.preventDefault();
        void run(async () => {
          const submitted = revision;
          const colleague = choice;
          await addBackup(workerPid, {
            backup_pid: colleague,
            ...(from ? { starts_on: from } : {}),
            ...(until ? { ends_on: until } : {}),
            ...(note.trim() ? { note: note.trim() } : {}),
          }, mine);
          if (choice === colleague) choice = "";
          if (revision === submitted) from = until = note = "";
        });
      }}
    >
      <label>
        {t("backups.add")}
        <select bind:value={choice} required data-testid="backup-choice">
          <option value="" disabled>{t("backups.choose")}</option>
          {#each candidates as w (w.pid)}<option value={w.pid}>{w.display_name}</option>{/each}
        </select>
      </label>
      <MorePeople people={roster} onadded={(all) => (everyone = all)} />
      <label>{t("backups.from")} <input type="date" bind:value={from} /></label>
      <label>{t("backups.until")} <input type="date" bind:value={until} /></label>
      <label>{t("backups.note")} <input bind:value={note} maxlength="500" /></label>
      <button type="submit" disabled={pending || !backups} data-testid="backup-add">{t("backups.add")}</button>
    </form>
  {/if}
</section>

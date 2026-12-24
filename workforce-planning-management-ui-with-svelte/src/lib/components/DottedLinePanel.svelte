<!--
  Dotted-line reporting: a secondary (usually functional or project) line
  alongside the solid-line manager. A person can have several dotted-line
  managers, and each can be anyone. It changes nothing in the org chart and
  grants no extra access. Ending one keeps it as history.
-->
<script lang="ts">
  import { createPeople } from "#lib/people.svelte.js";
  import MorePeople from "#lib/components/MorePeople.svelte";
  import { guardedLoad } from "#lib/loader.svelte.js";
  import { errorText } from "#lib/write.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import { t } from "#lib/i18n.svelte.js";
  import {
    addDottedManager,
    dottedLine,
    endDottedManager,
    type DottedLink,
  } from "#lib/api/wpm.js";

  let {
    workerPid,
    canWrite = false,
  }: {
    workerPid: string;
    /** The caller may write this record, so the controls that change the line are shown (WPM-T761). */
    canWrite?: boolean;
  } = $props();

  let managers = $state<DottedLink[]>([]);
  let reports = $state<DottedLink[]>([]);
  let everyone = $state<Array<{ pid: string; display_name: string }>>([]);
  let error = $state<string | null>(null);
  /** The list has been read: until then, and when it could not be, nothing is said about there being none. */
  let read = $state(false);
  let choice = $state("");
  let note = $state("");

  const message = (cause: unknown) => (errorText(cause));
  const candidates = $derived(
    everyone.filter((w) => w.pid !== workerPid && !managers.some((m) => m.pid === w.pid)),
  );

  const roster = createPeople();
  const load = guardedLoad(
    () => Promise.all([dottedLine(workerPid), roster.load()]),
    ([line, workers]) => {
      read = true;
      managers = line.dotted_line_managers;
      reports = line.dotted_line_reports;
      everyone = workers;
    },
    (cause) => {
      error = message(cause);
    },
  );

  $effect(() => {
    void workerPid;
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

<section class="panel" data-testid="dotted-line">
  <h2>{t("comp.dottedLinePanel.dotted_line_reporting")}</h2>
  {#if error}<ErrorNote testid="error" message={error} />{/if}
  <h3>{t("comp.dottedLinePanel.dotted_line_managers")}</h3>
  <ul data-testid="dotted-managers">
    {#each managers as m (m.pid)}
      <li>
        {m.display_name}
        {#if m.note}<span class="muted">— {m.note}</span>{/if}
        {#if m.on_behalf}<span class="chip">{t("comp.dottedLinePanel.set_on_their_behalf")}</span>{/if}
        {#if canWrite}<button type="button" onclick={() => void run(() => endDottedManager(workerPid, m.pid))}>{t("comp.dottedLinePanel.end")}</button>{/if}
      </li>
    {:else}
      {#if read}<li class="muted">{t("comp.dottedLinePanel.none")}</li>{/if}
    {/each}
  </ul>
  {#if canWrite}
  <form
    data-testid="dotted-new"
    onsubmit={(event) => {
      event.preventDefault();
      void run(async () => {
        await addDottedManager(workerPid, choice, note.trim() || undefined);
        choice = "";
        note = "";
      });
    }}
  >
    <label>
      {t("comp.dottedLinePanel.add_a_dotted_line_manager")}
      <select bind:value={choice} required>
        <option value="" disabled>{t("comp.dottedLinePanel.anyone")}</option>
        {#each candidates as w (w.pid)}<option value={w.pid}>{w.display_name}</option>{/each}
      </select>
    </label>
    <MorePeople people={roster} onadded={(all) => (everyone = all)} />
    <label>{t("comp.dottedLinePanel.why")} <input bind:value={note} maxlength="500" placeholder={t("comp.dottedLinePanel.project_function")} /></label>
    <button type="submit">{t("comp.dottedLinePanel.add")}</button>
  </form>
  {/if}
  <h3>{t("comp.dottedLinePanel.dotted_line_reports")}</h3>
  <ul data-testid="dotted-reports">
    {#each reports as r (r.pid)}
      <li>{r.display_name}{#if r.note} <span class="muted">— {r.note}</span>{/if}</li>
    {:else}
      {#if read}<li class="muted">{t("comp.dottedLinePanel.none")}</li>{/if}
    {/each}
  </ul>
</section>

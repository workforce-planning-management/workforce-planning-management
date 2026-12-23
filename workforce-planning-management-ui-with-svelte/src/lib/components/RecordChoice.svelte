<!--
  Which of the person's own records a page is about (WPM-D269). Shown only to someone with more than one; the service
  uses the record the page names, never one it guesses.
-->
<script lang="ts">
  import { t } from "#lib/i18n.svelte.js";

  let {
    memberships,
    workerPid,
    onchoose,
  }: {
    memberships: Array<{ pid: string; organization_ref: string; worker_pid: string | null }>;
    workerPid: string;
    onchoose: (workerPid: string) => void;
  } = $props();
</script>

{#if memberships.length > 1}
  <p>
    <label>
      {t("pages.me.organization")}
      <select value={workerPid} data-testid="record-choice" onchange={(event) => onchoose(event.currentTarget.value)}>
        {#each memberships as m (m.pid)}<option value={m.worker_pid}>{m.organization_ref}</option>{/each}
      </select>
    </label>
  </p>
{/if}

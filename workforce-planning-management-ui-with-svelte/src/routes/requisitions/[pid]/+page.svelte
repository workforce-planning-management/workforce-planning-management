<script lang="ts">
  import { arrow, formatNumber } from "#lib/locale-format.js";
  import { errorText } from "#lib/write.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import { page } from "$app/state";
  import { applicationStage, getRequisition, listApplications } from "#lib/api/wpm.js";
  import { t, tv } from "#lib/i18n.svelte.js";
  import { createLoader } from "#lib/loader.svelte.js";
  import type { Application, Requisition } from "#lib/api/types.js";

  /** The forward move an application offers per stage. */
  const NEXT: Record<string, string> = {
    received: "screened",
    screened: "interviewing",
    interviewing: "offer",
  };

  let actionError = $state<string | null>(null);
  let hireNumbers = $state<Record<string, string>>({});

  const pid = $derived(page.params.pid ?? "");

  const loader = createLoader(async () => ({
    requisition: (await getRequisition(pid)) as Requisition,
    applications: (await listApplications(pid)) as Application[],
  }));
  const requisition = $derived(loader.data?.requisition ?? null);
  const applications = $derived(loader.data?.applications ?? []);
  const error = $derived(loader.error);
  const load = () => loader.load();

  $effect(() => {
    if (pid) void load();
  });

  async function move(application: Application, to: string) {
    actionError = null;
    try {
      await applicationStage(application.pid, {
        to,
        ...(to === "hired" ? { worker_number: hireNumbers[application.pid] ?? "" } : {}),
      });
      if (to === "hired") delete hireNumbers[application.pid];
      await load();
    } catch (cause) {
      actionError = errorText(cause);
    }
  }
</script>

<svelte:head><title>{page.data.title}</title></svelte:head>

{#if error}
  <ErrorNote testid="error" prefixed message={error} />
{:else if requisition === null}
  <p>{t("common.loading")}</p>
{:else}
  <h1>{requisition.job_title} <span class="chip">{tv(requisition.status)}</span></h1>
  <p class="muted">{requisition.department} · {t("req.headcount")} {formatNumber(requisition.headcount)}</p>

  <h2>{t("req.applications")}</h2>
  {#if actionError}
    <ErrorNote testid="action-error" message={actionError} />
  {/if}
  <!-- Plain table: the offer row holds a hire-number input that must keep focus and its value. -->
  <table data-testid="applications">
    <thead>
      <tr><th>{t("common.name")}</th><th>{t("common.status")}</th><th>{t("common.actions")}</th></tr>
    </thead>
    <tbody>
      {#each applications as application (application.pid)}
        <tr>
          <td>{application.candidate_pid.slice(0, 8)}</td>
          <td><span class="chip">{tv(application.stage)}</span></td>
          <td>
            {#if NEXT[application.stage]}
              {const next = $derived(NEXT[application.stage] ?? "")}
              <button onclick={() => void move(application, next)}>
                {arrow()} {tv(next)}
              </button>
            {/if}
            {#if application.stage === "offer"}
              <input placeholder="E-0000" aria-label={t("labels.hireNumber")} bind:value={hireNumbers[application.pid]} size="8" />
              <button onclick={() => void move(application, "hired")}>{t("pages.requisitionsPid.hired")}</button>
            {/if}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
{/if}

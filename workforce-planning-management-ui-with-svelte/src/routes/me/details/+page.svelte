<!--
  My details (`/me/details`, WPM-R124–R130): one screen for what a worker does about themself — contact details,
  emergency contacts, time off and leave requests, flexible working requests, a resignation, equality monitoring
  and workplace health requirements. Everything is the caller's own: the person is the signed-in token. Someone with
  several records chooses which one (`?worker=`, WPM-D269); only their own are offered, and the service refuses any other.
-->
<script lang="ts">
  import { page } from "$app/state";
  import RecordChoice from "#lib/components/RecordChoice.svelte";
  import EmergencyContacts from "#lib/components/EmergencyContacts.svelte";
  import ContactDetailsPanel from "#lib/components/me/ContactDetailsPanel.svelte";
  import EqualityPanel from "#lib/components/me/EqualityPanel.svelte";
  import FlexibleWorkingPanel from "#lib/components/me/FlexibleWorkingPanel.svelte";
  import HealthPanel from "#lib/components/me/HealthPanel.svelte";
  import ResignationPanel from "#lib/components/me/ResignationPanel.svelte";
  import TimeOffPanel from "#lib/components/me/TimeOffPanel.svelte";
  import { l, t } from "#lib/i18n.svelte.js";

  type Org = { pid: string; organization_ref: string; worker_pid: string | null };
  const memberships = $derived(((page.data.organizations ?? []) as Org[]).filter((m) => m.worker_pid));

  // The record the address names, when it is one of the person's own; the first one otherwise.
  let chosen = $state(page.url.searchParams.get("worker") ?? "");
  const workerPid = $derived(
    (memberships.find((m) => m.worker_pid === chosen) ?? memberships[0])?.worker_pid ?? "",
  );
</script>

<svelte:head><title>{t("titles.my_details")}</title></svelte:head>

<h1>{t("details.title")}</h1>
<p><a href={l("/me")} data-testid="back-to-profile">{t("details.back")}</a></p>

{#if !workerPid}
  <p class="muted" data-testid="no-worker">{t("details.no_worker")}</p>
{:else}
  <RecordChoice {memberships} {workerPid} onchoose={(pid) => (chosen = pid)} />
  <!-- Keyed: what was typed for one record is never sent for another. -->
  {#key workerPid}
    <ContactDetailsPanel {workerPid} />
    <EmergencyContacts {workerPid} mine />
    <TimeOffPanel {workerPid} />
    <FlexibleWorkingPanel {workerPid} />
    <ResignationPanel {workerPid} />
    <EqualityPanel {workerPid} />
    <HealthPanel {workerPid} />
  {/key}
{/if}

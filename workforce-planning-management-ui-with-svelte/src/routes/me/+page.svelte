<!--
  My profile (`/me`): choose your current role in the UK GDAD Profession
  Capability Framework and in ESCO, and select the skills you have in each at
  your own level. Your worker record is found from your organization
  memberships; selected skills become ordinary skill declarations.
-->
<script lang="ts">
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import WaitingForYou from "#lib/components/WaitingForYou.svelte";
  import { page } from "$app/state";
  import { listSelectableFrameworks, proposeMyGoal, workerAccess, type WorkerAccess } from "#lib/api/wpm.js";
  import Backups from "#lib/components/Backups.svelte";
  import OnCall from "#lib/components/OnCall.svelte";
  import SkillGaps from "#lib/components/SkillGaps.svelte";
  import DottedLinePanel from "#lib/components/DottedLinePanel.svelte";
  import ExpenseClaims from "#lib/components/ExpenseClaims.svelte";
  import MyPolicies from "#lib/components/MyPolicies.svelte";
  import MyMandatoryLearning from "#lib/components/MyMandatoryLearning.svelte";
  import MyQualifications from "#lib/components/MyQualifications.svelte";
  import TeamMandatoryLearning from "#lib/components/TeamMandatoryLearning.svelte";
import TeamQualifications from "#lib/components/TeamQualifications.svelte";
  import EquipmentPanel from "#lib/components/EquipmentPanel.svelte";
  import MyCredentials from "#lib/components/MyCredentials.svelte";
  import TeamPolicies from "#lib/components/TeamPolicies.svelte";
  import TeamEquipment from "#lib/components/TeamEquipment.svelte";
  import MyPayInformation from "#lib/components/MyPayInformation.svelte";
  import PayPosition from "#lib/components/PayPosition.svelte";
  import MyAllocations from "#lib/components/MyAllocations.svelte";
  import JobLevel from "#lib/components/JobLevel.svelte";
  import DeclaredSkills from "#lib/components/DeclaredSkills.svelte";
  import EmergencyContacts from "#lib/components/EmergencyContacts.svelte";
  import GroupsPanel from "#lib/components/GroupsPanel.svelte";
  import TeamAspirations from "#lib/components/TeamAspirations.svelte";
  import Aspirations from "#lib/components/Aspirations.svelte";
  import CareerHistory from "#lib/components/CareerHistory.svelte";
  import FrameworkRolePanel from "#lib/components/FrameworkRolePanel.svelte";
  import { l, t, tf } from "#lib/i18n.svelte.js";
  import { createLoader } from "#lib/loader.svelte.js";

  type Org = { pid: string; organization_ref: string; worker_pid: string | null; employed: boolean };
  const memberships = $derived(((page.data.organizations ?? []) as Org[]).filter((m) => m.worker_pid));

  let chosen = $state("");
  const workerPid = $derived(chosen || memberships[0]?.worker_pid || "");

  // Every record here is the person's own; the calls name the chosen one (WPM-D269).
  const mine = true;

  // Controls that only HR can use are shown only to someone who can (WPM-T761).
  let access = $state<WorkerAccess>({ write: false, manage: false });
  $effect(() => {
    const asked = workerPid;
    access = { write: false, manage: false };
    if (asked) void workerAccess(asked).then((found) => { if (asked === workerPid) access = found; });
  });

  const loader = createLoader(() => listSelectableFrameworks());
  const frameworks = $derived(loader.data ?? []);
  const error = $derived(loader.error);
  $effect(() => {
    void loader.load();
  });
  const available = (slug: string) => frameworks.find((f) => f.slug === slug);
</script>

<svelte:head><title>{tf("pages.me.page_title", { me: t("nav.me") })}</title></svelte:head>

<h1>{t("nav.me")}</h1>
<!-- What is required of me (WPM-R245): first on the page, so an employee finds mandatory training and certifications at once. -->
<p><a class="btn primary" href={l("/me/required")} data-testid="my-required-link">{t("required.link")}</a></p>
<p><a href={l("/me/payslips")} data-testid="my-payslips-link">{t("payslips.link")}</a></p>
<WaitingForYou />
<p><a href={l("/me/goals")} data-testid="my-goals-link">{t("goals.link")}</a></p>
<p><a href={l("/me/padr")} data-testid="my-padr-link">{t("padr.link")}</a></p>
<p><a href={l("/me/development")} data-testid="my-development-link">{t("economics.link")}</a></p>
<p><a href={l("/me/details")} data-testid="my-details-link">{t("details.link")}</a></p>
{#if error}<ErrorNote testid="error" message={error} />{/if}

{#if memberships.length === 0}
  <p class="muted" data-testid="no-worker">
    {t("pages.me.you_do_not_have_a_worker_record_in")}
  </p>
{:else}
  {#if memberships.length > 1}
    <p>
      <label>
        {t("pages.me.organization")}
        <select bind:value={chosen}>
          {#each memberships as m (m.pid)}<option value={m.worker_pid}>{m.organization_ref}</option>{/each}
        </select>
      </label>
    </p>
  {/if}
  <p>
    <a href={l(`/workers/${workerPid}#appraisals`)} data-testid="my-record-link">{t("ap.recordLink")}</a>
  </p>
  <p class="muted">
    {t("pages.me.say_what_you_do_now_in_each")}
  </p>
  {#if available("uk-gdad-pcf")?.available}
    <FrameworkRolePanel {workerPid} {mine} framework="uk-gdad-pcf" title={t("pages.me.uk_government_digital_and_data")} />
  {/if}
  {#if available("esco")?.available}
    <FrameworkRolePanel {workerPid} {mine} framework="esco" title={t("pages.me.esco_european_skills_competences")} />
  {/if}
  <CareerHistory {workerPid} {mine} />
  <Aspirations {workerPid} {mine} />
  <SkillGaps {workerPid} mine propose={proposeMyGoal} />
  <DeclaredSkills {workerPid} {mine} />
  <JobLevel {workerPid} />
  <PayPosition {workerPid} />
  <MyAllocations {workerPid} />
  <MyPayInformation {workerPid} />
  <MyPolicies {workerPid} />
  <MyMandatoryLearning {workerPid} />
  <MyQualifications {workerPid} {mine} canManage={access.manage} />
  <TeamMandatoryLearning {workerPid} />
  <TeamQualifications {workerPid} />
  <TeamPolicies {workerPid} />
  <TeamEquipment {workerPid} />
  <EquipmentPanel {workerPid} organizationRef={memberships.find((m) => m.worker_pid === workerPid)?.organization_ref ?? ""} />
  <MyCredentials {workerPid} />
  <ExpenseClaims {workerPid} {mine} />
  <!-- With several records, "My details" keeps them: this panel does not name a record, so it is the default one's. -->
  {#if memberships.length === 1}<EmergencyContacts {workerPid} mine />{/if}
  <Backups {workerPid} {mine} />
  <OnCall {workerPid} {mine} />
  <DottedLinePanel {workerPid} canWrite={access.write} />
  <GroupsPanel {workerPid} {mine} canManage={access.manage} />
  <TeamAspirations {workerPid} />
  {#if frameworks.length > 0 && !frameworks.some((f) => f.available)}
    <p class="muted">{t("pages.me.no_framework_has_been_loaded_yet")}</p>
  {/if}
{/if}

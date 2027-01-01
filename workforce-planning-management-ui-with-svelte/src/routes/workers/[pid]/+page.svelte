<script lang="ts">
  import { formatDate, formatDateRange, formatNumber } from "#lib/locale-format.js";
  import WellbeingPrompts from "#lib/components/worker/WellbeingPrompts.svelte";
  import Appraisals from "#lib/components/worker/Appraisals.svelte";
  import AdjustmentRequests from "#lib/components/worker/AdjustmentRequests.svelte";
  import ErgonomicAssessments from "#lib/components/worker/ErgonomicAssessments.svelte";
  import { errorText } from "#lib/write.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import { page } from "$app/state";
  import CalendarPanel from "#lib/components/CalendarPanel.svelte";
  import RoleGap from "#lib/components/RoleGap.svelte";
  import Mobility from "#lib/components/Mobility.svelte";
  import Backups from "#lib/components/Backups.svelte";
  import SkillGaps from "#lib/components/SkillGaps.svelte";
  import DottedLinePanel from "#lib/components/DottedLinePanel.svelte";
  import ExpenseClaims from "#lib/components/ExpenseClaims.svelte";
  import EquipmentPanel from "#lib/components/EquipmentPanel.svelte";
  import PayPosition from "#lib/components/PayPosition.svelte";
  import AssignmentsPanel from "#lib/components/AssignmentsPanel.svelte";
  import MyAllocations from "#lib/components/MyAllocations.svelte";
  import EngagementPanel from "#lib/components/EngagementPanel.svelte";
  import ConversionPanel from "#lib/components/ConversionPanel.svelte";
  import JobLevel from "#lib/components/JobLevel.svelte";
  import DeclaredSkills from "#lib/components/DeclaredSkills.svelte";
  import EmergencyContacts from "#lib/components/EmergencyContacts.svelte";
  import GroupsPanel from "#lib/components/GroupsPanel.svelte";
  import TeamAspirations from "#lib/components/TeamAspirations.svelte";
  import Aspirations from "#lib/components/Aspirations.svelte";
  import CareerHistory from "#lib/components/CareerHistory.svelte";
  import FrameworkRolePanel from "#lib/components/FrameworkRolePanel.svelte";
  import {
    listAdjustmentRequests,
    appraisalRequests,
    changeStatus,
    completeItem,
    workerPayslips,
    eraseWorker,
    workerAccess,
    workerWellbeingPrompts,
    getWorker,
    listAppraisals,
    listEntitlements,
    listErgonomicAssessments,
    listLeaveRequests,
    listNotifications,
    listOnboarding,
    listPulseSurveys,
    listReviews,
    listTraining,
    markNotificationRead,
    money,
    type AdjustmentRequest,
    type AppraisalRequest,
    type AppraisalSummary,
    type ErgonomicAssessment,
    type Notification,
    type PulseSurvey,
    type WellbeingPrompt,
    type WorkerAccess,
  } from "#lib/api/wpm.js";
  import { createSections, latestOnly, messageOf, section } from "#lib/loader.svelte.js";
  import { i18n, l, t, tf, tv } from "#lib/i18n.svelte.js";
  import { payslipAmount, type PayslipAmountField } from "#lib/withheld.js";
  import DataTable from "#lib/components/DataTable.svelte";
  import ReviewGoals from "#lib/components/ReviewGoals.svelte";
  import type {
    DataGridColumn,
    DataGridRow,
  } from "@lilydesignsystem/svelte-data-grid";
  import type {
    Worker,
    LeaveEntitlement,
    LeaveRequest,
    OnboardingItem,
    Payslip,
    Review,
    TrainingEnrollment,
  } from "#lib/api/types.js";

  let worker = $state<Worker | null>(null);
  let onboarding = $state<OnboardingItem[]>([]);
  let balances = $state<LeaveEntitlement[] | null>(null);
  let leave = $state<LeaveRequest[] | null>(null);
  let payslips = $state<Payslip[] | null>(null);
  let reviews = $state<Review[] | null>(null);
  let training = $state<TrainingEnrollment[] | null>(null);
  let wellbeing = $state<WellbeingPrompt[]>([]);
  let pulseSurveys = $state<PulseSurvey[]>([]);
  let appraisals = $state<AppraisalSummary[]>([]);
  let myRequests = $state<AppraisalRequest[]>([]);
  let notifications = $state<Notification[]>([]);
  let ergonomics = $state<ErgonomicAssessment[]>([]);
  let adjustments = $state<AdjustmentRequest[]>([]);
  let error = $state<string | null>(null);
  let actionError = $state<string | null>(null);

  const pid = $derived(page.params.pid ?? "");
  // The record is one of the signed-in person's own, so what they do here goes by `/me`, naming it (WPM-D269).
  const mine = $derived(
    ((page.data.organizations ?? []) as Array<{ worker_pid: string | null }>).some((m) => m.worker_pid === pid),
  );
  // Controls that only HR can use are shown only to someone who can (WPM-T761).
  let access = $state<WorkerAccess>({ write: false, manage: false });

  // A slow answer for the worker you just left never overwrites the one you are on, and a failed
  // secondary panel says so in its own place while the rest still shows (WPM-T260).
  const guard = latestOnly();
  let panelErrors = $state<Record<string, string>>({});

  const panels = createSections(
    {
      onboarding: section(() => listOnboarding(pid), (v) => (onboarding = v), () => []),
      balances: section(() => listEntitlements(pid), (v) => (balances = v), () => null),
      leave: section(() => listLeaveRequests(pid), (v) => (leave = v), () => null),
      payslips: section(() => workerPayslips(pid), (v) => (payslips = v), () => null),
      reviews: section(() => listReviews(pid), (v) => (reviews = v), () => null),
      training: section(() => listTraining(pid), (v) => (training = v), () => null),
      wellbeing: section(async () => (await workerWellbeingPrompts(pid)).prompts, (v) => (wellbeing = v), () => []),
      pulse: section(async () => (await listPulseSurveys()).filter((s) => s.open), (v) => (pulseSurveys = v), () => []),
      appraisals: section(() => listAppraisals(pid), (v) => (appraisals = v), () => []),
      requests: section(() => appraisalRequests(pid), (v) => (myRequests = v), () => []),
      notifications: section(() => listNotifications(pid), (v) => (notifications = v), () => []),
      ergonomics: section(() => listErgonomicAssessments(pid), (v) => (ergonomics = v), () => []),
      adjustments: section(() => listAdjustmentRequests(pid), (v) => (adjustments = v), () => []),
      access: section(() => workerAccess(pid), (v) => (access = v), () => ({ write: false, manage: false })),
    },
    (name, message) => {
      if (message === null) delete panelErrors[name];
      else panelErrors[name] = message;
    },
  );

  // The whole record: when the page opens, and after a change of status, which can change any of it. Every other action reads
  // again only the sections it can change (WPM-R328).
  async function load(refreshPanels = true) {
    const current = guard.begin();
    if (refreshPanels) panels.drop();
    try {
      const found = await getWorker(pid);
      if (!current()) return;
      worker = found;
      error = null;
    } catch (cause) {
      if (current()) error = messageOf(cause);
      return;
    }
    if (refreshPanels) await panels.refresh();
  }

  // Approval can record the decision on the engagement. Completion changes the
  // worker too, including the department when the permanent post specifies it.
  let engagementVersion = $state(0);
  async function conversionChanged(workerPid: string, move: "approve" | "abandon" | "done") {
    if (workerPid !== pid || move === "abandon") return;
    engagementVersion += 1;
    if (move === "done") await load(false);
  }

  // Another person: nothing of the one before is left on the page, not their name over buttons that act on this one, and not
  // what was typed for them in a panel.
  $effect(() => {
    if (!pid) return;
    worker = null;
    actionError = null;
    panels.reset();
    void load();
  });

  async function transition(to: string) {
    actionError = null;
    try {
      await changeStatus(pid, to);
      await load();
    } catch (cause) {
      actionError = errorText(cause);
    }
  }

  async function complete(itemPid: string) {
    actionError = null;
    try {
      await completeItem(itemPid);
      await panels.refresh("onboarding");
    } catch (cause) {
      actionError = errorText(cause);
    }
  }

  async function act(action: () => Promise<unknown>) {
    actionError = null;
    try {
      await action();
    } catch (cause) {
      actionError = errorText(cause);
    }
  }

  const balanceRow = (row: DataGridRow) => row as unknown as LeaveEntitlement;
  const balanceColumns = $derived<DataGridColumn[]>([
    {
      id: "kind",
      header: t("columns.typeYear"),
      sortable: true,
      accessor: (r) => `${tv(balanceRow(r).kind)} ${formatNumber(balanceRow(r).year, { useGrouping: false })}`,
    },
    {
      id: "remaining",
      header: t("columns.remaining"),
      sortable: true,
      accessor: (r) => balanceRow(r).entitled_days - balanceRow(r).used_days,
      format: (_v, r) =>
        `${formatNumber(balanceRow(r).entitled_days - balanceRow(r).used_days)} / ${formatNumber(balanceRow(r).entitled_days)} ${t("common.days")}`,
    },
  ]);
  const leaveColumns = $derived<DataGridColumn[]>([
    { id: "kind", header: t("columns.kind"), sortable: true, accessor: (r) => tv(String(r.kind)) },
    {
      id: "start_on",
      header: t("columns.dates"),
      sortable: true,
      format: (_v, r) =>
        `${formatDateRange(r.start_on as string, r.end_on as string)} (${formatNumber(r.days as number)} ${t("common.days")})`,
    },
    { id: "status", header: t("common.status"), sortable: true, cell: statusChip },
  ]);
  /** A payslip amount: the catalogue's word when it is withheld from this reader, never 0.00 (WPM-T723). */
  const payslipMoney = (slip: Payslip, field: PayslipAmountField) => {
    const minor = payslipAmount(slip, field);
    return minor === null ? t("pay.withheld") : money(minor, slip.currency, i18n.locale);
  };
  const payslipColumns = $derived<DataGridColumn[]>([
    {
      id: "gross_minor",
      header: t("pay.gross"),
      sortable: true,
      align: "end",
      // Sorts on the amount; a withheld one is missing, so it sorts last and is never 0 (WPM-D260).
      accessor: (r) => payslipAmount(r as unknown as Payslip, "gross_minor"),
      emptyValue: t("pay.withheld"),
      format: (_v, r) => payslipMoney(r as unknown as Payslip, "gross_minor"),
    },
    {
      id: "net_minor",
      header: t("pay.net"),
      sortable: true,
      align: "end",
      accessor: (r) => payslipAmount(r as unknown as Payslip, "net_minor"),
      emptyValue: t("pay.withheld"),
      format: (_v, r) => payslipMoney(r as unknown as Payslip, "net_minor"),
    },
  ]);
  const reviewColumns = $derived<DataGridColumn[]>([
    { id: "status", header: t("common.status"), sortable: true, cell: statusChip },
    { id: "rating", header: t("columns.rating"), sortable: true },
    { id: "content", header: t("columns.content"), format: (v) => (v == null ? "" : String(v)) },
  ]);
  const trainingColumns = $derived<DataGridColumn[]>([
    { id: "course_ref", header: t("columns.course"), sortable: true, cell: courseCell },
    { id: "status", header: t("common.status"), sortable: true, cell: statusChip },
    {
      id: "certificate_expires_on",
      header: t("columns.certificateExpires"),
      sortable: true,
      format: (v) => (v == null ? "" : formatDate(String(v))),
    },
  ]);
</script>

<svelte:head><title>{page.data.title}</title></svelte:head>

{#snippet courseCell({ row, value }: { row: DataGridRow; value: unknown })}
  {#if typeof row.lms_url === "string" && row.lms_url.startsWith("https://")}
    <a href={row.lms_url} target="_blank" rel="noopener noreferrer" title={t("pages.cpd.lms_open")}>{String(value)} ↗</a>
  {:else}
    {String(value)}
  {/if}
{/snippet}

{#snippet statusChip({ value }: { value: unknown })}
  <span class="chip">{tv(String(value))}</span>
{/snippet}

{#snippet panelError(name: string)}
  {#if panelErrors[name]}<ErrorNote testid="panel-error-{name}" prefixed message={panelErrors[name]} />{/if}
{/snippet}

{#if error}
  <ErrorNote testid="error" prefixed message={error} />
  <button type="button" data-testid="worker-retry" onclick={() => void load()}>{t("common.retry")}</button>
{:else if worker === null}
  <p>{t("common.loading")}</p>
{:else}
  <h1>{worker.display_name} <span class="muted">({worker.worker_number})</span></h1>
  <div class="panel" data-testid="facts">
    <p>
      {worker.job_title} · {worker.department} ·
      {#if worker.location}{worker.location} ·{/if}
      <span class={`chip status-${worker.status}`}>{tv(worker.status)}</span>
      {tf("pages.workersPid.fte", { fte_percent: worker.fte_percent })}
    </p>
    <p>
      {t("emp.salary")}:
      {#if worker.salary_minor === null}
        <span class="muted" data-testid="salary-masked">{t("common.masked")}</span>
      {:else}
        <span data-testid="salary">{money(worker.salary_minor, worker.salary_currency, i18n.locale)}</span>
      {/if}
    </p>
    {#if worker.status === "onboarding"}
      <button onclick={() => void transition("active")}>{tf("pages.workersPid.active", { actions: t("common.actions") })}</button>
    {/if}
    {#if actionError}
      <ErrorNote testid="action-error" message={actionError} />
    {/if}
    <p>
      <a href={`/api/proxy/workers/${pid}/subject-access`} target="_blank" rel="noreferrer" data-testid="subject-access">
        {t("emp.subjectAccess")}
      </a>
      {#if worker.status === "terminated" || worker.status === "retired"}
        <button
          data-testid="erase"
          onclick={() => {
            if (window.confirm(t("emp.eraseConfirm"))) {
              void act(async () => {
                await eraseWorker(pid);
                window.location.assign(l("/workers"));
              });
            }
          }}
        >{t("emp.erase")}</button>
      {/if}
    </p>
  </div>

  <WellbeingPrompts
    {pid}
    {mine}
    prompts={wellbeing}
    surveys={pulseSurveys}
    promptsError={panelErrors["wellbeing"] ?? null}
    pulseError={panelErrors["pulse"] ?? null}
    onchange={() => panels.refresh("wellbeing")}
    onfail={(message) => (actionError = message)}
  />

  {#if panelErrors["onboarding"]}
    <h2>{t("emp.onboarding")}</h2>
    {@render panelError("onboarding")}
  {/if}
  {#if onboarding.length}
    <h2>{t("emp.onboarding")}</h2>
    <ul class="panel">
      {#each onboarding as item (item.pid)}
        <li>
          {item.name}
          <span class="chip">{tv(item.status)}</span>
          {#if item.mandatory}<strong>·</strong>{/if}
          {#if item.status === "pending"}
            <button aria-label={tf("emp.completeNamed", { name: item.name })} onclick={() => void complete(item.pid)}>✓</button>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}

  <h2>{t("emp.balances")}</h2>
  {@render panelError("balances")}
  {#if balances}
    <DataTable
      label={t("emp.balances")}
      columns={balanceColumns}
      rows={balances as unknown as DataGridRow[]}
      rowId={(row) => String(row.pid)}
    />
  {/if}

  <h2>{t("wf.leaveRequests")}</h2>
  {@render panelError("leave")}
  {#if leave}
    <DataTable
      label={t("wf.leaveRequests")}
      columns={leaveColumns}
      rows={leave as unknown as DataGridRow[]}
      rowId={(row) => String(row.pid)}
    />
    <CalendarPanel
      testid="leave-calendar"
      label={t("calendar.leave")}
      events={leave.map((r) => ({ id: r.pid, start: r.start_on, end: r.end_on, title: tv(r.kind), values: { status: tv(r.status) } }))}
      fields={[{ id: "status", header: t("common.status") }]}
    />
  {/if}

  <h2>{t("emp.payslips")}</h2>
  {@render panelError("payslips")}
  {#if payslips}
    <DataTable
      label={t("emp.payslips")}
      columns={payslipColumns}
      rows={payslips as unknown as DataGridRow[]}
      rowId={(row) => String(row.pid)}
    />
  {/if}

  {#if panelErrors["notifications"]}
    <h2>{t("emp.notifications")}</h2>
    {@render panelError("notifications")}
  {/if}
  {#if notifications.length}
    <h2>{t("emp.notifications")}</h2>
    <ul class="panel" data-testid="notifications">
      {#each notifications as notification (notification.pid)}
        <li>
          {notification.body}
          {#if notification.read_at === null}
            <button onclick={() => void act(async () => {
              await markNotificationRead(notification.pid);
              await panels.refresh("notifications");
            })}>
              {t("notif.markRead")}
            </button>
          {:else}
            <span class="muted">✓</span>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}

  <Appraisals
    {pid}
    {mine}
    canSetUp={access.write}
    {appraisals}
    requests={myRequests}
    requestsError={panelErrors["requests"] ?? null}
    appraisalsError={panelErrors["appraisals"] ?? null}
    onchange={() => panels.refresh("appraisals", "requests", "notifications")}
    onfail={(message) => (actionError = message)}
  />

  <AdjustmentRequests
    {pid}
    {mine}
    canDecide={access.write}
    requests={adjustments}
    error={panelErrors["adjustments"] ?? null}
    onchange={() => panels.refresh("adjustments", "notifications")}
    onretry={() => panels.refresh("adjustments")}
  />

  <ErgonomicAssessments
    {pid}
    assessments={ergonomics}
    error={panelErrors["ergonomics"] ?? null}
    onchange={() => panels.refresh("ergonomics")}
    onfail={(message) => (actionError = message)}
  />

  <h2>{t("emp.reviews")}</h2>
  {@render panelError("reviews")}
  {#if reviews}
    <DataTable
      label={t("emp.reviews")}
      columns={reviewColumns}
      rows={reviews as unknown as DataGridRow[]}
      rowId={(row) => String(row.pid)}
    />
    <ReviewGoals {reviews} />
  {/if}

  <h2 id="training">{t("emp.training")}</h2>
  {@render panelError("training")}
  {#if training}
    <DataTable
      label={t("emp.training")}
      columns={trainingColumns}
      rows={training as unknown as DataGridRow[]}
      rowId={(row) => String(row.pid)}
    />
  {/if}
  <RoleGap workerPid={worker.pid} />
  <Mobility workerPid={worker.pid} {mine} />
  <FrameworkRolePanel
    workerPid={worker.pid}
    framework="uk-gdad-pcf"
    title={t("pages.workersPid.role_and_skills_uk_gdad_pcf")}
    actingFor={mine ? undefined : worker.display_name}
    {mine}
  />
  <FrameworkRolePanel
    workerPid={worker.pid}
    framework="esco"
    title={t("pages.workersPid.role_and_skills_esco")}
    actingFor={mine ? undefined : worker.display_name}
    {mine}
  />
  <CareerHistory workerPid={worker.pid} {mine} />
  <Aspirations workerPid={worker.pid} {mine} />
  <SkillGaps workerPid={worker.pid} />
  {#key engagementVersion}
    <EngagementPanel workerPid={worker.pid} />
  {/key}
  <ConversionPanel
    workerNumber={worker.worker_number}
    ondecision={conversionChanged}
    workerPid={worker.pid}
    employmentType={worker.employment_type}
    terminated={worker.terminated_on !== null}
    own={mine}
  />
  <DeclaredSkills workerPid={worker.pid} {mine} />
  <JobLevel workerPid={worker.pid} />
  <PayPosition workerPid={worker.pid} />
  <AssignmentsPanel workerPid={worker.pid} canWrite={access.write} />
  <MyAllocations workerPid={worker.pid} />
  <EquipmentPanel workerPid={worker.pid} organizationRef={worker.organization_ref} />
  <ExpenseClaims workerPid={worker.pid} {mine} />
  <EmergencyContacts workerPid={worker.pid} />
  <Backups workerPid={worker.pid} {mine} />
  <DottedLinePanel workerPid={worker.pid} canWrite={access.write} />
  <GroupsPanel workerPid={worker.pid} {mine} canManage={access.manage} />
  <TeamAspirations workerPid={worker.pid} />
{/if}

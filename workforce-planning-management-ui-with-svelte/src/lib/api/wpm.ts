// Typed WPM API surface over the BFF proxy, plus the family `money()`
// formatter. Paths mirror the service routes one-to-one — the
// Playwright suite stubs these exact paths, so drift fails loudly.

import {
  api,
  apiBodyPage,
  apiPage,
  apiWithHeader,
  type Page,
} from "#lib/api/client.js";
import type { paths } from "./schema";

/**
 * What the service answers with on success, as the OpenAPI document states it (`schema.d.ts` is
 * generated from `openapi.json`, which the service's own test keeps current): the JSON body, or
 * `null` when the answer has no body. An operation the document does not describe yet is `unknown`.
 */
type Answer<
  P extends keyof paths,
  M extends keyof paths[P],
> = paths[P][M] extends {
  responses: { 200: { content: { "application/json": infer Body } } };
}
  ? Body
  : null;
import type {
  Application,
  BenefitNotDeducted,
  WorkerAllocations,
  JobLevelFramework,
  RoleGrade,
  WorkerJobLevel,
  JobLevelFrameworkSummary,
  PayLookup,
  ExpenseClaim,
  ExpenseClaimSummary,
  ExpenseItem,
  WorkerPayPosition,
  PayScale,
  PayScaleSummary,
  Benchmark,
  Announcement,
  Backup,
  HandoverAction,
  HeldItem,
  Movement,
  MovementItem,
  ComparisonRow,
  Cover,
  RotaSummary,
  RotaView,
  SkillCourse,
  SkillGap,
  TrainingDemand,
  TrainingPlan,
  SwapRequest,
  WorkforceSkillGap,
  DirectoryEntry,
  EmergencyContact,
  Worker,
  LeaveEntitlement,
  LeaveRequest,
  PendingLeave,
  MyOrganization,
  OnboardingItem,
  OrgNode,
  Payslip,
  LearningRollupRow,
  MinimumWageCheck,
  OvertimeCheck,
  PayrollComplianceSummary,
  InjuryRecord,
  CoverageRecord,
  MyLearningRow,
  QualificationList,
  TeamLearningPerson,
  TeamQualificationPerson,
  QueuedQualification,
  QualificationRequirement,
  QualificationRollupRow,
  PayrollLeftOff,
  PayrollRun,
  Ratio,
  Requisition,
  Review,
  SuccessionEntry,
  TrainingEnrollment,
} from "#lib/api/types.js";

type FetchLike = { fetch?: typeof fetch };

/**
 * The query string of a paged list: the filters that are set, then `limit` and the `cursor` the last page gave (the first
 * page sends none). The cursor is signed over the path and these filters, so the next page must send the same filters.
 */
function pageQuery(
  filters: Record<string, string | undefined>,
  limit?: number,
  cursor?: string | null,
): string {
  const query = new URLSearchParams();
  for (const [name, value] of Object.entries(filters)) {
    if (value) query.set(name, value);
  }
  if (limit !== undefined) query.set("limit", String(limit));
  if (cursor) query.set("cursor", cursor);
  const qs = query.toString();
  return qs ? `?${qs}` : "";
}

// Money is formatted in one place, `src/lib/money.ts`: the currency's own minor-unit exponent and the
// reader's locale (WPM-T373). Re-exported here so `money()` stays beside the API it formats.
export { money, moneyWhole } from "#lib/money.js";

/**
 * The signed-in caller's own organization memberships — every org
 * they belong to, at once (no switcher). Empty when signed out.
 */
export function listMyOrganizations(
  init?: FetchLike,
): Promise<MyOrganization[]> {
  return api("/me/organizations", init);
}

/**
 * Every organization the caller can read, expanded through org
 * confederation: each membership's own organization plus every
 * transitive descendant. A flat list of refs, not membership rows —
 * a membership in a parent confederation yields one row from
 * {@link listMyOrganizations} but several entries here. Pages that
 * render one section per readable organization (`/org-chart`,
 * `/benchmarks`) use this, not `listMyOrganizations`.
 */
export function listMyOrganizationScope(init?: FetchLike): Promise<string[]> {
  return api("/me/organizations/scope", init);
}

/** One page of workers (the service serves 500 at most per call); `cursor` is the last page's `next`. */
export function listWorkersPage(
  opts: {
    department?: string;
    status?: string;
    limit?: number;
    cursor?: string | null;
  } = {},
  init?: FetchLike,
): Promise<Page<Worker>> {
  return apiPage(
    `/workers${pageQuery({ department: opts.department, status: opts.status }, opts.limit, opts.cursor)}`,
    init,
  );
}

/** Workers list (optionally filtered). */
export function listWorkers(
  filters?: { department?: string; status?: string },
  init?: FetchLike,
): Promise<Worker[]> {
  const params = new URLSearchParams();
  if (filters?.department) params.set("department", filters.department);
  if (filters?.status) params.set("status", filters.status);
  const qs = params.size ? `?${params}` : "";
  return api(`/workers${qs}`, init);
}

/** One worker. */
export function getWorker(pid: string, init?: FetchLike): Promise<Worker> {
  return api(`/workers/${pid}`, init);
}

/** One worker lifecycle transition. */
export function changeStatus(pid: string, to: string): Promise<Worker> {
  return api(`/workers/${pid}/status`, { method: "POST", body: { to } });
}

/**
 * One page of the employee directory: employed workers in the caller's organizations, ordered by name. `q` searches
 * name, title, department, location and manager; `cursor` is the last page's `next`, and must come with the
 * same search and department.
 */
export function employeeDirectoryPage(
  opts: {
    q?: string;
    department?: string;
    limit?: number;
    cursor?: string | null;
  } = {},
  init?: FetchLike,
): Promise<Page<DirectoryEntry>> {
  return apiPage(
    `/directory${pageQuery({ q: opts.q, department: opts.department }, opts.limit, opts.cursor)}`,
    init,
  );
}

/** The job-level ladders the service knows (Google technical levels, …). */
export function listJobLevelFrameworks(
  init?: FetchLike,
): Promise<JobLevelFrameworkSummary[]> {
  return api("/job-levels", init);
}

/** One job-level ladder with every level. */
export function getJobLevelFramework(
  id: string,
  init?: FetchLike,
): Promise<JobLevelFramework> {
  return api(`/job-levels/${id}`, init);
}

/** A worker's job level (worker and HR only), or `job_level: null`. */
export function getWorkerJobLevel(
  workerPid: string,
  init?: FetchLike,
): Promise<{ job_level: WorkerJobLevel | null; may_change?: boolean }> {
  return api(`/workers/${workerPid}/job-level`, init);
}

/** Set a worker's job level; `effective_on` defaults to today. */
export function setWorkerJobLevel(
  workerPid: string,
  body: { framework: string; level: string; effective_on?: string },
): Promise<{ job_level: WorkerJobLevel }> {
  return api(`/workers/${workerPid}/job-level`, { method: "PUT", body });
}

/** Clear a worker's job level. */
export function clearWorkerJobLevel(
  workerPid: string,
): Promise<Answer<"/api/workers/{pid}/job-level", "delete">> {
  return api(`/workers/${workerPid}/job-level`, { method: "DELETE" });
}

/** A worker's expense claims (the claimant, their manager and HR see these). */
export function listExpenseClaims(
  workerPid: string,
  init?: FetchLike,
): Promise<ExpenseClaimSummary[]> {
  return api(`/workers/${workerPid}/expense-claims`, init);
}

/** Start a draft expense claim. */
export function createExpenseClaim(
  workerPid: string,
  body: { title: string; currency: string; description?: string },
  mine = false,
): Promise<ExpenseClaimSummary> {
  return api(ownPath(workerPid, mine, "expense-claims"), {
    method: "POST",
    body,
  });
}

/** One page of the claims the caller may decide; `cursor` is the last page's `next`. */
export function expenseQueuePage(
  status: string | undefined,
  limit: number,
  cursor: string | null,
  init?: FetchLike,
): Promise<Page<ExpenseClaimSummary>> {
  return apiPage(
    `/expense-claims${pageQuery({ status }, limit, cursor)}`,
    init,
  );
}

/** Claims the caller may decide, by status (default `submitted`). */
export function expenseQueue(
  status?: string,
  init?: FetchLike,
): Promise<ExpenseClaimSummary[]> {
  const qs = status ? `?status=${encodeURIComponent(status)}` : "";
  return api(`/expense-claims${qs}`, init);
}

/** One claim in full, with what the caller may do. */
export function getExpenseClaim(
  pid: string,
  init?: FetchLike,
): Promise<ExpenseClaim> {
  return api(`/expense-claims/${pid}`, init);
}

/** Add an item to a draft claim. */
export function addExpenseItem(
  pid: string,
  body: {
    incurred_on: string;
    category: string;
    amount_minor: number;
    description?: string;
    receipt_ref?: string;
  },
  mine = false,
): Promise<Pick<ExpenseItem, "pid">> {
  return api(`${mine ? "/me" : ""}/expense-claims/${pid}/items`, {
    method: "POST",
    body,
  });
}

/** Remove an item from a draft claim. */
export function removeExpenseItem(
  itemPid: string,
  mine = false,
): Promise<Answer<"/api/expense-items/{pid}", "delete">> {
  return api(`${mine ? "/me" : ""}/expense-items/${itemPid}`, {
    method: "DELETE",
  });
}

/** The claimant moves their own claim: submits it, takes it back to a draft, or cancels it. */
export function moveMyExpenseClaim(
  pid: string,
  verb: "submit" | "withdraw" | "cancel",
): Promise<ExpenseClaimSummary> {
  return api(`/me/expense-claims/${pid}/${verb}`, { method: "POST" });
}

/** A move on a claim. Deciders approve, reject (with a note) or reimburse. */
export function moveExpenseClaim(
  pid: string,
  verb: "submit" | "withdraw" | "cancel" | "approve" | "reject" | "reimburse",
  body?: { note?: string; reimbursed_on?: string },
): Promise<ExpenseClaimSummary> {
  return api(`/expense-claims/${pid}/${verb}`, {
    method: "POST",
    body: body ?? {},
  });
}

/** A worker's band and step (worker and HR only), or `pay_position: null`. */
export function getWorkerPayPosition(
  workerPid: string,
  init?: FetchLike,
): Promise<{ pay_position: WorkerPayPosition | null; may_change?: boolean }> {
  return api(`/workers/${workerPid}/pay-position`, init);
}

/** Set a worker's band and step; `step_since` defaults to today. */
export function setWorkerPayPosition(
  workerPid: string,
  body: { scale: string; band: string; step: number; step_since?: string },
): Promise<{ pay_position: WorkerPayPosition }> {
  return api(`/workers/${workerPid}/pay-position`, { method: "PUT", body });
}

/** Clear a worker's pay position. */
export function clearWorkerPayPosition(
  workerPid: string,
): Promise<Answer<"/api/workers/{pid}/pay-position", "delete">> {
  return api(`/workers/${workerPid}/pay-position`, { method: "DELETE" });
}

/** A role profile's job level and pay band. */
export function getRoleGrade(
  profilePid: string,
  init?: FetchLike,
): Promise<RoleGrade> {
  return api(`/role-profiles/${profilePid}/grade`, init);
}

/** Set a role's grade: what is absent is cleared. */
export function setRoleGrade(
  profilePid: string,
  body: {
    job_level?: { framework: string; level: string };
    pay_band?: { scale: string; band: string };
  },
): Promise<RoleGrade> {
  return api(`/role-profiles/${profilePid}/grade`, { method: "PUT", body });
}

/** Clear a role's grade. */
export function clearRoleGrade(
  profilePid: string,
): Promise<Answer<"/api/role-profiles/{pid}/grade", "delete">> {
  return api(`/role-profiles/${profilePid}/grade`, { method: "DELETE" });
}

/** The pay scales the service knows (the national pay scale, …). */
export function listPayScales(init?: FetchLike): Promise<PayScaleSummary[]> {
  return api("/pay-scales", init);
}

/** One pay scale with every band, step and allowance. */
export function getPayScale(id: string, init?: FetchLike): Promise<PayScale> {
  return api(`/pay-scales/${id}`, init);
}

/**
 * Where a full-time-equivalent salary sits on a band, and/or whether a step up
 * is due. Stateless: the salary is sent, answered and forgotten.
 */
export function payPosition(
  id: string,
  query: {
    band: string;
    salary_minor?: number;
    step?: number;
    months_on_step?: number;
  },
  init?: FetchLike,
): Promise<PayLookup> {
  const params = new URLSearchParams({ band: query.band });
  if (query.salary_minor !== undefined)
    params.set("salary_minor", String(query.salary_minor));
  if (query.step !== undefined) params.set("step", String(query.step));
  if (query.months_on_step !== undefined)
    params.set("months_on_step", String(query.months_on_step));
  return api(`/pay-scales/${id}/position?${params}`, init);
}

/** The manager forest for one organization. */
export function orgChart(
  organization: string,
  init?: FetchLike,
): Promise<OrgNode[]> {
  return api(
    `/org-chart?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

/** How many people the organization has in all (the chart may draw only part). */
export function orgChartSize(
  organization: string,
  init?: FetchLike,
): Promise<{ people: number }> {
  return api(
    `/org-chart/size?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

/** Requisitions (optionally by status). */
export function listRequisitions(
  status?: string,
  init?: FetchLike,
): Promise<Requisition[]> {
  return api(`/requisitions${status ? `?status=${status}` : ""}`, init);
}

/** One page of requisitions (the service serves 500 at most per call); `cursor` is the last page's `next`. */
export function listRequisitionsPage(
  opts: { status?: string; limit?: number; cursor?: string | null } = {},
  init?: FetchLike,
): Promise<Page<Requisition>> {
  return apiPage(
    `/requisitions${pageQuery({ status: opts.status }, opts.limit, opts.cursor)}`,
    init,
  );
}

/** One requisition. */
export function getRequisition(
  pid: string,
  init?: FetchLike,
): Promise<Requisition> {
  return api(`/requisitions/${pid}`, init);
}

/** Open a requisition (draft). `basis` defaults to permanent; a fixed-term or contractor post needs a duration in calendar months. */
export function createRequisition(body: {
  organization_ref: string;
  department: string;
  job_title: string;
  headcount: number;
  basis?: string;
  expected_duration_months?: number;
  programme_ref?: string;
}): Promise<{ pid: string }> {
  return api("/requisitions", { method: "POST", body });
}

/** One requisition transition. */
export function requisitionStatus(
  pid: string,
  to: string,
): Promise<Requisition> {
  return api(`/requisitions/${pid}/status`, { method: "POST", body: { to } });
}

/** A requisition's applications. */
export function listApplications(
  pid: string,
  init?: FetchLike,
): Promise<Application[]> {
  return api(`/requisitions/${pid}/applications`, init);
}

/** One application stage transition. */
export function applicationStage(
  pid: string,
  body: {
    to: string;
    worker_number?: string;
    salary_minor?: number;
    salary_currency?: string;
  },
): Promise<{ pid: string; stage: string; worker_pid: string | null }> {
  return api(`/applications/${pid}/stage`, { method: "POST", body });
}

/** A worker's onboarding checklist. */
export function listOnboarding(
  pid: string,
  init?: FetchLike,
): Promise<OnboardingItem[]> {
  return api(`/workers/${pid}/onboarding`, init);
}

/** Complete one checklist item. */
export function completeItem(pid: string): Promise<OnboardingItem> {
  return api(`/onboarding-items/${pid}/complete`, { method: "POST" });
}

/** A worker's leave balances. */
export function listEntitlements(
  pid: string,
  init?: FetchLike,
): Promise<LeaveEntitlement[]> {
  return api(`/workers/${pid}/leave-entitlements`, init);
}

/** A worker's leave requests. */
export function listLeaveRequests(
  pid: string,
  init?: FetchLike,
): Promise<LeaveRequest[]> {
  return api(`/workers/${pid}/leave-requests`, init);
}

/** One page of leave requests across workers, `requested` by default; `cursor` is the last page's `next`. */
export function listLeaveRequestsPage(
  opts: { status?: string; limit?: number; cursor?: string | null } = {},
  init?: FetchLike,
): Promise<Page<PendingLeave>> {
  return apiPage(
    `/leave-requests${pageQuery({ status: opts.status }, opts.limit, opts.cursor)}`,
    init,
  );
}

/** Decide one leave request. */
export function decideLeave(
  pid: string,
  decision: "approve" | "reject" | "cancel",
): Promise<LeaveRequest> {
  return api(`/leave-requests/${pid}/${decision}`, { method: "POST" });
}

/** One shift on the board, with who is assigned to it. */
export interface ShiftRow {
  shift: {
    pid: string;
    department: string;
    starts_at: string;
    ends_at: string;
    required_headcount: number;
  };
  /**
   * `available` is false when the person cannot work the shift although still assigned (WPM-T711). The service sends
   * no reason and no dates, and none may be guessed or shown. Absent from an older service.
   */
  assignments: { pid: string; worker_pid: string; available?: boolean }[];
  /**
   * How the shift is covered: people assigned, those of them available, and the seats needed that no available person
   * holds. Absent from an older service.
   */
  cover?: { assigned: number; available: number; gap: number };
}

/**
 * One page of the rota (shifts + assignments; WPM-T710). `from` and `to` are calendar dates (the service reads them
 * as UTC days): every shift any part of which falls in them, one already under way included; either end may be left
 * out. `cursor` is the last page's `next`, and must come with the same filters.
 */
export function listShiftsPage(
  opts: {
    from?: string;
    to?: string;
    department?: string;
    limit?: number;
    cursor?: string | null;
  } = {},
  init?: FetchLike,
): Promise<Page<ShiftRow>> {
  return apiPage(
    `/shifts${pageQuery(
      { from: opts.from, to: opts.to, department: opts.department },
      opts.limit,
      opts.cursor,
    )}`,
    init,
  );
}

/** A worker's reviews. */
export function listReviews(pid: string, init?: FetchLike): Promise<Review[]> {
  return api(`/workers/${pid}/reviews`, init);
}

/** A worker's training enrolments. */
export function listTraining(
  pid: string,
  init?: FetchLike,
): Promise<TrainingEnrollment[]> {
  return api(`/workers/${pid}/training-enrollments`, init);
}

/** One page of the certificates expiring within the window, soonest first; `cursor` is the last page's `next`. */
export async function expiringTrainingPage(
  withinDays: number,
  limit?: number,
  cursor?: string | null,
  init?: FetchLike,
): Promise<Page<TrainingEnrollment>> {
  const { body, next } = await apiBodyPage<{ expiring: TrainingEnrollment[] }>(
    `/training/expiring${pageQuery({ within_days: String(withinDays) }, limit, cursor)}`,
    init,
  );
  return { items: body.expiring, next };
}

/** One page of succession plans with ranked candidates; `cursor` is the last page's `next`. */
export function listSuccessionPage(
  limit?: number,
  cursor?: string | null,
  init?: FetchLike,
): Promise<Page<SuccessionEntry>> {
  return apiPage(`/succession-plans${pageQuery({}, limit, cursor)}`, init);
}

/** The succession gap report. */
export function successionGaps(
  opts: { organization?: string } = {},
  init?: FetchLike,
): Promise<{ gaps: SuccessionEntry["plan"][] }> {
  const qs = opts.organization
    ? `?${new URLSearchParams({ organization: opts.organization })}`
    : "";
  return api(`/succession-plans/gaps${qs}`, init);
}

/** One page of payroll runs; `cursor` is the last page's `next`. */
export function listRunsPage(
  limit: number,
  cursor: string | null,
  init?: FetchLike,
): Promise<Page<PayrollRun>> {
  return apiPage(`/payroll-runs${pageQuery({}, limit, cursor)}`, init);
}

/** Payroll runs. */
export function listRuns(init?: FetchLike): Promise<PayrollRun[]> {
  return api("/payroll-runs", init);
}

/** One payroll run. */
export function getRun(pid: string, init?: FetchLike): Promise<PayrollRun> {
  return api(`/payroll-runs/${pid}`, init);
}

/** A calculation can be paged, or a lost reply can be acknowledged without a body to replay. */
type Calculation = {
  pid: string;
  revision: string;
  status: "calculated";
  payslips: number;
  left_off: PayrollLeftOff[] | null;
  benefits_not_deducted: BenefitNotDeducted[] | null;
};
export function runAction(
  pid: string,
  ...args: ["approve", string] | ["calculate" | "pay" | "reopen"]
): Promise<PayrollRun | Calculation | { committed: true; detail: string }> {
  const [action, revision] = args;
  return api(`/payroll-runs/${pid}/${action}${pageQuery({ revision })}`, {
    method: "POST",
  });
}

/** A calculation revision belongs to the payslips actually read, including an empty list. */
export function runPayslips(pid: string, init?: FetchLike) {
  return apiWithHeader<Payslip[]>(
    `/payroll-runs/${pid}/payslips`,
    "payroll-revision",
    init,
  );
}

export function payrollExceptions(
  pid: string,
  revision: string,
  limit: number,
  cursor: string | null,
): Promise<Page<PayrollLeftOff | BenefitNotDeducted>> {
  return apiPage(
    `/payroll-runs/${pid}/exceptions${pageQuery({ revision }, limit, cursor)}`,
  );
}

/** The advisory minimum-wage check of a run. HR and payroll only; audited with counts, so ask for it on purpose. */
export function minimumWageCheck(
  pid: string,
  init?: FetchLike,
): Promise<MinimumWageCheck> {
  return api(`/payroll-runs/${pid}/minimum-wage-check`, init);
}

/** The advisory statutory-overtime check of a run. HR and payroll only; audited with counts, so ask for it on purpose. */
export function overtimeCheck(
  pid: string,
  init?: FetchLike,
): Promise<OvertimeCheck> {
  return api(`/payroll-runs/${pid}/overtime-check`, init);
}

/** One page of finalised payroll runs for a payroll compliance inspector (WPM-R316): no approver, no notes. */
export function listComplianceRunsPage(
  limit: number,
  cursor: string | null,
  init?: FetchLike,
): Promise<Page<PayrollRun>> {
  return apiPage(
    `/payroll-compliance/runs${pageQuery({}, limit, cursor)}`,
    init,
  );
}

/** One finalised run's anonymous compliance summary (WPM-R316): counts only, small groups withheld; audited. */
export function complianceSummary(
  pid: string,
  init?: FetchLike,
): Promise<PayrollComplianceSummary> {
  return api(`/payroll-compliance/runs/${pid}`, init);
}

/** One person's status against each statutory and mandatory requirement in force. The person and HR. */
export function workerMandatoryLearning(
  pid: string,
  init?: FetchLike,
): Promise<{
  worker_pid: string;
  as_of: string;
  requirements: MyLearningRow[];
}> {
  return api(`/workers/${pid}/mandatory-learning`, init);
}

/** For a manager: each person below them, by name, with their status against each requirement that applies. */
export function teamMandatoryLearning(
  pid: string,
  init?: FetchLike,
): Promise<{
  manager_pid: string;
  as_of: string;
  people: TeamLearningPerson[];
}> {
  return api(`/workers/${pid}/team-mandatory-learning`, init);
}

/** HR's queue: the qualifications people in the organization declared that nobody has verified, oldest first. */
export function unverifiedQualifications(
  organization: string,
  init?: FetchLike,
): Promise<{
  organization: string;
  as_of: string;
  queue: QueuedQualification[];
}> {
  return api(
    `/qualifications/unverified?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

/** For a manager: each person below them, by name, with their qualifications and the gap against their current role. */
export function teamQualifications(
  pid: string,
  init?: FetchLike,
): Promise<{
  manager_pid: string;
  as_of: string;
  people: TeamQualificationPerson[];
}> {
  return api(`/workers/${pid}/team-qualifications`, init);
}

/** The requirements in force for an organization (policy, not a person's record). */
export function listLearningRequirements(
  organization: string,
  init?: FetchLike,
): Promise<
  { pid: string; subject: string; basis: "statutory" | "mandatory" }[]
> {
  return api(
    `/learning-requirements?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

/** HR adds a requirement. A statutory one names its source. */
export function addLearningRequirement(body: {
  organization: string;
  subject: string;
  basis: string;
  source?: string;
  refresher_months?: number;
  /** This requirement's own due-soon window in calendar days (1 to 366); absent uses the deployment's. */
  due_soon_days?: number;
  staff_groups?: string[];
  /** Position numbers; a person who holds no numbered seat is `unknown` against these. */
  positions?: string[];
  job_roles?: string[];
  areas_of_work?: string[];
}): Promise<{ pid: string }> {
  return api("/learning-requirements", { method: "POST", body });
}

/** HR retires a requirement from today; its recorded completions are kept. */
export function retireLearningRequirement(
  pid: string,
): Promise<{ pid: string }> {
  return api(`/learning-requirements/${pid}/retire`, { method: "POST" });
}

/** HR records training done elsewhere. */
export function recordLearningCompletion(
  pid: string,
  body: { worker_pid: string; completed_on: string; source?: string },
): Promise<{ pid: string }> {
  return api(`/learning-requirements/${pid}/completions`, {
    method: "POST",
    body,
  });
}

/** HR: per requirement, counts per status and the rate in date, from the floor. Names no one. */
export function learningRollup(
  organization: string,
  init?: FetchLike,
  by?: "department" | "staff_group",
): Promise<{
  organization: string;
  as_of: string;
  floor: number;
  by: string | null;
  requirements: LearningRollupRow[];
}> {
  const group = by ? `&by=${by}` : "";
  return api(
    `/learning-requirements/rollup?organization=${encodeURIComponent(organization)}${group}`,
    init,
  );
}

/** One worker's payslips (self-service). */
export function workerPayslips(
  pid: string,
  init?: FetchLike,
): Promise<Payslip[]> {
  return api(`/workers/${pid}/payslips`, init);
}

/** Benchmarks. */
export function listBenchmarks(init?: FetchLike): Promise<Benchmark[]> {
  return api("/benchmarks", init);
}

/** The benchmark comparison (flags only). */
export function benchmarkComparison(
  organization: string,
  init?: FetchLike,
): Promise<{ organization: string; rows: ComparisonRow[] }> {
  return api(
    `/benchmarks/comparison?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

// ─── Learning & development ─────────────────────────────────────────

/** The skills catalog. */
export function listSkills(init?: FetchLike): Promise<
  Array<{
    pid: string;
    name: string;
    category: string;
    external_refs: Array<{
      framework: string;
      ref: string;
      label: string | null;
      version: string | null;
    }>;
  }>
> {
  return api("/skills", init);
}

/** Skill categories (mirror `rules::learning::SKILL_CATEGORIES`). */
export const SKILL_CATEGORIES = [
  "technical",
  "leadership",
  "compliance",
  "domain",
  "other",
] as const;

/** Rename and/or recategorise a skill. */
export function updateSkill(
  pid: string,
  body: { name?: string; category?: string },
): Promise<Answer<"/api/skills/{pid}", "put">> {
  return api(`/skills/${pid}`, { method: "PUT", body });
}

/** Where a skill is used, and whether it can be deleted. */
export function skillUsage(
  pid: string,
  init?: FetchLike,
): Promise<{
  declared_by: number;
  required_by_profiles: number;
  in_development_plans: number;
  in_initiatives: number;
  in_pools: number;
  in_courses: number;
  in_personal_records: number;
  total: number;
  deletable: boolean;
}> {
  return api(`/skills/${pid}/usage`, init);
}

/** Delete a skill nothing uses (the service refuses a skill in use). */
export function deleteSkill(
  pid: string,
): Promise<Answer<"/api/skills/{pid}", "delete">> {
  return api(`/skills/${pid}`, { method: "DELETE" });
}

/** Fold a skill into another, keeping the stronger statement. */
export function mergeSkill(
  pid: string,
  intoPid: string,
): Promise<{
  merged_into: string;
  records_moved: number;
  records_merged: number;
}> {
  return api(`/skills/${pid}/merge`, {
    method: "POST",
    body: { into_pid: intoPid },
  });
}

/** Keyword-rule category suggestions for skills still `other`. */
export function categorySuggestions(init?: FetchLike): Promise<{
  derivation: string;
  suggestions: Array<{
    pid: string;
    name: string;
    suggested: string;
    keyword: string;
  }>;
  unsuggested: number;
}> {
  return api("/skills/category-suggestions", init);
}

/** Apply the current suggestion to the chosen skills. */
export function applyCategorySuggestions(
  skillPids: string[],
): Promise<{ applied: number; skipped: number }> {
  return api("/skills/category-suggestions/apply", {
    method: "POST",
    body: { skill_pids: skillPids },
  });
}

/**
 * Where a person's own record is written: `/me` for the signed-in person, the worker's route for HR, which the reference policy
 * refuses to everyone else (WPM-T760). The functions below take `mine` for this. A person can have several records, so theirs says
 * which one is meant (WPM-D269); a route about one row (`/me/backups/{pid}`) needs no choice, for the row belongs to one record.
 */
const ownPath = (workerPid: string, mine: boolean, rest: string): string =>
  mine ? `/me/${rest}?worker=${workerPid}` : `/workers/${workerPid}/${rest}`;

/** Declare (upsert) a worker's proficiency in a skill (1-5). */
export function declareSkill(
  workerPid: string,
  body: {
    skill_pid: string;
    /** WPM's 1-5; may be left out when `framework` and `framework_level` are given. */
    proficiency?: number;
    target?: number;
    /** The framework the level was stated on (e.g. "sfia"), with its own level. */
    framework?: string;
    framework_level?: number;
  },
  mine = false,
): Promise<Answer<"/api/workers/{pid}/skills", "put">> {
  return api(ownPath(workerPid, mine, "skills"), { method: "PUT", body });
}

/** A worker's declared skills; a level stated on a framework's own scale carries it, the mapping and the framework's wording. */
export function listWorkerSkills(
  workerPid: string,
  init?: FetchLike,
): Promise<
  Array<{
    skill_pid: string;
    proficiency: number;
    target: number | null;
    assessed_on: string;
    source_framework: string | null;
    source_level: number | null;
    source_scale_max: number | null;
    /** Present when a framework level is stated. */
    source_framework_name?: string | null;
    mapping?: string;
    native_description?: string | null;
  }>
> {
  return api(`/workers/${workerPid}/skills`, init);
}

/** The per-department skills matrix + gaps. */
export function skillsMatrix(init?: FetchLike): Promise<{
  as_of: string;
  note: string;
  matrix: Array<{
    department: string;
    skill: string | null;
    workers: number;
    average_proficiency: number;
    below_target: number;
  }>;
  gaps: Array<{
    worker_pid: string;
    department: string;
    skill: string | null;
    proficiency: number;
    target: number | null;
  }>;
}> {
  return api("/learning/skills-matrix", init);
}

/** Per-department training analytics. */
export function trainingAnalytics(init?: FetchLike): Promise<{
  as_of: string;
  horizon: string;
  note: string;
  departments: Array<{
    department: string;
    by_status: Record<string, number>;
    completion_rate: Ratio;
    certs_expiring: number;
  }>;
}> {
  return api("/learning/training-analytics", init);
}

/** Learning paths with step counts. */
export function listPaths(
  init?: FetchLike,
): Promise<
  Array<{ pid: string; name: string; summary: string | null; steps: number }>
> {
  return api("/learning-paths", init);
}

/** One path's per-member honest progress. */
export function pathProgress(
  pathPid: string,
  init?: FetchLike,
): Promise<{
  as_of: string;
  path: { pid: string; name: string };
  steps: Array<{ course_ref: string; title: string; position: number }>;
  derivation: string;
  members: Array<{
    worker_pid: string;
    display_name: string | null;
    completed_steps: number;
    total_steps: number;
  }>;
}> {
  return api(`/learning-paths/${pathPid}/progress`, init);
}

/** Strategic skill depth: per skill and per category (capability analysis). */
export function capabilityAnalysis(
  thresholds?: { minProficiency?: number; minDepth?: number },
  init?: FetchLike,
): Promise<{
  derivation: string;
  thresholds: { min_proficiency: number; min_depth: number };
  headcount: number;
  skills_in_catalog: number;
  adequately_covered: Ratio | null;
  by_category: Record<string, Record<string, number>>;
  skills: Array<{
    skill: string;
    category: string;
    declared_by: number;
    proficient: number;
    proficient_departments: number;
    proficient_share: Ratio | null;
    status: "undeclared" | "no_proficient" | "thin" | "adequate";
  }>;
}> {
  const query = new URLSearchParams();
  if (thresholds?.minProficiency) {
    query.set("min_proficiency", String(thresholds.minProficiency));
  }
  if (thresholds?.minDepth) query.set("min_depth", String(thresholds.minDepth));
  const qs = query.toString();
  return api(
    `/workforce-intelligence/capability-analysis${qs ? `?${qs}` : ""}`,
    init,
  );
}

/** Role profiles (what a role requires): list, optionally one framework's. */
export function listRoleProfiles(
  framework?: string,
  init?: FetchLike,
): Promise<
  Array<{
    pid: string;
    job_title: string;
    description: string | null;
    source_ref: string | null;
    requirement_count: number;
    framework: string | null;
    profession: string | null;
    role_name: string | null;
    level_name: string | null;
    level_order: number | null;
    management_track: boolean;
  }>
> {
  const qs = framework ? `?framework=${encodeURIComponent(framework)}` : "";
  return api(`/role-profiles${qs}`, init);
}

/** Frameworks role profiles were imported from, with attribution. */
export function listFrameworks(init?: FetchLike): Promise<
  Array<{
    slug: string;
    name: string;
    source_url: string | null;
    licence: string | null;
    attribution: string | null;
    scale_max: number;
    scale_labels: string | null;
    imported_on: string;
    note: string | null;
    profiles: number;
    roles: number;
  }>
> {
  return api("/capability-frameworks", init);
}

/** What changes going up a level in the same role of the same framework. */
export function roleProgression(
  pid: string,
  init?: FetchLike,
): Promise<{
  profile: { pid: string; job_title: string; level_order: number } | string;
  next: Array<{
    pid: string;
    job_title: string;
    level_order: number;
    management_track: boolean;
    added: Array<{ skill: string; min_proficiency: number }>;
    raised: Array<{ skill: string; from: number; to: number }>;
    unchanged: number;
    dropped: string[];
  }>;
}> {
  return api(`/role-profiles/${pid}/progression`, init);
}

/** A role profile with its required skills, critical first. */
export function getRoleProfile(
  pid: string,
  init?: FetchLike,
): Promise<{
  pid: string;
  job_title: string;
  description: string | null;
  source_ref: string | null;
  framework: {
    slug: string;
    name: string;
    licence: string | null;
    attribution: string | null;
    scale_max: number;
    scale_labels: string | null;
    note: string | null;
  } | null;
  profession: string | null;
  role_name: string | null;
  level_name: string | null;
  level_order: number | null;
  management_track: boolean;
  requirements: Array<{
    skill_pid: string;
    skill: string | null;
    category: string | null;
    min_proficiency: number;
    importance: "critical" | "important" | "useful";
    note: string | null;
    source_framework: string | null;
    source_framework_name: string | null;
    source_level: number | null;
    source_scale_max: number | null;
    /** How the framework level is counted on WPM's 1-5; null when none is stated. */
    mapping: string | null;
    /** The framework's own wording at that level, when WPM holds it. */
    native_description: string | null;
  }>;
}> {
  return api(`/role-profiles/${pid}`, init);
}

/** Create a role profile for a job title. */
export function createRoleProfile(body: {
  job_title: string;
  description?: string;
  source_ref?: string;
}): Promise<{ pid: string }> {
  return api("/role-profiles", { method: "POST", body });
}

/** Require a skill at a minimum proficiency (1-5); upsert. */
export function setRoleRequirement(
  profilePid: string,
  body: {
    skill_pid: string;
    /** WPM's 1-5; may be left out when `framework` and `framework_level` are given. */
    min_proficiency?: number;
    importance: string;
    note?: string;
    framework?: string;
    framework_level?: number;
  },
): Promise<Answer<"/api/role-profiles/{pid}/requirements", "put">> {
  return api(`/role-profiles/${profilePid}/requirements`, {
    method: "PUT",
    body,
  });
}

/** Drop a requirement from a role profile. */
export function removeRoleRequirement(
  profilePid: string,
  skillPid: string,
): Promise<
  Answer<"/api/role-profiles/{pid}/requirements/{skill_pid}", "delete">
> {
  return api(`/role-profiles/${profilePid}/requirements/${skillPid}`, {
    method: "DELETE",
  });
}

/** CPD requirement units / entry categories (mirror `rules::cpd`). */
export const CPD_UNITS = ["hours", "points"] as const;
export const CPD_CATEGORIES = [
  "course",
  "conference",
  "reading",
  "mentoring",
  "on_the_job",
  "self_study",
  "other",
] as const;

/** CPD requirements (hours or points per period). */
export function listCpdRequirements(init?: FetchLike): Promise<
  Array<{
    pid: string;
    name: string;
    unit: string;
    required: number;
    period_start: string;
    period_end: string;
    job_title: string | null;
  }>
> {
  return api("/cpd-requirements", init);
}

/** Define a CPD requirement for a period. */
export function createCpdRequirement(body: {
  name: string;
  unit: string;
  required: number;
  period_start: string;
  period_end: string;
  job_title?: string;
}): Promise<{ pid: string }> {
  return api("/cpd-requirements", { method: "POST", body });
}

/** Correct a CPD requirement (its unit cannot change). */
export function updateCpdRequirement(
  pid: string,
  body: {
    name: string;
    unit: string;
    required: number;
    period_start: string;
    period_end: string;
    job_title?: string | null;
  },
): Promise<{ pid: string }> {
  return api(`/cpd-requirements/${pid}`, { method: "PUT", body });
}

/** Withdraw a CPD requirement; recorded entries are kept. */
export function withdrawCpdRequirement(
  pid: string,
): Promise<Answer<"/api/cpd-requirements/{pid}", "delete">> {
  return api(`/cpd-requirements/${pid}`, { method: "DELETE" });
}

/** A worker's CPD ledger. */
export function listCpdEntries(
  workerPid: string,
  init?: FetchLike,
): Promise<
  Array<{
    pid: string;
    entry_date: string;
    activity: string;
    category: string;
    unit: string;
    amount: number;
    evidence_note: string | null;
    evidence_url: string | null;
    source: string;
    /** The course in the learning system, when the deployer has set a link template (WPM-R138). */
    lms_url: string | null;
    verified_on: string | null;
    verified_by: string | null;
    /** The catalogue skill this entry developed, if named; a credential issued from it carries its ESCO and SFIA references. */
    skill_pid: string | null;
  }>
> {
  return api(`/workers/${workerPid}/cpd-entries`, init);
}

/** Record a CPD activity. */
export function createCpdEntry(
  workerPid: string,
  body: {
    entry_date: string;
    activity: string;
    category: string;
    unit: string;
    amount: number;
    evidence_note?: string;
    evidence_url?: string;
    skill_pid?: string;
  },
): Promise<{ pid: string }> {
  return api(`/workers/${workerPid}/cpd-entries`, { method: "POST", body });
}

/** Verify a CPD entry's evidence. */
export function verifyCpdEntry(
  pid: string,
): Promise<Answer<"/api/cpd-entries/{pid}/verify", "post">> {
  return api(`/cpd-entries/${pid}/verify`, { method: "POST" });
}

/** Recorded / verified vs each applicable requirement + registrations. */
export function cpdProgress(
  workerPid: string,
  init?: FetchLike,
): Promise<{
  derivation: string;
  worker_pid: string;
  requirements: Array<{
    requirement_pid: string;
    name: string;
    unit: string;
    period_start: string;
    period_end: string;
    required: number;
    recorded: number;
    verified: number;
    remaining: number;
    met: boolean;
    met_verified: boolean;
    /** Where the recorded amount stands against a straight line through the period (WPM-D92). */
    pace: {
      status: "met" | "not_started" | "on_track" | "behind" | "missed";
      days_left: number;
      needed_per_30_days: number | null;
      expected_by_today: number | null;
      basis: string;
    };
  }>;
  registrations: Array<{
    body: string;
    expires_on: string | null;
    /** An expiry status from the two recorded dates (WPM-T713), not a check against the regulator's register. */
    status: "not_started" | "no_expiry" | "valid" | "expiring" | "expired";
  }>;
}> {
  return api(`/workers/${workerPid}/cpd-progress`, init);
}

/** Aggregate CPD overview (no one named). */
export function cpdOverview(init?: FetchLike): Promise<{
  derivation: string;
  headcount: number;
  requirements: Array<{
    requirement_pid: string;
    name: string;
    unit: string;
    period_start: string;
    period_end: string;
    applicable_workers: number;
    met_recorded: {
      numerator: number;
      denominator: number;
      value: number;
    } | null;
    met_verified: {
      numerator: number;
      denominator: number;
      value: number;
    } | null;
  }>;
  registrations: { expiring: number; expired: number };
}> {
  return api("/cpd/overview", init);
}

/** The frameworks a person can choose a role in. */
export function listSelectableFrameworks(
  init?: FetchLike,
): Promise<
  Array<{ slug: string; name: string; roles: number; available: boolean }>
> {
  return api("/frameworks/selectable", init);
}

/** A person's current role in a framework. */
export type FrameworkRole = {
  framework: string;
  role_label: string;
  role_profile_pid: string | null;
  occupation_uri: string | null;
  selected_on: string;
};

/** The worker's current role in each framework they have chosen one in. */
export function listFrameworkRoles(
  workerPid: string,
  init?: FetchLike,
): Promise<FrameworkRole[]> {
  return api(`/workers/${workerPid}/framework-roles`, init);
}

/** Set my current role: a PCF role level or an ESCO occupation. */
export function setFrameworkRole(
  workerPid: string,
  framework: string,
  body: { role_profile_pid?: string; occupation_uri?: string },
  mine = false,
): Promise<FrameworkRole> {
  return api(ownPath(workerPid, mine, `framework-roles/${framework}`), {
    method: "PUT",
    body,
  });
}

/** Clear my role selection (declared skills stay). */
export function clearFrameworkRole(
  workerPid: string,
  framework: string,
  mine = false,
): Promise<Answer<"/api/workers/{pid}/framework-roles/{framework}", "delete">> {
  return api(ownPath(workerPid, mine, `framework-roles/${framework}`), {
    method: "DELETE",
  });
}

/** One skill of the selected role, with my declared level (WPM 1–5). */
export type FrameworkRoleSkill = {
  ref: string;
  label: string | null;
  declared: number | null;
  /** PCF only: what the role level expects (WPM scale) and the framework's own. */
  role_expects?: number;
  framework_level?: number | null;
  framework_scale_max?: number | null;
  importance?: string;
  wording?: string | null;
  /** ESCO only. */
  relation?: "essential" | "optional";
  skill_type?: string | null;
};

/** The selected role's skills with what I have already declared. */
export function frameworkRoleSkills(
  workerPid: string,
  framework: string,
  init?: FetchLike,
): Promise<{
  framework: string;
  role: FrameworkRole;
  skills: FrameworkRoleSkill[];
}> {
  return api(`/workers/${workerPid}/framework-roles/${framework}/skills`, init);
}

/** Select the skills I have at my own 1–5 level (`null` deselects). */
export function setFrameworkSkills(
  workerPid: string,
  framework: string,
  selections: Array<{ ref: string; proficiency: number | null }>,
  mine = false,
): Promise<{
  declared: number;
  removed: number;
  skills_created: number;
  skills_linked: number;
}> {
  return api(ownPath(workerPid, mine, `framework-roles/${framework}/skills`), {
    method: "PUT",
    body: { selections },
  });
}

/** One role a person has held (or holds) in a framework. */
export type RoleHistoryRow = FrameworkRole & {
  pid: string;
  started_at: string;
  ended_at: string | null;
  current: boolean;
  recorded_by: string | null;
  on_behalf: boolean;
};

/** Every role held in a framework (or all), newest first. */
export function roleHistory(
  workerPid: string,
  framework?: string,
  init?: FetchLike,
): Promise<RoleHistoryRow[]> {
  const qs = framework ? `?framework=${framework}` : "";
  return api(`/workers/${workerPid}/role-history${qs}`, init);
}

/** Record a role held in the past, with its dates (inclusive days). */
export function addPastRole(
  workerPid: string,
  framework: string,
  body: {
    role_profile_pid?: string;
    occupation_uri?: string;
    started_on: string;
    ended_on: string;
  },
  mine = false,
): Promise<
  Answer<"/api/workers/{pid}/framework-roles/{framework}/past", "post">
> {
  return api(ownPath(workerPid, mine, `framework-roles/${framework}/past`), {
    method: "POST",
    body,
  });
}

/** One interval a skill was held at a level. */
export type SkillHistoryRow = {
  pid: string;
  skill_pid: string;
  skill: string | null;
  proficiency: number;
  started_at: string;
  ended_at: string | null;
  current: boolean;
  source: string;
  recorded_by: string | null;
  on_behalf: boolean;
};

/** The timeline of skill levels. */
export function skillHistory(
  workerPid: string,
  skillPid?: string,
  init?: FetchLike,
): Promise<SkillHistoryRow[]> {
  const qs = skillPid ? `?skill_pid=${skillPid}` : "";
  return api(`/workers/${workerPid}/skill-history${qs}`, init);
}

/** Record a skill level held in the past, with its dates. */
export function addPastSkill(
  workerPid: string,
  body: {
    skill_pid: string;
    proficiency: number;
    started_on: string;
    ended_on: string;
  },
  mine = false,
): Promise<Answer<"/api/workers/{pid}/skill-history/past", "post">> {
  return api(ownPath(workerPid, mine, "skill-history/past"), {
    method: "POST",
    body,
  });
}

/** Skills, levels and roles held at the end of a date. */
export function skillsAsOf(
  workerPid: string,
  at: string,
  init?: FetchLike,
): Promise<{
  at: string;
  roles: Array<{ framework: string; role_label: string }>;
  skills: Array<{
    skill_pid: string;
    skill: string | null;
    proficiency: number;
  }>;
}> {
  return api(`/workers/${workerPid}/skills-as-of?at=${at}`, init);
}

/** Aspiration vocabularies (mirror `rules::career`). */
export const ASPIRATION_HORIZONS = [
  "within_1y",
  "one_to_three_years",
  "beyond",
  "someday",
] as const;
export const ASPIRATION_STATUSES = [
  "idea",
  "planned",
  "in_progress",
  "achieved",
  "dropped",
] as const;

/** Who may see an aspiration: just the person, their management chain, or anyone who can view the record. */
export const VISIBILITIES = ["private", "manager", "everyone"] as const;
export type Visibility = (typeof VISIBILITIES)[number];

/** One aspiration, learning goal, or growth idea. */
export type Aspiration = {
  pid: string;
  kind: "role" | "skill";
  framework: string | null;
  role_label: string | null;
  skill: string | null;
  target_level: number | null;
  horizon: string;
  status: string;
  note: string | null;
  visibility: Visibility;
  recorded_by: string | null;
  on_behalf: boolean;
  progress: Record<string, unknown> | null;
};

/** Aspirations and growth ideas; private unless shared. */
export function listAspirations(
  workerPid: string,
  init?: FetchLike,
): Promise<{
  viewer: "person" | "manager" | "other";
  viewer_is_the_person: boolean;
  aspirations: Aspiration[];
}> {
  return api(`/workers/${workerPid}/aspirations`, init);
}

/** Record a future role or skill target. */
export function addAspiration(
  workerPid: string,
  body: {
    kind: "role" | "skill";
    framework_slug?: string;
    role_profile_pid?: string;
    occupation_uri?: string;
    skill_pid?: string;
    target_level?: number;
    horizon: string;
    status?: string;
    note?: string;
    visibility?: Visibility;
  },
  mine = false,
): Promise<{ pid: string }> {
  return api(ownPath(workerPid, mine, "aspirations"), {
    method: "POST",
    body,
  });
}

/** Update status, horizon, target, note, or sharing. */
export function updateAspiration(
  pid: string,
  body: {
    status?: string;
    horizon?: string;
    target_level?: number;
    note?: string;
    visibility?: Visibility;
  },
  mine = false,
): Promise<Answer<"/api/aspirations/{pid}", "put">> {
  return api(`${mine ? "/me" : ""}/aspirations/${pid}`, {
    method: "PUT",
    body,
  });
}

/** One person in a reporting line. */
export type OrgPerson = {
  pid: string;
  display_name: string;
  job_title: string;
  department: string;
};

/** The management chain above a worker, nearest first (level 1 = direct manager). */
export function upline(
  workerPid: string,
  init?: FetchLike,
): Promise<{
  worker: OrgPerson;
  upline: Array<OrgPerson & { level: number; direct_manager: boolean }>;
}> {
  return api(`/workers/${workerPid}/upline`, init);
}

/** Everyone below a manager: direct reports (depth 1) and indirect reports. */
export function downline(
  workerPid: string,
  init?: FetchLike,
): Promise<{
  manager: OrgPerson;
  summary: { direct: number; indirect: number; total: number };
  downline: Array<
    OrgPerson & { depth: number; report_kind: "direct" | "indirect" }
  >;
}> {
  return api(`/workers/${workerPid}/downline`, init);
}

/** A manager's downline with the aspirations each person has shared with managers or everyone. */
export function downlineAspirations(
  workerPid: string,
  init?: FetchLike,
): Promise<{
  manager: { pid: string; display_name: string };
  viewer: "manager" | "other";
  team: Array<{
    worker_pid: string;
    display_name: string;
    job_title: string;
    department: string;
    depth: number;
    direct_report: boolean;
    aspirations: Aspiration[];
  }>;
}> {
  return api(`/workers/${workerPid}/downline-aspirations`, init);
}

/** The states of a position (WPM-R152). */
export const POSITION_STATES = [
  "planned",
  "approved",
  "open",
  "filled",
  "frozen",
  "abolished",
] as const;

/** The overtime statuses a person may record for a position (WPM-D157); `unknown` until someone does. */
export const OVERTIME_STATUSES = ["unknown", "exempt", "non_exempt"] as const;

/** A position: a budgeted seat (WPM-R152). `holder_worker_pid` is shown to HR only; others get `held`. */
export type Position = {
  pid: string;
  organization_ref: string;
  cost_centre: string;
  title: string;
  /** The number the post is known by in an establishment list; unique in the organization. */
  number?: string | null;
  budget_fte_percent: number;
  funding_kind: "core" | "time_limited" | "external" | "programme";
  funding_ends_on: string | null;
  programme_ref: string | null;
  state: (typeof POSITION_STATES)[number];
  /** A person's entry about statutory overtime; never inferred from duties. */
  overtime_status: (typeof OVERTIME_STATUSES)[number];
  holder_worker_pid?: string | null;
  held?: boolean;
  requisition_pid: string | null;
  demand_line_pid: string | null;
  /** HR's statement that the post is critical (WPM-D237); never derived from who holds it. */
  critical?: boolean;
  /** The grade: a reference to a published pay scale, never an amount (WPM-R255); null when none is recorded. */
  grade_scale?: string | null;
  grade_band?: string | null;
  grade_pay_point?: number | null;
};

/** An FTE figure in percent, or why there is none. */
export type PositionFte =
  | { status: "known"; percent: number }
  | { status: "unknown" }
  | { status: "withheld" };

/** One cost centre of the establishment. */
export type CostCentre = {
  cost_centre: string;
  positions: number;
  budgeted: PositionFte;
  held: PositionFte;
  vacant: PositionFte;
  over: PositionFte;
  frozen_vacant: PositionFte;
  by_state: Record<string, number>;
};

/** The establishment's figures under a band (`scale:band`) or a band and pay point (`scale:band:point`); `unknown` is ungraded. */
export type EstablishmentGroup = Omit<CostCentre, "cost_centre"> & {
  group: string;
};

/** A count, or `"withheld"` under the small-group floor. */
export type WithheldCount = number | "withheld";

/** The open vacancies of one group of posts by age (WPM-R288). */
export type VacancyGroup = {
  group: string;
  vacancies: WithheldCount;
  by_age: Record<string, WithheldCount>;
  start_unknown: WithheldCount;
  frozen: WithheldCount;
  frozen_without_review_date: WithheldCount;
  review_overdue: WithheldCount;
  abolished: number;
  withheld: boolean;
};

/** The continuity of a group of critical posts (WPM-R290); every figure is null when the group is withheld. */
export type CriticalGroup = {
  group: string;
  withheld: boolean;
  posts: number | null;
  tenures: number | null;
  days_held: number | null;
  days_empty: number | null;
  held_now: number | null;
  counted_partly: number | null;
};

/** A table of critical-post groups and their total. */
export type CriticalTable = { groups: CriticalGroup[]; total: CriticalGroup };

/** One tenure of a post's holder; `worker_pid` is null once the holder was erased. */
export type Tenure = {
  worker_pid: string | null;
  erased: boolean;
  started_on: string;
  start_known: boolean;
  ended_on: string | null;
};

/** The positions of an organization. */
export function listPositions(
  organization: string,
  init?: FetchLike,
): Promise<{ states: string[]; positions: Position[] }> {
  return api(
    `/positions?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

/** The establishment per cost centre: no holder in it. */
export function positionEstablishment(
  organization: string,
  init?: FetchLike,
): Promise<{
  small_group_floor: number | null;
  cost_centres: CostCentre[];
  bands?: EstablishmentGroup[];
  pay_points?: EstablishmentGroup[];
  derivation: string;
}> {
  return api(
    `/positions/establishment?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

/** Open vacancies by age, by cost centre and band and for the critical posts (`critical` is null when none is marked). */
export function positionVacancyAge(
  organization: string,
  init?: FetchLike,
): Promise<{
  small_group_floor: number | null;
  age_bands_days: string[];
  cost_centres: VacancyGroup[];
  bands: VacancyGroup[];
  critical: VacancyGroup | null;
  derivation: string;
}> {
  return api(
    `/positions/vacancy-age?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

/** The continuity of the critical posts over 36 months, by cost centre and by band; small groups withheld for everyone. */
export function criticalContinuity(
  organization: string,
  init?: FetchLike,
): Promise<{
  small_group_floor: number;
  window_months: number;
  cost_centres: CriticalTable;
  bands: CriticalTable;
  derivation: string;
}> {
  return api(
    `/positions/critical-continuity?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

/** One post's holder history and continuity (HR and other privileged callers only). */
export function positionHolders(
  pid: string,
  init?: FetchLike,
): Promise<{
  pid: string;
  holders: Tenure[];
  continuity: {
    window_from: string;
    counted_from: string;
    complete: boolean;
    tenures: number;
    days_held: number | null;
    days_empty: number | null;
  };
}> {
  return api(`/positions/${pid}/holders`, init);
}

/** Grade a seat against a published scale; a pay point is a step of the band. */
export function setPositionGrade(
  pid: string,
  body: { scale: string; band: string; pay_point?: number },
): Promise<{ pid: string }> {
  return api(`/positions/${pid}/grade`, { method: "PUT", body });
}

/** Clear a seat's grade; 404 when none is recorded. */
export function clearPositionGrade(pid: string): Promise<{ pid: string }> {
  return api(`/positions/${pid}/grade`, { method: "DELETE" });
}

/** Plan a seat; it starts `planned`. */
export function createPosition(body: {
  organization_ref: string;
  cost_centre: string;
  title: string;
  budget_fte_percent: number;
  funding_kind: string;
  funding_ends_on?: string;
  programme_ref?: string;
  overtime_status?: (typeof OVERTIME_STATUSES)[number];
  number?: string;
  critical?: boolean;
}): Promise<{ pid: string }> {
  return api("/positions", { method: "POST", body });
}

/** Move a position; the service refuses a move its facts do not allow and says which state it is in. */
export function movePosition(
  pid: string,
  to: string,
): Promise<{ pid: string; state: string }> {
  return api(`/positions/${pid}/status`, { method: "POST", body: { to } });
}

/** A group: community of practice, community of interest, or other. */
export type Group = {
  pid: string;
  organization_ref: string;
  /** `confederation`: a community spanning the organization and everything beneath it. */
  scope: "organization" | "confederation";
  name: string;
  kind: "practice" | "interest" | "other";
  description: string | null;
  members: number;
};

export const GROUP_KINDS = ["practice", "interest", "other"] as const;

/** Every group with its member count. */
export function listGroups(
  organization?: string,
  init?: FetchLike,
): Promise<Group[]> {
  const qs = organization
    ? `?organization_ref=${encodeURIComponent(organization)}`
    : "";
  return api(`/groups${qs}`, init);
}

/** Start a group. */
export function createGroup(body: {
  organization_ref: string;
  scope?: "organization" | "confederation";
  name: string;
  kind: string;
  description?: string;
}): Promise<{ pid: string }> {
  return api("/groups", { method: "POST", body });
}

/** Every group a worker is in (several at once is normal). */
export function workerGroups(
  workerPid: string,
  includePast = false,
  init?: FetchLike,
): Promise<{
  worker_pid: string;
  groups: Array<{
    group_pid: string;
    name: string;
    kind: string;
    role: string;
    joined_at: string;
    left_at: string | null;
    current: boolean;
    on_behalf: boolean;
  }>;
}> {
  return api(
    `/workers/${workerPid}/groups${includePast ? "?include_past=true" : ""}`,
    init,
  );
}

/** What a group knows, in aggregate; skills under the floor are withheld. */
export function groupSkills(
  groupPid: string,
  init?: FetchLike,
): Promise<{
  group: Group;
  floor: number;
  skills: Array<{
    skill_pid: string;
    skill: string | null;
    declared: number;
    coverage: number | null;
    levels: Record<"1" | "2" | "3" | "4" | "5", number>;
  }>;
  withheld_below_floor: number;
}> {
  return api(`/groups/${groupPid}/skills`, init);
}

/** The members of a group (leads first). */
export function groupMembers(
  groupPid: string,
  init?: FetchLike,
): Promise<{
  group: Group;
  members: Array<{
    worker_pid: string;
    display_name: string | null;
    job_title: string | null;
    role: string;
    joined_at: string;
    on_behalf: boolean;
  }>;
}> {
  return api(`/groups/${groupPid}/members`, init);
}

/** One end of a dotted-line relationship. */
export type DottedLink = OrgPerson & {
  note: string | null;
  started_at: string;
  ended_at: string | null;
  current: boolean;
  on_behalf: boolean;
};

/** A worker's dotted-line managers and dotted-line reports. */
export function dottedLine(
  workerPid: string,
  init?: FetchLike,
): Promise<{
  worker: OrgPerson;
  dotted_line_managers: DottedLink[];
  dotted_line_reports: DottedLink[];
}> {
  return api(`/workers/${workerPid}/dotted-line`, init);
}

/** Give a worker a dotted-line manager (anyone; several allowed). */
export function addDottedManager(
  workerPid: string,
  managerPid: string,
  note?: string,
): Promise<Answer<"/api/workers/{pid}/dotted-line-managers", "post">> {
  return api(`/workers/${workerPid}/dotted-line-managers`, {
    method: "POST",
    body: { manager_pid: managerPid, ...(note ? { note } : {}) },
  });
}

/** End a dotted-line relationship; it is kept as history. */
export function endDottedManager(
  workerPid: string,
  managerPid: string,
): Promise<
  Answer<"/api/workers/{pid}/dotted-line-managers/{manager_pid}", "delete">
> {
  return api(`/workers/${workerPid}/dotted-line-managers/${managerPid}`, {
    method: "DELETE",
  });
}

/** A worker's emergency contacts, first-to-call first (worker and HR only). */
export function listEmergencyContacts(
  workerPid: string,
  init?: FetchLike,
): Promise<EmergencyContact[]> {
  return api(`/workers/${workerPid}/emergency-contacts`, init);
}

/**
 * The signed-in person's own contacts. The worker routes above and below are for HR: the reference policy refuses them to the
 * person, whose own record is reached by `/me` (WPM-T756).
 */
export const myEmergencyContacts = {
  list: (workerPid: string, init?: FetchLike): Promise<EmergencyContact[]> =>
    api(ownPath(workerPid, true, "emergency-contacts"), init),
  add: (
    workerPid: string,
    contact: Parameters<typeof addEmergencyContact>[1],
  ): ReturnType<typeof addEmergencyContact> =>
    api(ownPath(workerPid, true, "emergency-contacts"), {
      method: "POST",
      body: contact,
    }),
  update: (
    pid: string,
    changes: Parameters<typeof updateEmergencyContact>[1],
  ): Promise<EmergencyContact> =>
    api(`/me/emergency-contacts/${pid}`, { method: "PUT", body: changes }),
  remove: (pid: string): ReturnType<typeof removeEmergencyContact> =>
    api(`/me/emergency-contacts/${pid}`, { method: "DELETE" }),
};

/** Add an emergency contact (up to five). */
export function addEmergencyContact(
  workerPid: string,
  contact: {
    name: string;
    relationship: string;
    phone: string;
    alt_phone?: string;
    email?: string;
    note?: string;
    priority?: number;
  },
): Promise<{ pid: string }> {
  return api(`/workers/${workerPid}/emergency-contacts`, {
    method: "POST",
    body: contact,
  });
}

/** Change an emergency contact. */
export function updateEmergencyContact(
  pid: string,
  changes: Partial<Omit<EmergencyContact, "pid" | "on_behalf">>,
): Promise<EmergencyContact> {
  return api(`/emergency-contacts/${pid}`, { method: "PUT", body: changes });
}

/** Remove an emergency contact. */
export function removeEmergencyContact(
  pid: string,
): Promise<Answer<"/api/emergency-contacts/{pid}", "delete">> {
  return api(`/emergency-contacts/${pid}`, { method: "DELETE" });
}

/** Who covers for a worker when they are out, in the order to ask. */
export function listBackups(
  workerPid: string,
  init?: FetchLike,
): Promise<Backup[]> {
  return api(`/workers/${workerPid}/backups`, init);
}

/** Name a backup (up to three), optionally for a dated window. */
export function addBackup(
  workerPid: string,
  backup: {
    backup_pid: string;
    priority?: number;
    starts_on?: string;
    ends_on?: string;
    note?: string;
  },
  mine = false,
): Promise<{ pid: string }> {
  return api(ownPath(workerPid, mine, "backups"), {
    method: "POST",
    body: backup,
  });
}

/** Stop naming a backup. */
export function removeBackup(
  pid: string,
  mine = false,
): Promise<Answer<"/api/backups/{pid}", "delete">> {
  return api(`${mine ? "/me" : ""}/backups/${pid}`, { method: "DELETE" });
}

/** Who covers for a worker on a day (default today). */
export function workerCover(
  workerPid: string,
  on?: string,
  init?: FetchLike,
): Promise<Cover> {
  return api(`/workers/${workerPid}/cover${on ? `?on=${on}` : ""}`, init);
}

/** The announcement feed: live posts, pinned first then newest. */
export function listAnnouncementsPage(
  options?: {
    limit?: number;
    cursor?: string | null;
    includeAll?: boolean;
    organization?: string;
    department?: string;
  },
  init?: FetchLike,
): Promise<Page<Announcement>> {
  const params = new URLSearchParams();
  if (options?.organization) params.set("organization", options.organization);
  if (options?.department) params.set("department", options.department);
  if (options?.includeAll) params.set("include", "all");
  if (options?.limit) params.set("limit", String(options.limit));
  if (options?.cursor) params.set("cursor", options.cursor);
  const qs = params.size ? `?${params}` : "";
  return apiPage(`/announcements${qs}`, init);
}

/** Post an announcement (organization editors). */
export function postAnnouncement(post: {
  organization_ref: string;
  title: string;
  body: string;
  pinned?: boolean;
  publish_on?: string;
  expires_on?: string;
  department?: string;
  links?: Array<{ label: string; url: string }>;
}): Promise<{ pid: string }> {
  return api("/announcements", { method: "POST", body: post });
}

/** The signed-in person has read an announcement; `workerPid` says as which of their own records. */
export function markAnnouncementRead(
  pid: string,
  workerPid: string,
): Promise<Answer<"/api/announcements/{pid}/read", "post">> {
  return api(`/me/announcements/${pid}/read?worker=${workerPid}`, {
    method: "POST",
  });
}

/** What the caller may do with a worker's record, so that a screen shows only the controls that will work (WPM-T761). */
export type WorkerAccess = {
  /** The policy lets them write this record. */
  write: boolean;
  /** They may write the organization's records, as HR does. */
  manage: boolean;
};

/** What the caller may do with this record; nothing when that cannot be learned. */
export async function workerAccess(workerPid: string): Promise<WorkerAccess> {
  try {
    return await api<WorkerAccess>(`/workers/${workerPid}/access`);
  } catch {
    return { write: false, manage: false };
  }
}

/** The announcements this person has read (ids); theirs alone. */
export function myAnnouncementReads(
  workerPid: string,
  init?: FetchLike,
): Promise<string[]> {
  return api(`/workers/${workerPid}/announcement-reads`, init);
}

/** Retire an announcement. */
export function retireAnnouncement(
  pid: string,
): Promise<Answer<"/api/announcements/{pid}", "delete">> {
  return api(`/announcements/${pid}`, { method: "DELETE" });
}

/** On-call rotas in the caller's organizations, with who is on call today. */
export function listRotas(init?: FetchLike): Promise<RotaSummary[]> {
  return api("/rotas", init);
}

/** One rota with its schedule (default 28 calendar days from today), swaps and load. */
export function getRota(
  pid: string,
  window?: { from?: string; to?: string },
  init?: FetchLike,
): Promise<RotaView> {
  const params = new URLSearchParams();
  if (window?.from) params.set("from", window.from);
  if (window?.to) params.set("to", window.to);
  const qs = params.size ? `?${params}` : "";
  return api(`/rotas/${pid}${qs}`, init);
}

/** Create an on-call rota: members in rotation order. */
export function createRota(rota: {
  organization_ref: string;
  name: string;
  description?: string;
  period_days: number;
  starts_on: string;
  members: string[];
}): Promise<{ pid: string }> {
  return api("/rotas", { method: "POST", body: rota });
}

/** Rename, re-time or re-order a rota (`members` replaces the order). */
export function updateRota(
  pid: string,
  changes: {
    name?: string;
    description?: string;
    period_days?: number;
    starts_on?: string;
    members?: string[];
  },
): Promise<{ pid: string }> {
  return api(`/rotas/${pid}`, { method: "PUT", body: changes });
}

/** Retire a rota. */
export function retireRota(
  pid: string,
): Promise<Answer<"/api/rotas/{pid}", "delete">> {
  return api(`/rotas/${pid}`, { method: "DELETE" });
}

/** A swap: a worker on call for a date window regardless of the rotation. */
export function addRotaSwap(
  pid: string,
  swap: {
    worker_pid: string;
    starts_on: string;
    ends_on: string;
    note?: string;
  },
): Promise<{ pid: string }> {
  return api(`/rotas/${pid}/overrides`, { method: "POST", body: swap });
}

/** Undo a swap. */
export function removeRotaSwap(
  pid: string,
): Promise<Answer<"/api/rota-overrides/{pid}", "delete">> {
  return api(`/rota-overrides/${pid}`, { method: "DELETE" });
}

/** One person's skill gaps, ranked (their role, their targets, and — for them alone — aspirations). */
export function workerSkillGaps(
  workerPid: string,
  init?: FetchLike,
): Promise<{
  worker_pid: string;
  includes_aspirations: boolean;
  counts: { met: number; below: number; undeclared: number };
  gaps: SkillGap[];
}> {
  return api(`/workers/${workerPid}/skill-gaps`, init);
}

/** The workforce's skill gaps, ranked by importance × levels short (counts only). */
export function workforceSkillGaps(
  options?: { department?: string; limit?: number },
  init?: FetchLike,
): Promise<{
  as_of: string;
  workers_considered: number;
  workers_with_needs: number;
  skills_total: number;
  skills: WorkforceSkillGap[];
}> {
  const params = new URLSearchParams();
  if (options?.department) params.set("department", options.department);
  if (options?.limit) params.set("limit", String(options.limit));
  const qs = params.size ? `?${params}` : "";
  return api(`/workforce-intelligence/skill-gaps${qs}`, init);
}

/** One person's training plan from their skill gaps (default pace from their FTE). */
export function workerTrainingPlan(
  workerPid: string,
  options?: { weeklyHours?: number; start?: string },
  init?: FetchLike,
): Promise<TrainingPlan> {
  const params = new URLSearchParams();
  if (options?.weeklyHours)
    params.set("weekly_hours", String(options.weeklyHours));
  if (options?.start) params.set("start", options.start);
  const qs = params.size ? `?${params}` : "";
  return api(`/workers/${workerPid}/training-plan${qs}`, init);
}

/** Training hours the workforce's skill gaps would take (hours and counts only). */
export function trainingDemand(
  options?: { department?: string },
  init?: FetchLike,
): Promise<TrainingDemand> {
  const qs = options?.department
    ? `?department=${encodeURIComponent(options.department)}`
    : "";
  return api(`/workforce-intelligence/training-demand${qs}`, init);
}

/** The catalogue courses that build a skill, and its hours-per-level figure. */
export function skillCourses(
  skillPid: string,
  init?: FetchLike,
): Promise<{
  skill_pid: string;
  hours_per_level: number | null;
  default_hours_per_level: number;
  courses: SkillCourse[];
}> {
  return api(`/skills/${skillPid}/courses`, init);
}

/** Add a catalogue course for a skill. */
export function addSkillCourse(
  skillPid: string,
  course: {
    course_ref: string;
    title: string;
    hours: number;
    levels?: number;
    fee_minor?: number;
    fee_currency?: string;
  },
): Promise<SkillCourse> {
  return api(`/skills/${skillPid}/courses`, { method: "POST", body: course });
}

/** Take a course off a skill. */
export function removeSkillCourse(
  pid: string,
): Promise<Answer<"/api/skill-courses/{pid}", "delete">> {
  return api(`/skill-courses/${pid}`, { method: "DELETE" });
}

/** Set (or clear, with null) a skill's hours-per-level planning figure. */
export function setSkillTrainingHours(
  skillPid: string,
  hoursPerLevel: number | null,
): Promise<{ skill_pid: string; hours_per_level: number | null }> {
  return api(`/skills/${skillPid}/training-hours`, {
    method: "PUT",
    body: { hours_per_level: hoursPerLevel },
  });
}

/** One page of joiner and leaver records; `cursor` is the last page's `next`. */
export function listMovementsPage(
  options: { kind?: "joiner" | "leaver"; status?: string } | undefined,
  limit: number,
  cursor: string | null,
  init?: FetchLike,
): Promise<Page<Movement>> {
  return apiPage(`/movements${pageQuery({ ...options }, limit, cursor)}`, init);
}

/** Joiner and leaver records (default open), soonest first. */
export function listMovements(
  options?: { kind?: "joiner" | "leaver"; status?: string },
  init?: FetchLike,
): Promise<Movement[]> {
  const params = new URLSearchParams();
  if (options?.kind) params.set("kind", options.kind);
  if (options?.status) params.set("status", options.status);
  const qs = params.size ? `?${params}` : "";
  return api(`/movements${qs}`, init);
}

/** One movement with its dated checklist. */
export function getMovement(
  pid: string,
  init?: FetchLike,
): Promise<Movement & { items: MovementItem[] }> {
  return api(`/movements/${pid}`, init);
}

/** Open a joiner or leaver record (a leaver needs a last day and a reason). */
export function openMovement(
  workerPid: string,
  movement: {
    kind: "joiner" | "leaver";
    effective_on?: string;
    reason?: string;
    notes?: string;
  },
): Promise<{ pid: string }> {
  return api(`/workers/${workerPid}/movements`, {
    method: "POST",
    body: movement,
  });
}

/** A person's own joiner / leaver records. */
export function workerMovements(
  workerPid: string,
  init?: FetchLike,
): Promise<Movement[]> {
  return api(`/workers/${workerPid}/movements`, init);
}

/** Tick, skip, reopen, or assign a checklist item. */
export function movementItemAction(
  pid: string,
  action: "done" | "reopen",
): Promise<
  Answer<
    "/api/movement-items/{pid}/done" | "/api/movement-items/{pid}/reopen",
    "post"
  >
> {
  return api(`/movement-items/${pid}/${action}`, { method: "POST" });
}

export function skipMovementItem(
  pid: string,
  reason: string,
): Promise<Answer<"/api/movement-items/{pid}/skip", "post">> {
  return api(`/movement-items/${pid}/skip`, {
    method: "POST",
    body: { reason },
  });
}

/** Add an ad-hoc dated item to a record. */
export function addMovementItem(
  movementPid: string,
  item: {
    title: string;
    due_on: string;
    category?: string;
    assignee_pid?: string;
  },
): Promise<{ pid: string }> {
  return api(`/movements/${movementPid}/items`, { method: "POST", body: item });
}

/** Complete or cancel a record (completion is refused while anything is open or held). */
export function closeMovement(
  pid: string,
  action: "complete" | "cancel",
): Promise<
  Answer<
    "/api/movements/{pid}/complete" | "/api/movements/{pid}/cancel",
    "post"
  >
> {
  return api(`/movements/${pid}/${action}`, { method: "POST" });
}

/** Everything a leaver still holds, as of their last day. */
export function leaverHandover(
  movementPid: string,
  init?: FetchLike,
): Promise<{
  last_day: string;
  remaining: number;
  counts: Record<string, number>;
  items: HeldItem[];
}> {
  return api(`/movements/${movementPid}/handover`, init);
}

/** Reassign (or, with no new holder, close / revoke) one thing the leaver holds. */
export function reassignHeld(
  movementPid: string,
  held: {
    kind: string;
    subject_pid: string;
    to_worker_pid?: string;
    note?: string;
  },
): Promise<{ action: string; remaining: number }> {
  return api(`/movements/${movementPid}/handover`, {
    method: "POST",
    body: held,
  });
}

/** Hand everything that can be handed over to one person; access is revoked. */
export function handOverAll(
  movementPid: string,
  toWorkerPid: string,
): Promise<{
  handed_over: number;
  access_revoked: number;
  failed: unknown[];
  remaining: number;
}> {
  return api(`/movements/${movementPid}/handover/all`, {
    method: "POST",
    body: { to_worker_pid: toWorkerPid },
  });
}

/** The audit trail of the handover, oldest first. */
export function handoverTrail(
  movementPid: string,
  init?: FetchLike,
): Promise<HandoverAction[]> {
  return api(`/movements/${movementPid}/handover/actions`, init);
}

/** A rota's swap requests, newest first. */
export function listSwapRequests(
  rotaPid: string,
  init?: FetchLike,
): Promise<SwapRequest[]> {
  return api(`/rotas/${rotaPid}/swap-requests`, init);
}

/** Ask a colleague to take the requester's on-call days in a window. */
export function requestSwap(
  rotaPid: string,
  swap: {
    requester_pid: string;
    taker_pid: string;
    starts_on: string;
    ends_on: string;
    note?: string;
  },
  mine = false,
): Promise<{ pid: string }> {
  if (mine) {
    // The requester is the caller: named as which of their records, not as somebody.
    const { requester_pid: requester, ...own } = swap;
    return api(`/me/rotas/${rotaPid}/swap-requests?worker=${requester}`, {
      method: "POST",
      body: own,
    });
  }
  return api(`/rotas/${rotaPid}/swap-requests`, { method: "POST", body: swap });
}

/** Decide or withdraw a swap request. */
export function decideSwap(
  pid: string,
  decision: "accept" | "decline" | "cancel",
  mine = false,
): Promise<{ status: string }> {
  return api(
    `/${mine ? "me/swap-requests" : "rota-swap-requests"}/${pid}/${decision}`,
    { method: "POST" },
  );
}

/** A person's open swap requests: asked of them, and asked by them. */
export function workerSwapRequests(
  workerPid: string,
  init?: FetchLike,
): Promise<{ incoming: SwapRequest[]; outgoing: SwapRequest[] }> {
  return api(`/workers/${workerPid}/swap-requests`, init);
}

/** A worker's on-call stretches across the rotas the caller can read. */
export function workerOnCall(
  workerPid: string,
  init?: FetchLike,
): Promise<
  Array<{
    rota_pid: string;
    rota_name: string;
    from: string;
    to: string;
    source: string;
  }>
> {
  return api(`/workers/${workerPid}/on-call`, init);
}

/** Move a worker to another organization; groups that no longer fit end (kept as history). */
export function transferWorker(
  workerPid: string,
  organizationRef: string,
): Promise<{
  worker_pid: string;
  from: string;
  to: string;
  ended_group_memberships: Array<string | null>;
  manager_in_other_organization: boolean;
}> {
  return api(`/workers/${workerPid}/transfer`, {
    method: "POST",
    body: { organization_ref: organizationRef },
  });
}

/** A worker joins a group, or changes their role in it. */
export function joinGroup(
  groupPid: string,
  workerPid: string,
  role: "member" | "lead" = "member",
): Promise<Answer<"/api/groups/{pid}/members", "post">> {
  return api(`/groups/${groupPid}/members`, {
    method: "POST",
    body: { worker_pid: workerPid, role },
  });
}

/** A worker leaves a group; the membership is closed and kept as history. */
export function leaveGroup(
  groupPid: string,
  workerPid: string,
  mine = false,
): Promise<Answer<"/api/groups/{pid}/members/{worker_pid}", "delete">> {
  return api(
    mine
      ? `/me/groups/${groupPid}/membership?worker=${workerPid}`
      : `/groups/${groupPid}/members/${workerPid}`,
    { method: "DELETE" },
  );
}

/** Drop an aspiration. */
export function deleteAspiration(
  pid: string,
  mine = false,
): Promise<Answer<"/api/aspirations/{pid}", "delete">> {
  return api(`${mine ? "/me" : ""}/aspirations/${pid}`, { method: "DELETE" });
}

/** Search the pinned ESCO occupations (needs at least 2 characters). */
export function searchEscoOccupations(
  q: string,
  limit = 25,
  init?: FetchLike,
): Promise<
  Array<{
    uri: string;
    label: string;
    isco_code: string | null;
    essential_skills: number;
    optional_skills: number;
  }>
> {
  return api(
    `/esco/occupations?q=${encodeURIComponent(q)}&limit=${limit}`,
    init,
  );
}

/** One ESCO occupation with its essential and optional skills. */
export function getEscoOccupation(
  uri: string,
  init?: FetchLike,
): Promise<{
  uri: string;
  label: string;
  isco_code: string | null;
  description: string | null;
  skills: Array<{
    uri: string;
    label: string;
    relation: "essential" | "optional";
    skill_type: string | null;
    reuse_level: string | null;
    draft_category: string;
    catalogue_skill_pid: string | null;
  }>;
}> {
  return api(`/esco/occupation?uri=${encodeURIComponent(uri)}`, init);
}

/** Search the pinned ESCO skills, with the catalogue skill each links to. */
export function searchEscoSkills(
  q: string,
  limit = 8,
  init?: FetchLike,
): Promise<
  Array<{
    uri: string;
    label: string;
    skill_type: string | null;
    reuse_level: string | null;
    catalogue_skill_pid: string | null;
  }>
> {
  return api(`/esco/skills?q=${encodeURIComponent(q)}&limit=${limit}`, init);
}

/** Draft a role profile from an ESCO occupation at the planner's level. */
export function seedProfileFromEsco(body: {
  occupation_uri: string;
  job_title?: string;
  default_min_proficiency: number;
  include_optional?: boolean;
}): Promise<{
  pid: string;
  requirements_created: number;
  skills_created: number;
  skills_linked: number;
}> {
  return api("/role-profiles/from-esco", { method: "POST", body });
}

/** Search the imported SFIA catalogue (needs at least 2 characters). */
export function searchSfiaSkills(
  q: string,
  init?: FetchLike,
): Promise<
  Array<{
    code: string;
    name: string;
    category: string;
    subcategory: string;
    retired_in: string | null;
    levels: number[];
  }>
> {
  return api(`/sfia/skills?q=${encodeURIComponent(q)}`, init);
}

/** Draft a role profile from SFIA skills at SFIA levels; the level is kept on SFIA's scale. */
export function seedProfileFromSfia(body: {
  job_title: string;
  skills: Array<{ code: string; level: number }>;
  importance?: "critical" | "important" | "useful";
  /** The category given to a catalogue skill this creates; default "technical". */
  category?: string;
}): Promise<{
  pid: string;
  requirements_created: number;
  skills_created: number;
  skills_linked: number;
}> {
  return api("/role-profiles/from-sfia", { method: "POST", body });
}

/** Record a skill's reference in an external framework (e.g. ESCO). */
export function addSkillRef(
  skillPid: string,
  body: { framework_slug: string; ref: string; label?: string },
): Promise<{ pid: string }> {
  return api(`/skills/${skillPid}/refs`, { method: "POST", body });
}

/** Remove a skill's reference in a framework. */
export function removeSkillRef(
  skillPid: string,
  framework: string,
): Promise<Answer<"/api/skills/{pid}/refs/{framework_slug}", "delete">> {
  return api(`/skills/${skillPid}/refs/${encodeURIComponent(framework)}`, {
    method: "DELETE",
  });
}

/** Terms-carrying ratio (or null when there is nothing to divide). */
type Fit = {
  critical_met: {
    numerator: number;
    denominator: number;
    value: number;
  } | null;
  all_met: { numerator: number; denominator: number; value: number } | null;
};

/** Roles ordered by this worker's own declared-skill fit (self-service). */
export function roleMatches(
  workerPid: string,
  init?: FetchLike,
): Promise<{
  derivation: string;
  roles: Array<{
    role_profile_pid: string;
    job_title: string;
    requirements: number;
    fit: Fit;
  }>;
}> {
  return api(`/workers/${workerPid}/role-matches`, init);
}

/** Open requisitions in the worker's organization, with their fit. */
export function opportunities(
  workerPid: string,
  init?: FetchLike,
): Promise<{
  derivation: string;
  opportunities: Array<{
    requisition_pid: string;
    job_title: string;
    department: string;
    status: string;
    fit: Fit | null;
  }>;
}> {
  return api(`/workers/${workerPid}/opportunities`, init);
}

/** The worker's own expressed interests. */
export function listMobilityInterests(
  workerPid: string,
  init?: FetchLike,
): Promise<
  Array<{
    pid: string;
    kind: "role" | "requisition";
    target_pid: string | null;
    title: string | null;
    note: string | null;
  }>
> {
  return api(`/workers/${workerPid}/mobility-interests`, init);
}

/** Express interest in a role profile or an open requisition. */
export function expressMobilityInterest(
  workerPid: string,
  body: { role_profile_pid?: string; requisition_pid?: string; note?: string },
  mine = false,
): Promise<{ pid: string }> {
  return api(ownPath(workerPid, mine, "mobility-interests"), {
    method: "POST",
    body,
  });
}

/** Withdraw an expressed interest. */
export function withdrawMobilityInterest(
  pid: string,
  mine = false,
): Promise<Answer<"/api/mobility-interests/{pid}", "delete">> {
  return api(`${mine ? "/me" : ""}/mobility-interests/${pid}`, {
    method: "DELETE",
  });
}

/** Aggregate interest per target — never who. */
export function mobilityInterestSummary(init?: FetchLike): Promise<{
  derivation: string;
  targets: Array<{
    kind: "role" | "requisition";
    target_pid: string;
    title: string | null;
    interested: number;
  }>;
}> {
  return api("/mobility/interest-summary", init);
}

/** Change-initiative vocabularies (mirror `rules::change`). */
export const CHANGE_KINDS = [
  "automation",
  "ai_assistance",
  "process_redesign",
  "restructure",
  "other",
] as const;
export const CHANGE_IMPACTS = ["displaced", "reshaped", "created"] as const;
export const CHANGE_TIMEFRAMES = [
  "now",
  "within_1y",
  "one_to_three_years",
  "beyond",
] as const;
export const CHANGE_STATUSES_NEXT: Record<string, string[]> = {
  draft: ["active", "cancelled"],
  active: ["completed", "cancelled"],
  completed: [],
  cancelled: [],
};

/** Change initiatives (AI / automation) with roles and skills touched. */
export function listChangeInitiatives(init?: FetchLike): Promise<
  Array<{
    pid: string;
    name: string;
    kind: string;
    status: string;
    starts_on: string | null;
    roles_affected: number;
    skills_shifting: number;
  }>
> {
  return api("/change-initiatives", init);
}

/** One initiative with its role impacts and skill shifts. */
export function getChangeInitiative(
  pid: string,
  init?: FetchLike,
): Promise<{
  pid: string;
  name: string;
  description: string | null;
  kind: string;
  status: string;
  role_impacts: Array<{
    role_profile_pid: string;
    job_title: string | null;
    impact: string;
    timeframe: string;
    note: string | null;
  }>;
  skill_shifts: Array<{
    skill_pid: string;
    skill: string | null;
    direction: string;
    note: string | null;
  }>;
}> {
  return api(`/change-initiatives/${pid}`, init);
}

/** Open a draft change initiative. */
export function createChangeInitiative(body: {
  name: string;
  kind: string;
  description?: string;
}): Promise<{ pid: string }> {
  return api("/change-initiatives", { method: "POST", body });
}

/** Move an initiative through its lifecycle. */
export function setChangeStatus(
  pid: string,
  to: string,
): Promise<Answer<"/api/change-initiatives/{pid}/status", "post">> {
  return api(`/change-initiatives/${pid}/status`, {
    method: "POST",
    body: { to },
  });
}

/** Record how a role is affected (upsert). */
export function setRoleImpact(
  pid: string,
  body: {
    role_profile_pid: string;
    impact: string;
    timeframe: string;
    note?: string;
  },
): Promise<Answer<"/api/change-initiatives/{pid}/role-impacts", "put">> {
  return api(`/change-initiatives/${pid}/role-impacts`, {
    method: "PUT",
    body,
  });
}

/** Record a skill rising or declining (upsert). */
export function setSkillShift(
  pid: string,
  body: { skill_pid: string; direction: string; note?: string },
): Promise<Answer<"/api/change-initiatives/{pid}/skill-shifts", "put">> {
  return api(`/change-initiatives/${pid}/skill-shifts`, {
    method: "PUT",
    body,
  });
}

/** Aggregate readiness of the affected workforce (never names anyone). */
export function changeReadiness(
  pid: string,
  init?: FetchLike,
): Promise<{
  derivation: string;
  initiative: { pid: string; name: string; status: string };
  bar: number;
  affected_workers: number;
  with_active_reskill_plan: number;
  reskill_plan_coverage: {
    numerator: number;
    denominator: number;
    value: number;
  } | null;
  roles: Array<{
    job_title: string;
    impact: string;
    timeframe: string;
    employed_workers: number;
    with_active_reskill_plan: number;
    reskill_plan_coverage: {
      numerator: number;
      denominator: number;
      value: number;
    } | null;
  }>;
  rising_skills: Array<{
    skill: string | null;
    meeting: number;
    below: number;
    undeclared: number;
    meeting_share: {
      numerator: number;
      denominator: number;
      value: number;
    } | null;
  }>;
  declining_skills: string[];
}> {
  return api(`/change-initiatives/${pid}/readiness`, init);
}

/** How a demand line is staffed. */
export const PLAN_BASES = [
  "permanent",
  "fixed_term",
  "contractor",
  "intern",
] as const;

/** A demand line as the plan list carries it (`include=demand_lines`): the single plan's line without its objectives. */
export interface PlanListLine {
  pid: string;
  department: string;
  role_profile_pid: string | null;
  job_title: string | null;
  target_on: string;
  target_headcount: number;
  target_fte: number | null;
  basis: string;
  expected_ends_on: string | null;
  programme_ref: string | null;
  note: string | null;
}

/**
 * Workforce plans (scenarios) in the caller's organizations. With `include: "demand_lines"` each plan carries its
 * lines, so a screen asks once and not once per plan (WPM-T722).
 */
export function listWorkforcePlans(
  options?: { organization?: string; include?: "demand_lines" },
  init?: FetchLike,
): Promise<
  Array<{
    /** The sum of the lines' target headcount; null for a plan with no lines. Absent from an older service. */
    target_headcount_total?: number | null;
    /** The plan's lines, when asked for. Absent from an older service. */
    demand_line_items?: PlanListLine[];
    pid: string;
    name: string;
    organization_ref: string;
    horizon_start: string;
    horizon_end: string;
    status: string;
    attrition_bp: number | null;
    demand_lines: number;
  }>
> {
  const params = new URLSearchParams();
  if (options?.organization) params.set("organization", options.organization);
  if (options?.include) params.set("include", options.include);
  return api(`/workforce-plans${params.size ? `?${params}` : ""}`, init);
}

/** A plan with its demand lines and objectives. */
export function getWorkforcePlan(
  pid: string,
  init?: FetchLike,
): Promise<{
  pid: string;
  name: string;
  organization_ref: string;
  horizon_start: string;
  horizon_end: string;
  rationale: string | null;
  attrition_bp: number | null;
  budget_minor: number | null;
  budget_currency: string | null;
  on_cost_bp: number | null;
  status: string;
  demand_lines: Array<{
    pid: string;
    department: string;
    role_profile_pid: string | null;
    job_title: string | null;
    target_on: string;
    target_headcount: number;
    target_fte: number | null;
    basis: string;
    expected_ends_on: string | null;
    programme_ref: string | null;
    note: string | null;
    objective_pids: string[];
  }>;
  objectives: Array<{ pid: string; title: string; owner: string | null }>;
}> {
  return api(`/workforce-plans/${pid}`, init);
}

/** One side of the organization comparison. */
export type ShapeSide = {
  layers: number;
  /** Null on the current side while the total would give a withheld role count back. */
  headcount: number | null;
  span: {
    managers: number;
    mean_hundredths: number | null;
    max: number;
  } | null;
};

/** A role across the live structure and a plan's target. */
export type ShapeRole = {
  title: string;
  current: { status: "shown"; value: number } | { status: "withheld" };
  target: number;
  change: "added" | "removed" | "larger" | "smaller" | "same" | "withheld";
  delta: number | null;
  moved: boolean;
  current_departments: string[];
  target_departments: string[];
};

/** The comparison, or `target_set: false` when the plan has no target organization yet. */
export type OrganizationDiff =
  | { plan: string; target_set: false; derivation: string }
  | {
      plan: string;
      target_set: true;
      small_group_floor: number;
      diff: { current: ShapeSide; target: ShapeSide; roles: ShapeRole[] };
      derivation: string;
    };

/** The live structure of a plan's organization against the plan's target, by role (WPM-R153). */
export function organizationDiff(
  pid: string,
  init?: FetchLike,
): Promise<OrganizationDiff> {
  return api(`/workforce-plans/${pid}/organization-diff`, init);
}

/** Open a draft plan. */
export function createWorkforcePlan(body: {
  name: string;
  organization_ref: string;
  horizon_start: string;
  horizon_end: string;
  rationale?: string;
  attrition_bp?: number;
  budget_minor?: number;
  budget_currency?: string;
  on_cost_bp?: number;
}): Promise<{ pid: string }> {
  return api("/workforce-plans", { method: "POST", body });
}

/** draft → active → archived. */
export function setPlanStatus(
  pid: string,
  to: string,
): Promise<Answer<"/api/workforce-plans/{pid}/status", "post">> {
  return api(`/workforce-plans/${pid}/status`, {
    method: "POST",
    body: { to },
  });
}

/** Set planned headcount for a department (optionally a role) at a date. */
export function setDemandLine(
  pid: string,
  body: {
    department: string;
    role_profile_pid?: string;
    target_on: string;
    target_headcount: number;
    /** FTE across the headcount in percent of one person; leave out when not known. */
    target_fte_percent?: number;
    basis?: string;
    expected_ends_on?: string;
    programme_ref?: string;
  },
): Promise<{ pid: string }> {
  return api(`/workforce-plans/${pid}/demand-lines`, { method: "PUT", body });
}

/** Remove a demand line. */
export function removeDemandLine(
  pid: string,
  linePid: string,
): Promise<
  Answer<"/api/workforce-plans/{pid}/demand-lines/{line_pid}", "delete">
> {
  return api(`/workforce-plans/${pid}/demand-lines/${linePid}`, {
    method: "DELETE",
  });
}

/** Add a strategic objective to a plan. */
export function addPlanObjective(
  pid: string,
  body: { title: string; owner?: string },
): Promise<{ pid: string }> {
  return api(`/workforce-plans/${pid}/objectives`, { method: "POST", body });
}

/** Replace the objectives a demand line serves. */
export function setLineObjectives(
  pid: string,
  linePid: string,
  objectivePids: string[],
): Promise<
  Answer<"/api/workforce-plans/{pid}/demand-lines/{line_pid}/objectives", "put">
> {
  return api(`/workforce-plans/${pid}/demand-lines/${linePid}/objectives`, {
    method: "PUT",
    body: { objective_pids: objectivePids },
  });
}

/** Supply projection, headcount gap and competency gaps. */
export function planForecast(
  pid: string,
  init?: FetchLike,
): Promise<{
  derivation: string;
  as_of: string;
  assumptions: {
    attrition_bp: number | null;
    attrition_source:
      "plan_assumption" | "observed_snapshots" | "insufficient_history";
    hires_assumed: number;
  };
  programmes: Array<{
    target_on: string;
    programme_ref: string | null;
    headcount: number;
    fte: number | null;
  }>;
  departments: Array<{
    department: string;
    target_on: string;
    days_ahead: number;
    opening_headcount: number;
    planned_demand: number;
    planned_demand_fte: number | null;
    demand_by_basis: Array<{
      basis: string;
      headcount: number;
      fte: number | null;
    }>;
    demand_by_programme: Array<{
      programme_ref: string | null;
      headcount: number;
      fte: number | null;
    }>;
    projected_supply: number | null;
    projected_supply_fte: number | null;
    supply_by_basis: Record<
      string,
      {
        headcount: number | null;
        fte: number | null;
        no_end_date_counted_as_continuing: number;
        leaving_before_the_date: number;
      }
    >;
    supply_assumptions: string[];
    headcount_gap: number | null;
    fte_gap: number | null;
    levers: string[] | null;
    /** Contract FTE held today, the evidence for the conversion lever (WPM-R63). */
    contract_fte_now?: Record<
      "contractor" | "fixed_term",
      { headcount: number; fte: number }
    > | null;
    /** Open plans to convert, agreed (approved) and hoped (proposed) apart; neither changes the supply (WPM-T164). */
    conversions?: Record<
      "agreed" | "hoped",
      { headcount: number; fte: number | null }
    > | null;
    competency_gaps: Array<{
      job_title: string | null;
      skill: string | null;
      importance: string;
      min_proficiency: number;
      needed: number;
      proficient_now: number;
      shortfall: number;
      reskill_pool: number;
    }>;
  }>;
}> {
  return api(`/workforce-plans/${pid}/forecast`, init);
}

/** Annual cost of hiring to close the gaps vs the plan budget. */
export function planCost(
  pid: string,
  currency?: string,
  init?: FetchLike,
): Promise<{
  derivation: string;
  currency: string;
  salary_visible: boolean;
  assumptions: {
    attrition_bp: number | null;
    attrition_source: string;
    on_cost_bp: number;
    min_cohort: number;
  };
  groups: Array<{
    department: string;
    target_on: string;
    hires_needed: number | null;
    unit_cost_minor: number | null;
    unit_cost_source: "benchmark" | "department_average" | null;
    annual_cost_minor: number | null;
    reason:
      "salary_not_visible" | "insufficient_history" | "no_unit_cost" | null;
  }>;
  total_annual_cost_minor: number | null;
  uncosted_groups: number;
  affordability: {
    budget_minor: number;
    /** Null when a group could not be costed: what is left is not known. */
    remaining_minor: number | null;
    /** Null when a group could not be costed and the rest is within the budget. */
    within_budget: boolean | null;
  } | null;
}> {
  const qs = currency ? `?currency=${encodeURIComponent(currency)}` : "";
  return api(`/workforce-plans/${pid}/cost${qs}`, init);
}

/** Red, amber or green for a plan against its tolerance, or why not (WPM-R140). */
export type Rag = "green" | "amber" | "red" | "unknown" | "not_set";

/** A breached tolerance taken to someone who can decide (WPM-R141). */
export interface Escalation {
  pid: string;
  plan_pid: string;
  plan_name: string | null;
  dimension: string;
  status: "open" | "decided";
  level: "plan_owner" | "board" | "executive";
  level_number: number;
  raised_by: string | null;
  raised_on: string;
  level_raised_on: string | null;
  days_open: number | null;
  note: string | null;
  at_raise: { rag: string; deviation: number | null; limit: number };
  decision: "accept_deviation" | "change_plan" | "stop" | null;
  decided_by: string | null;
  decided_on: string | null;
  decision_note: string | null;
  at_decision: { rag: string | null; deviation: number | null } | null;
}

/** One dimension of a plan's tolerances. */
export interface PlanTolerance {
  dimension: "time" | "cost" | "resources" | "risk";
  unit: "calendar_days" | "basis_points" | "roles";
  set: boolean;
  limit: number | null;
  amber_percent: number | null;
  /** How far the plan is from where it should be now; null when it cannot be worked out. */
  deviation: number | null;
  rag: Rag;
  basis: string;
  reason: string | null;
  /** The open escalation for this dimension, if a person has raised one. */
  escalation: Escalation | null;
}

/** A plan's tolerances and where it stands against each. */
export function planTolerances(
  pid: string,
  init?: FetchLike,
): Promise<{
  derivation: string;
  as_of: string;
  overall: Rag;
  /** Red dimensions that no open escalation covers. */
  breaches_without_escalation: number;
  dimensions: PlanTolerance[];
}> {
  return api(`/workforce-plans/${pid}/tolerances`, init);
}

/** A plan's escalations, open first. */
export function planEscalations(
  pid: string,
  init?: FetchLike,
): Promise<Escalation[]> {
  return api(`/workforce-plans/${pid}/escalations`, init);
}

/** The open escalations of an organization, oldest first. */
export function listOpenEscalations(
  organization: string,
  init?: FetchLike,
): Promise<Escalation[]> {
  return api(
    `/escalations?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

/** Take an amber or red dimension to level 1. */
export function raisePlanEscalation(
  pid: string,
  body: { dimension: string; note?: string },
): Promise<Escalation> {
  return api(`/workforce-plans/${pid}/escalations`, { method: "POST", body });
}

/** Move an open escalation up one level. */
export function raiseEscalationLevel(pid: string): Promise<Escalation> {
  return api(`/escalations/${pid}/raise-level`, { method: "POST" });
}

/** An administrator of the organization closes an escalation. */
export function decideEscalation(
  pid: string,
  body: { decision: string; note: string },
): Promise<Escalation> {
  return api(`/escalations/${pid}/decide`, { method: "POST", body });
}

/** Set or change one tolerance. */
export function setPlanTolerance(
  pid: string,
  dimension: string,
  body: { limit: number; amber_percent?: number },
): Promise<Answer<"/api/workforce-plans/{pid}/tolerances/{dimension}", "put">> {
  return api(`/workforce-plans/${pid}/tolerances/${dimension}`, {
    method: "PUT",
    body,
  });
}

/** Remove one tolerance. */
export function removePlanTolerance(
  pid: string,
  dimension: string,
): Promise<
  Answer<"/api/workforce-plans/{pid}/tolerances/{dimension}", "delete">
> {
  return api(`/workforce-plans/${pid}/tolerances/${dimension}`, {
    method: "DELETE",
  });
}

/** Does the planned headcount serve the strategy? */
export function planAlignment(
  pid: string,
  init?: FetchLike,
): Promise<{
  derivation: string;
  planned_headcount: number;
  aligned_share: {
    numerator: number;
    denominator: number;
    value: number;
  } | null;
  objectives: number;
  unresourced_objectives: string[];
  unaligned_demand_lines: Array<{
    department: string;
    target_on: string;
    target_headcount: number;
  }>;
  critical_roles_without_bench: {
    in_plan_departments: number;
    all_departments: number;
  };
}> {
  return api(`/workforce-plans/${pid}/alignment`, init);
}

/** Terms-carrying ratio object (or null when there is nothing to divide). */
type RatioOrNull = {
  numerator: number;
  denominator: number;
  value: number;
} | null;

/** One worker's declared proficiency against a role profile. */
export function workerRoleGap(
  workerPid: string,
  roleProfilePid: string,
  init?: FetchLike,
): Promise<{
  derivation: string;
  worker_pid: string;
  role: { pid: string; job_title: string };
  requirements: Array<{
    skill_pid: string;
    skill: string | null;
    importance: string;
    min_proficiency: number;
    declared: number | null;
    grade: "met" | "below" | "undeclared";
    shortfall: number | null;
  }>;
  critical_met: RatioOrNull;
  all_met: RatioOrNull;
}> {
  return api(
    `/workers/${workerPid}/role-gap?role_profile_pid=${roleProfilePid}`,
    init,
  );
}

/** Can the workforce staff a role? Aggregate per requirement. */
export function roleGap(
  roleProfilePid: string,
  init?: FetchLike,
): Promise<{
  derivation: string;
  role: { pid: string; job_title: string };
  headcount: number;
  requirements: Array<{
    skill: string | null;
    importance: string;
    min_proficiency: number;
    meeting: number;
    below: number;
    undeclared: number;
    coverage: RatioOrNull;
  }>;
}> {
  return api(`/role-profiles/${roleProfilePid}/gap`, init);
}

/** The shared workforce metrics (headcount, turnover, time-to-fill, …). */
export function workforceMetrics(
  period?: { from?: string; to?: string; organization?: string },
  init?: FetchLike,
): Promise<{
  period: { from: string; to: string };
  definitions: Record<string, string>;
  headcount: { opening: number; closing: number; opening_date: string };
  starters: number;
  leavers: number;
  turnover_rate: number | null;
  span_of_control: { managers: number; mean: number; max: number } | null;
  time_to_fill: {
    requisitions: number;
    mean_days: number;
    median_days: number;
  } | null;
}> {
  const query = new URLSearchParams();
  if (period?.from) query.set("from", period.from);
  if (period?.to) query.set("to", period.to);
  if (period?.organization) query.set("organization", period.organization);
  const qs = query.toString();
  return api(`/workforce-intelligence/metrics${qs ? `?${qs}` : ""}`, init);
}

/** Findings derived from the shared metrics, with the thresholds used. */
export function workforceInsights(
  period?: { from?: string; to?: string; organization?: string },
  init?: FetchLike,
): Promise<{
  period: { from: string; to: string };
  insights: Array<{
    code: string;
    severity: "info" | "attention";
    observation: string;
    suggestion: string;
    /** Figures behind the finding, for rendering it in the UI language. */
    params: Record<string, number>;
  }>;
  thresholds: Record<string, { value: number; meaning: string }>;
}> {
  const query = new URLSearchParams();
  if (period?.from) query.set("from", period.from);
  if (period?.to) query.set("to", period.to);
  if (period?.organization) query.set("organization", period.organization);
  const qs = query.toString();
  return api(`/workforce-intelligence/insights${qs ? `?${qs}` : ""}`, init);
}

/** The mentorship overview (active pairs, load, unmatched, stale). */
export function mentorshipOverview(
  days?: number,
  init?: FetchLike,
): Promise<{
  as_of: string;
  active_pairings: number;
  mentor_load: Array<{
    mentor_pid: string;
    mentor: string | null;
    active_mentees: number;
  }>;
  /** Everyone unmatched; `unmatched_workers` names only the newest few. */
  unmatched_total: number;
  unmatched_workers: Array<{
    pid: string;
    display_name: string;
    department: string;
  }>;
  stale_days: number;
  stale_mentorships: Array<{
    pid: string;
    mentor: string | null;
    mentee: string | null;
    last_session: string | null;
  }>;
}> {
  return api(
    `/learning/mentorship-overview${days ? `?days=${days}` : ""}`,
    init,
  );
}

/** Change a mentorship's lifecycle status. */
export function mentorshipStatus(
  pid: string,
  to: string,
): Promise<Answer<"/api/mentorships/{pid}/status", "post">> {
  return api(`/mentorships/${pid}/status`, { method: "POST", body: { to } });
}

/** One resolved jurisdiction parameter (WPM-D144): a value with where it came from, or unknown, never a number. */
export type ResolvedLimit =
  | {
      state: "resolved";
      value: number | number[] | string[] | { min?: number; max?: number };
      status: "example" | "unverified" | "read";
      from: Array<{
        code: string;
        layer: string;
        status: string;
        source: string;
        effective_from: string;
      }>;
    }
  | { state: "unknown"; reason: string }
  | {
      state: "conflict";
      from: Array<{
        code: string;
        layer: string;
        status: string;
        source: string;
      }>;
    };

/** The advisory working-time guardrail signals (WPM-R27; flags only). Each worker's limits are their jurisdiction
 * profile's (WPM-D144, WPM-T380); a worker with none configured is counted in `not_configured`, never flagged or passed. */
export function workingTime(
  department?: string,
  init?: FetchLike,
): Promise<{
  as_of: string;
  rest_window_days: number;
  workers_checked: number;
  derivation: string;
  not_configured: {
    average: number;
    rest: number;
    no_work_jurisdiction: number;
  };
  flagged: Array<{
    worker_pid: string;
    display_name: string;
    department: string;
    work_jurisdiction: string | null;
    average_weekly: {
      numerator_minutes: number;
      denominator_weeks: number;
      value_minutes_per_week: number | null;
    } | null;
    over_average: boolean;
    limits: {
      reference_weeks: ResolvedLimit;
      max_average_weekly_minutes: ResolvedLimit;
      min_daily_rest_minutes: ResolvedLimit;
    };
    rest_breaches: Array<{
      prev_end: string;
      next_start: string;
      gap_minutes: number;
    }>;
  }>;
}> {
  const qs = department ? `?department=${encodeURIComponent(department)}` : "";
  return api(`/workforce/working-time${qs}`, init);
}

// ─── Reasonable adjustments (WPM-R33) ───────────────────────────────

/** The closed suggestion categories (navigation, never a label). */
export const ADJUSTMENT_CATEGORIES = [
  "written_instructions",
  "agendas_in_advance",
  "quieter_workspace",
  "flexible_breaks",
  "clear_priorities",
  "equipment",
  "schedule",
  "other",
] as const;

/** One adjustment request (words may be withheld on masked reads). */
export interface AdjustmentRequest {
  pid: string;
  category: string;
  status: "requested" | "agreed" | "declined" | "in_place" | "withdrawn";
  barrier?: string;
  impact?: string;
  adjustment?: string;
  decision_note?: string | null;
  decided_on: string | null;
  words_withheld: boolean;
}

/** The worker's adjustment requests ($sub-owned). */
export function listAdjustmentRequests(
  pid: string,
  init?: FetchLike,
): Promise<AdjustmentRequest[]> {
  return api(`/workers/${pid}/adjustment-requests`, init);
}

/** Ask for a change: barrier + impact + change, all required. */
export function createAdjustmentRequest(
  pid: string,
  body: {
    category: string;
    barrier: string;
    impact: string;
    adjustment: string;
  },
  mine = false,
): Promise<{ pid: string }> {
  return api(ownPath(pid, mine, "adjustment-requests"), {
    method: "POST",
    body,
  });
}

/** Decide a request (agreed | declined | in_place | withdrawn). */
export function decideAdjustment(
  pid: string,
  to: string,
  note?: string,
): Promise<AdjustmentRequest> {
  return api(`/adjustment-requests/${pid}/status`, {
    method: "POST",
    body: { to, note },
  });
}

// ─── Ergonomic (DSE) assessments (WPM-R32) ──────────────────────────

/** One DSE checklist item (equipment note only — WPM-D24). */
export interface ErgonomicItem {
  pid: string;
  /** The English text (a default item) or the words typed (a custom one). */
  name: string;
  /** A default item's stable key, translated by `ergonomicItemLabel`; `null` for a custom item (WPM-T386). */
  item_key: string | null;
  ok: boolean | null;
  note: string | null;
}

/** One workstation assessment with its items. */
export interface ErgonomicAssessment {
  pid: string;
  workstation: string;
  status: "open" | "completed";
  assessed_on: string | null;
  open_issues: number;
  items: ErgonomicItem[];
}

/** The worker's DSE assessments. */
export function listErgonomicAssessments(
  pid: string,
  init?: FetchLike,
): Promise<ErgonomicAssessment[]> {
  return api(`/workers/${pid}/ergonomic-assessments`, init);
}

/** Open an assessment (default DSE checklist when items omitted). */
export function createErgonomicAssessment(
  pid: string,
  workstation: string,
  items?: string[],
): Promise<{ pid: string }> {
  return api(`/workers/${pid}/ergonomic-assessments`, {
    method: "POST",
    body: { workstation, items: items ?? [] },
  });
}

/** Answer one checklist item (ok | issue + equipment note). */
export function answerErgonomicItem(
  pid: string,
  ok: boolean,
  note?: string,
): Promise<ErgonomicItem> {
  return api(`/ergonomic-items/${pid}`, { method: "PUT", body: { ok, note } });
}

/** Complete an assessment (every item must be answered). */
export function completeErgonomicAssessment(
  pid: string,
): Promise<ErgonomicAssessment> {
  return api(`/ergonomic-assessments/${pid}/complete`, { method: "POST" });
}

/** Issue-flagged items by department (rota-tier visibility). */
export function ergonomicIssues(init?: FetchLike): Promise<{
  as_of: string;
  by_department: Record<string, number>;
  issues: Array<{
    department: string;
    worker_pid: string;
    display_name: string;
    workstation: string;
    item: string;
    item_key: string | null;
    note: string | null;
    assessment_status: string;
  }>;
  derivation: string;
}> {
  return api("/ergonomics/issues", init);
}

// ─── Notifications (WPM-R31) ────────────────────────────────────────

/** One in-app notification (reference-only body, WPM-D23). */
export interface Notification {
  pid: string;
  kind: string;
  body: string;
  data: Record<string, unknown>;
  created_at: string;
  read_at: string | null;
}

/** The worker's notifications, unread first ($sub-owned). */
export function listNotifications(
  pid: string,
  init?: FetchLike,
): Promise<Notification[]> {
  return api(`/workers/${pid}/notifications`, init);
}

/** Mark one notification read (owner-only). */
export function markNotificationRead(pid: string): Promise<Notification> {
  return api(`/notifications/${pid}/read`, { method: "POST" });
}

// ─── Subject rights & retention (WPM-R30) ───────────────────────────

/** The retention report: what the next sweep would remove. */
export function retentionReport(init?: FetchLike): Promise<{
  as_of: string;
  horizon_days: number;
  soft_deleted_past_horizon: Record<string, number>;
  expired_consent_candidates: number;
  derivation: string;
}> {
  return api("/retention", init);
}

/** Run the retention sweep (destructive; admin under enforcement). */
export function retentionSweep(): Promise<{
  horizon_days: number;
  deleted: Record<string, number>;
  rows_deleted: number;
  candidates_scrubbed: number;
}> {
  return api("/retention/sweep", { method: "POST" });
}

/** Erase (anonymise) a terminated/retired worker (destructive). */
export function eraseWorker(
  pid: string,
): Promise<{ erased: string; note: string }> {
  return api(`/workers/${pid}/erase`, { method: "POST" });
}

// ─── 360° appraisals (WPM-R29) ──────────────────────────────────────

/** One appraisal summary row (counts, never content). */
export interface AppraisalSummary {
  pid: string;
  status: "draft" | "collecting" | "shared";
  competencies: string[];
  shared_on: string | null;
  nominated: number;
  responded: number;
}

/** One nomination on the detail view: who (and whether they responded). */
export interface AppraisalNomination {
  pid: string;
  rater_pid: string;
  display_name: string | null;
  group: "self" | "manager" | "peer" | "report";
  responded: boolean;
}

/** One group block on the report: withheld, or disclosed aggregates. */
export interface AppraisalGroup {
  group: string;
  withheld: boolean;
  responses?: number;
  competencies?: Record<string, { count: number; mean: number }>;
  comments?: string[];
}

/** The subject's appraisals. */
export function listAppraisals(
  pid: string,
  init?: FetchLike,
): Promise<AppraisalSummary[]> {
  return api(`/workers/${pid}/appraisals`, init);
}

/** Open a draft 360 (self nomination is automatic). */
export function createAppraisal(
  pid: string,
  competencies: string[],
): Promise<{ pid: string }> {
  return api(`/workers/${pid}/appraisals`, {
    method: "POST",
    body: { competencies },
  });
}

/** One appraisal + its nominations (who responded, never what). */
export function getAppraisal(
  pid: string,
  init?: FetchLike,
): Promise<{
  pid: string;
  worker_pid: string;
  status: string;
  competencies: string[];
  shared_on: string | null;
  nominations: AppraisalNomination[];
}> {
  return api(`/appraisals/${pid}`, init);
}

/** Invite a rater (draft only). */
export function nominateRater(
  appraisalPid: string,
  raterPid: string,
  group: "manager" | "peer" | "report",
): Promise<{ pid: string }> {
  return api(`/appraisals/${appraisalPid}/nominations`, {
    method: "POST",
    body: { rater_pid: raterPid, group },
  });
}

/** Move the appraisal lifecycle (draft → collecting → shared). */
export function appraisalStatus(
  pid: string,
  to: string,
): Promise<Answer<"/api/appraisals/{pid}/status", "post">> {
  return api(`/appraisals/${pid}/status`, { method: "POST", body: { to } });
}

/** Submit one rater's response (every declared competency, 1–5). */
export function respondAppraisal(
  appraisalPid: string,
  raterPid: string,
  scores: Record<string, number>,
  comment?: string,
  mine = false,
): Promise<{ submitted: boolean }> {
  if (mine) {
    return api(`/me/appraisals/${appraisalPid}/responses?worker=${raterPid}`, {
      method: "POST",
      body: { scores, comment },
    });
  }
  return api(`/appraisals/${appraisalPid}/responses`, {
    method: "POST",
    body: { rater_pid: raterPid, scores, comment },
  });
}

/** One pending 360 request for a rater. */
export interface AppraisalRequest {
  appraisal_pid: string;
  subject_pid: string;
  subject: string | null;
  group: string;
  competencies: string[];
}

/** The rater's own pending 360 requests ($sub-owned). */
export function appraisalRequests(
  pid: string,
  init?: FetchLike,
): Promise<AppraisalRequest[]> {
  return api(`/workers/${pid}/appraisal-requests`, init);
}

/** The group-floored report (shared appraisals only). */
export function appraisalReport(
  pid: string,
  init?: FetchLike,
): Promise<{
  appraisal: {
    pid: string;
    worker_pid: string;
    competencies: string[];
    shared_on: string | null;
  };
  groups: AppraisalGroup[];
  derivation: string;
}> {
  return api(`/appraisals/${pid}/report`, init);
}

// ─── Wellbeing (health entitlements, WPM-R25) ───────────────────────

/** One configurable entitlement rule (non-clinical predicates only). */
export interface WellbeingEntitlement {
  pid: string;
  name: string;
  kind: "health" | "benefit";
  benefit_plan_pid: string | null;
  description: string;
  info_url: string | null;
  min_age: number | null;
  max_age: number | null;
  departments: string[];
  job_titles: string[];
  doses: number;
  active_from: string | null;
  active_until: string | null;
}

/** One live prompt (or the one multi-dose reminder) for a worker. */
export interface WellbeingPrompt {
  kind: "prompt" | "reminder";
  entitlement_kind: "health" | "benefit";
  benefit_plan_pid: string | null;
  entitlement_pid: string;
  name: string;
  description: string;
  info_url: string | null;
  doses: number;
  response: string | null;
}

/** The configured entitlement rules. */
export function listWellbeingEntitlements(
  init?: FetchLike,
): Promise<WellbeingEntitlement[]> {
  return api("/wellbeing-entitlements", init);
}

/** Add an entitlement rule (HR configuration). */
export function createWellbeingEntitlement(
  body: Partial<Omit<WellbeingEntitlement, "pid">> & {
    name: string;
    description: string;
  },
): Promise<{ pid: string }> {
  return api("/wellbeing-entitlements", { method: "POST", body });
}

/** Soft-close an entitlement rule. */
export function deleteWellbeingEntitlement(
  pid: string,
): Promise<Answer<"/api/wellbeing-entitlements/{pid}", "delete">> {
  return api(`/wellbeing-entitlements/${pid}`, { method: "DELETE" });
}

/** A worker's live prompts (self-service). */
export function workerWellbeingPrompts(
  pid: string,
  init?: FetchLike,
): Promise<{
  as_of: string;
  age_known: boolean;
  derivation: string;
  prompts: WellbeingPrompt[];
}> {
  return api(`/workers/${pid}/wellbeing-prompts`, init);
}

/** Acknowledge a prompt (booked | done | declined | dismissed). */
export function acknowledgeWellbeing(
  workerPid: string,
  entitlementPid: string,
  response: "booked" | "done" | "declined" | "dismissed",
  mine = false,
): Promise<Answer<"/api/workers/{pid}/wellbeing-acknowledgements", "post">> {
  return api(ownPath(workerPid, mine, "wellbeing-acknowledgements"), {
    method: "POST",
    body: { entitlement_pid: entitlementPid, response },
  });
}

/** One anonymous pulse survey. */
export interface PulseSurvey {
  pid: string;
  name: string;
  question: string;
  active_from: string | null;
  active_until: string | null;
  open: boolean;
}

/** One k-floored result cell: suppressed, or disclosed with stats. */
export interface PulseCell {
  suppressed: boolean;
  count?: number;
  distribution?: number[];
  mean?: number;
}

/** The pulse surveys with their open state. */
export function listPulseSurveys(init?: FetchLike): Promise<PulseSurvey[]> {
  return api("/pulse-surveys", init);
}

/** Submit one anonymous 1–5 score (no handle comes back). */
export function submitPulse(
  surveyPid: string,
  workerPid: string,
  score: number,
  mine = false,
): Promise<{ submitted: boolean }> {
  // The record goes in the body and never in the address, which other systems log: nothing may say who answered (WPM-D20).
  return api(`${mine ? "/me" : ""}/pulse-surveys/${surveyPid}/responses`, {
    method: "POST",
    body: { worker_pid: workerPid, score },
  });
}

/** The k-floored aggregate results for one survey. */
export function pulseResults(
  surveyPid: string,
  init?: FetchLike,
): Promise<{
  as_of: string;
  survey: { pid: string; name: string; question: string };
  overall: PulseCell;
  departments: Array<PulseCell & { department: string }>;
  derivation: string;
}> {
  return api(`/pulse-surveys/${surveyPid}/results`, init);
}

/**
 * The k-floored aggregate results of every survey in one answer, each exactly as `pulseResults` gives it (WPM-T722). A
 * survey with no response is in the answer, suppressed.
 */
export function allPulseResults(
  init?: FetchLike,
): Promise<Awaited<ReturnType<typeof pulseResults>>[]> {
  return api("/pulse-surveys/results", init);
}

/** HR aggregate uptake: counts only, no individuals. */
export function wellbeingUptake(init?: FetchLike): Promise<{
  as_of: string;
  derivation: string;
  /** A rule that fewer than this many people answered is withheld. */
  floor?: number;
  entitlements: Array<{
    entitlement_pid: string;
    name: string;
    kind: "health" | "benefit";
    suppressed?: boolean;
    by_response: Record<string, number> | null;
    uptake_rate: Ratio | null;
    enrolment_conversion: Ratio | null;
  }>;
}> {
  return api("/wellbeing/uptake", init);
}

// ─── Contingent workforce (WPM-R79–R86, WPM-T143) ───────────────────────────

/** Where an engagement stands today. */
export type EngagementStanding =
  | "open_ended"
  | "missing_end_date"
  | "running"
  | "ending_soon"
  | "past_end_undecided"
  | "past_end_decided";

/** A worker's basis, end date, extensions and decisions (the worker and HR). */
export interface WorkerEngagement {
  employment_type: string;
  hired_on: string;
  engagement_ends_on: string | null;
  standing: EngagementStanding | null;
  window_calendar_days: number;
  extension_count: number;
  extensions: Array<{
    pid: string;
    previous_end: string;
    new_end: string;
    reason: string | null;
    decided_by: string | null;
  }>;
  decision: string | null;
  decisions: Array<{
    pid: string;
    ends_on: string;
    decision: string;
    decided_by: string | null;
    decided_on: string;
  }>;
}

/** The worker's engagement. */
export function workerEngagement(
  workerPid: string,
  init?: FetchLike,
): Promise<WorkerEngagement> {
  return api(`/workers/${workerPid}/engagement`, init);
}

/** What a person intends for a fixed-term or contractor engagement (WPM-R98). */
export const CONVERSION_INTENTS = [
  "convert",
  "extend",
  "end",
  "undecided",
] as const;
export type ConversionIntent = (typeof CONVERSION_INTENTS)[number];
export const CONVERSION_FUNDING_KINDS = [
  "core",
  "time_limited",
  "external",
  "programme",
] as const;

export type ConversionFlag = "past_end_without_approved_plan" | "review_due";

/** One plan, with its flags on today's date (HR only). */
export interface ConversionPlan {
  pid: string;
  worker_pid: string;
  intent: ConversionIntent;
  target_on: string;
  department: string | null;
  role_profile_ref: string | null;
  post_funding_kind: string | null;
  post_funding_ends_on: string | null;
  reason: string | null;
  proposed_by: string | null;
  approved_by: string | null;
  status: "proposed" | "approved" | "done" | "abandoned";
  review_on: string | null;
  settled_on: string | null;
  flags: ConversionFlag[];
}

/** A worker's plans, oldest first (HR only; the read is audited). */
export function workerConversionPlans(
  workerPid: string,
  init?: FetchLike,
): Promise<ConversionPlan[]> {
  return api(`/workers/${workerPid}/conversion-plans`, init);
}

/** Propose a plan; one is open at a time. The reason is optional and never leaves HR. */
export function proposeConversionPlan(
  workerPid: string,
  body: {
    intent: ConversionIntent;
    target_on: string;
    post_funding_kind?: string;
    post_funding_ends_on?: string;
    reason?: string;
    review_on?: string;
  },
): Promise<ConversionPlan> {
  return api(`/workers/${workerPid}/conversion-plans`, {
    method: "POST",
    body,
  });
}

/** Approve, abandon, or carry out (`done`) a plan. Only `done` changes the worker. */
export function moveConversionPlan(
  pid: string,
  verb: "approve" | "abandon" | "done",
): Promise<ConversionPlan> {
  return api(`/conversion-plans/${pid}/${verb}`, { method: "POST", body: {} });
}

/** One engagement with an open plan, or past its end with none (HR only; names workers by number). */
export interface OpenConversionRow {
  worker_pid: string;
  worker_number: string;
  department: string;
  employment_type: string;
  engagement_ends_on: string | null;
  plan: ConversionPlan | null;
  flags: ConversionFlag[];
}

/** Open plans and the engagements past their end that no approved plan covers (the read is audited). */
export function openConversionPlans(
  organization?: string,
  init?: FetchLike,
): Promise<OpenConversionRow[]> {
  const qs = organization
    ? `?organization=${encodeURIComponent(organization)}`
    : "";
  return api(`/conversion-plans${qs}`, init);
}

/** One page of the same; `cursor` is the last page's `next`. Each page read is audited. */
export function openConversionPlansPage(
  organization: string | undefined,
  limit: number,
  cursor: string | null,
  init?: FetchLike,
): Promise<Page<OpenConversionRow>> {
  return apiPage(
    `/conversion-plans${pageQuery({ organization }, limit, cursor)}`,
    init,
  );
}

/** A contractor's details; the rate is masked unless the caller may see it. */
export interface ContractorDetails {
  supplier_ref: string | null;
  route: string | null;
  rate_minor: number | null;
  rate_currency: string | null;
  rate_basis: string | null;
  rate_recorded: boolean;
  rate_masked: boolean;
}

/** A contractor's details, or `null`. */
export function workerContractorDetails(
  workerPid: string,
  init?: FetchLike,
): Promise<{ contractor_details: ContractorDetails | null }> {
  return api(`/workers/${workerPid}/contractor-details`, init);
}

/** How the funding compares with the contract end. */
export type FundingAlignment =
  | "matched"
  | "contract_outlasts_funding"
  | "funding_outlasts_contract"
  | "funding_open_ended"
  | "unknown";

/** Where the post's money comes from, beside the contract end (HR only). */
export interface WorkerFunding {
  funding: {
    kind: string;
    programme_ref: string | null;
    ends_on: string | null;
  } | null;
  contract_ends_on: string | null;
  alignment: FundingAlignment;
  needs_attention: boolean;
}

/** The worker's post funding. */
export function workerFunding(
  workerPid: string,
  init?: FetchLike,
): Promise<WorkerFunding> {
  return api(`/workers/${workerPid}/funding`, init);
}

/** A count that is `null` when withheld (one to nine people) and `0` when none. */
export type Withheld = number | null;

/** The contingent workforce in aggregate (HR only; names no one). */
export interface ContingentWorkforce {
  small_group_floor: number;
  headcount: number;
  fte: number;
  contractor_percent_of_fte: number | null;
  fixed_term_percent_of_fte: number | null;
  departments_shown: boolean;
  by_department: Array<{
    department: string;
    headcount: number | null;
    contractor_percent_of_fte: number | null;
    fixed_term_percent_of_fte: number | null;
  }>;
  funding_ends: Array<{
    month: string;
    people: Withheld;
    fte: number | null;
  }>;
  trend: {
    status: "ok" | "insufficient_history";
    points: Array<{
      as_of: string;
      contractor_percent_of_fte: number | null;
      fixed_term_percent_of_fte: number | null;
    }>;
    dates_left_out_without_split: number;
    dates_left_out_below_floor: number;
  };
  engagements: {
    ending_within_30_calendar_days: Withheld;
    ending_31_to_60_calendar_days: Withheld;
    ending_61_to_90_calendar_days: Withheld;
    past_end_with_no_decision: Withheld;
    extended_more_than: { times: number; people: Withheld };
    contractors_engaged_longer_than: {
      calendar_months: number;
      people: Withheld;
    };
    note: string;
  };
  derivation: string;
}

/** The contingent share, funding horizon, trend and engagement figures. */
export function contingentWorkforce(
  init?: FetchLike,
): Promise<ContingentWorkforce> {
  return api("/workforce-intelligence/contingent", init);
}

/** The lists behind the engagement figures. */
export const CONTINGENT_LISTS = [
  "ending_within_30",
  "ending_31_to_60",
  "ending_61_to_90",
  "past_end_undecided",
  "much_extended",
  "long_running_contractors",
] as const;
export type ContingentList = (typeof CONTINGENT_LISTS)[number];

/** The people behind one figure, by worker number (HR only; the read is audited). */
export function contingentList(
  list: ContingentList,
  init?: FetchLike,
): Promise<{
  list: ContingentList;
  people: Array<{
    worker_pid: string;
    worker_number: string;
    department: string;
    employment_type: string;
    hired_on: string;
    engagement_ends_on: string | null;
    extensions: number;
    decision_recorded: boolean;
  }>;
}> {
  return api(
    `/engagements/contingent-list?list=${encodeURIComponent(list)}`,
    init,
  );
}

/** Per programme and month: funded FTE, contingent share, endings (HR only). */
export interface ProgrammeRollup {
  small_group_floor: number;
  withheld_programmes: number;
  programmes: Array<{
    programme: string;
    months: Array<{
      month: string;
      funded_fte: number | null;
      contractor_percent_of_fte: number | null;
      fixed_term_percent_of_fte: number | null;
      engagements_ending: Withheld;
      funding_ending: Withheld;
    }>;
  }>;
  derivation: string;
}

/** The programme roll-up. */
export function programmeRollup(init?: FetchLike): Promise<ProgrammeRollup> {
  return api("/workforce-intelligence/programmes", init);
}

// ─── Capacity, resilience, oversight, packs and cutover (WPM-T118) ──────────

/** A pool-month's result. `unknown` is never a pass and never a zero. */
export type CellStatus = "fits" | "fits_with_partners" | "over" | "unknown";

/** One month of one pool, in centi-FTE (hundredths of an FTE). */
export interface CapacityCell {
  month: string;
  supply_centi: number;
  demand_centi: number;
  proposed_centi: number;
  own_balance_centi: number;
  firm_partner_centi: number;
  remaining_shortfall_centi: number;
  status: CellStatus;
  below_floor?: boolean;
  floor_unknown?: boolean;
  service_floors?: Array<{
    service_ref: string;
    minimum_fte_centi: number;
    other_demand_centi: number | null;
    remaining_for_service_centi: number | null;
    shortfall_centi: number | null;
    standing: "met" | "below_floor" | "unknown";
  }>;
  partners: Array<{
    partner: string;
    status: string | null;
    fte_centi: number | null;
  }>;
}

/** The capacity heatmap of an organization. */
export interface CapacityView {
  organization_ref: string;
  from: string | null;
  months: string[];
  pools: Array<{
    pid: string;
    name: string;
    operations_reservation_bp: number;
    service_reservations?: Array<{
      service_ref: string;
      reservation_bp: number;
    }>;
    members: number;
    over_months: number;
    unknown_months: number;
    below_floor_months?: number;
    demand_known?: boolean;
    over_total_centi: number;
    cells: CapacityCell[];
  }>;
  constraint_pool: string | null;
  wip: { pool_pid: string; active: number; limit: number | null } | null;
  derivation: string;
}

/** Pools by month for one organization. */
export function capacityView(
  organization: string,
  init?: FetchLike,
): Promise<CapacityView> {
  return api(
    `/capacity?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

/** A critical skill's cover in the organization (counts only; names no one). */
export interface KeyPersonSkill {
  skill_pid?: string;
  skill: string;
  minimum_proficiency: number;
  department?: string | null;
  holders: number;
  backups: number;
  ready_successors: number;
  status: string;
}

/** Key-person risk across the caller's scope. */
export interface KeyPersonView {
  single_points_of_failure: number;
  skills: KeyPersonSkill[];
  basis: string;
}

/** Key-person risk across the caller's scope, or for one organization when it is named. */
export function keyPersonRisk(
  organization?: string,
  init?: FetchLike,
): Promise<KeyPersonView> {
  const query = organization
    ? `?organization=${encodeURIComponent(organization)}`
    : "";
  return api(`/workforce-intelligence/key-person${query}`, init);
}

/** Senior hours a month that oversight asks for, by role. */
export interface GovernanceLoad {
  organization_ref: string;
  commitments: number;
  senior_hours_per_month: number;
  all_hours_per_month: number;
  roles: Array<{
    role: string;
    senior: boolean;
    commitments: number;
    hours_per_month: number;
  }>;
  basis: string;
}

export function governanceLoad(
  organization: string,
  init?: FetchLike,
): Promise<GovernanceLoad> {
  return api(
    `/governance-commitments/load?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

/** A measure on a criterion, with where its run stopped. */
export interface OversightMeasure {
  measure_pid: string;
  name: string;
  origin: "reported" | "derived";
  derivation: string | null;
  unit: string;
  derived_values: Array<{ month: string; value: number | null }> | null;
  threshold: number;
  direction: string;
  status: string;
  run: number;
  required: number;
  stopped_by: { reason: string; month?: string };
  reported_periods: number;
}

/** Where the organization stands on the oversight scale, and the evidence for it. */
export interface OversightStatus {
  organization_ref: string;
  as_of_month: string;
  scale: Array<{
    pid: string;
    ordinal: number;
    name: string;
    synthetic: boolean;
  }>;
  current: {
    pid: string;
    level: string | null;
    ordinal: number | null;
    effective_on: string;
    deciding_body?: string;
    reason: string;
  } | null;
  positions: Array<{
    pid: string;
    level: string | null;
    effective_on: string;
    deciding_body?: string;
    reason: string;
  }>;
  criteria: Array<{
    criterion_pid: string;
    criterion: string;
    status: string;
    measures: OversightMeasure[];
  }>;
  basis: string;
}

export function oversightStatus(
  organization: string,
  init?: FetchLike,
): Promise<OversightStatus> {
  return api(
    `/oversight/status?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

/** One frozen pack in a list (no payload). */
export interface PackSummary {
  pid: string;
  as_of: string;
  month: string;
  withdrawn: { on: string; reason: string } | null;
}

export function listOversightPacks(
  organization: string,
  init?: FetchLike,
): Promise<{ organization_ref: string; packs: PackSummary[] }> {
  return api(
    `/oversight/packs?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

/** A pack as frozen. The payload is never changed after it is written. */
export interface OversightPack {
  pid: string;
  organization_ref: string;
  as_of: string;
  month: string;
  withdrawn: { on: string; reason: string } | null;
  pack: {
    oversight: OversightStatus;
    capacity: {
      months: string[];
      pools: Array<{
        name: string;
        over_months: number;
        unknown_months: number;
        cells: Array<{
          month: string;
          supply_centi: number;
          demand_centi: number;
          remaining_shortfall_centi: number;
          status: CellStatus;
        }>;
      }>;
      constraint_pool: string | null;
      derivation: string;
    };
    key_person: {
      single_points_of_failure: number;
      skills: KeyPersonSkill[];
      basis: string;
    };
    governance: {
      commitments: number;
      senior_hours_per_month: number;
      all_hours_per_month: number;
      basis: string;
    };
    basis: string;
  };
}

export function getOversightPack(
  pid: string,
  init?: FetchLike,
): Promise<OversightPack> {
  return api(`/oversight/packs/${pid}`, init);
}

/** Freeze this month's pack (an administrator of the organization). */
export function freezeOversightPack(
  organization: string,
  init?: FetchLike,
): Promise<OversightPack> {
  return api("/oversight/packs", {
    ...init,
    method: "POST",
    body: { organization_ref: organization },
  });
}

/** Mark a pack withdrawn, with the reason. The pack itself is kept. */
export function withdrawOversightPack(
  pid: string,
  reason: string,
  init?: FetchLike,
): Promise<Answer<"/api/oversight/packs/{pid}/withdraw", "post">> {
  return api(`/oversight/packs/${pid}/withdraw`, {
    ...init,
    method: "POST",
    body: { reason },
  });
}

/** One cutover and the names its site goes by. */
export interface Cutover {
  pid: string;
  organization_ref: string;
  programme_ref: string;
  name: string;
  site: string;
  window_start: string;
  window_end: string;
  rota_pid: string | null;
  site_aliases: string[];
}

export type Readiness = "ready" | "at_risk" | "unknown";

/** The people-side readiness of a cutover. */
export interface CutoverReadiness {
  cutover: Cutover;
  readiness: Readiness;
  checks: Record<
    "trained_staff" | "hypercare_cover" | "key_person_risk",
    {
      status: Readiness;
      reasons: string[];
      /** The same reasons as data, in the same order, so the page can say them in its language. */
      details?: Array<{ code: string; params: Record<string, string> }>;
    }
  >;
  basis: string;
}

/** One page of an organization's cutovers, soonest window first; `cursor` is the last page's `next`. */
export function listCutoversPage(
  organization: string,
  limit: number,
  cursor: string | null,
  init?: FetchLike,
): Promise<Page<Cutover>> {
  return apiPage(
    `/cutovers${pageQuery({ organization }, limit, cursor)}`,
    init,
  );
}

/**
 * One page of an organization's cutovers with their readiness, in the order of `listCutoversPage` (WPM-T722): one read
 * for the page, not one per cutover. The service says `basis` once; it is put on each item here, so each is what
 * `cutoverReadiness` gives.
 */
export async function cutoverReadinessPage(
  organization: string,
  limit: number,
  cursor: string | null,
  init?: FetchLike,
): Promise<Page<CutoverReadiness>> {
  const { body, next } = await apiBodyPage<{
    basis: string;
    items: Omit<CutoverReadiness, "basis">[];
  }>(`/cutovers/readiness${pageQuery({ organization }, limit, cursor)}`, init);
  return {
    items: body.items.map((item) => ({ ...item, basis: body.basis })),
    next,
  };
}

export function cutoverReadiness(
  pid: string,
  init?: FetchLike,
): Promise<CutoverReadiness> {
  return api(`/cutovers/${pid}/readiness`, init);
}

// ─── Writing: cutover plans, oversight, capacity (WPM-T118 follow-up) ───────

/** Plan a cutover (an administrator of the organization). */
export function createCutover(
  body: {
    organization_ref: string;
    programme_ref: string;
    name: string;
    site: string;
    window_start: string;
    window_end: string;
    rota_pid?: string | null;
    site_aliases?: string[];
  },
  init?: FetchLike,
): Promise<Cutover> {
  return api("/cutovers", { ...init, method: "POST", body });
}

/** A role the cutover must have staffed with people who completed a course. */
export function addCutoverRole(
  pid: string,
  body: {
    role_profile_pid: string;
    course_ref: string;
    required_headcount: number;
  },
  init?: FetchLike,
): Promise<Answer<"/api/cutovers/{pid}/roles", "post">> {
  return api(`/cutovers/${pid}/roles`, { ...init, method: "POST", body });
}

/** A skill pool the cutover depends on. */
export function addCutoverPool(
  pid: string,
  poolPid: string,
  init?: FetchLike,
): Promise<Answer<"/api/cutovers/{pid}/pools", "post">> {
  return api(`/cutovers/${pid}/pools`, {
    ...init,
    method: "POST",
    body: { pool_pid: poolPid },
  });
}

export function removeCutover(
  pid: string,
  init?: FetchLike,
): Promise<Answer<"/api/cutovers/{pid}", "delete">> {
  return api(`/cutovers/${pid}`, { ...init, method: "DELETE" });
}

/** A skill pool with its members. */
export interface SkillPool {
  pid: string;
  organization_ref: string;
  name: string;
  operations_reservation_bp: number;
  members: Array<{
    pid: string;
    role_profile_pid: string | null;
    skill_pid: string | null;
    min_proficiency: number | null;
  }>;
}

export function listSkillPools(
  organization: string,
  init?: FetchLike,
): Promise<SkillPool[]> {
  return api(
    `/skill-pools?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

export function createSkillPool(
  body: {
    organization_ref: string;
    name: string;
    operations_reservation_bp?: number;
  },
  init?: FetchLike,
): Promise<SkillPool> {
  return api("/skill-pools", { ...init, method: "POST", body });
}

/** A member is a role profile, or a skill with a minimum proficiency. */
export function addSkillPoolMember(
  pid: string,
  body: {
    role_profile_pid?: string;
    skill_pid?: string;
    min_proficiency?: number;
  },
  init?: FetchLike,
): Promise<Answer<"/api/skill-pools/{pid}/members", "post">> {
  return api(`/skill-pools/${pid}/members`, { ...init, method: "POST", body });
}

/** A programme's claim on a pool for a month, in centi-FTE (hundredths of an FTE). */
export function setProgrammeDemand(
  body: {
    programme_ref: string;
    pool_pid: string;
    month: string;
    fte_centi: number;
    status?: "proposed" | "closed";
  },
  init?: FetchLike,
): Promise<Answer<"/api/programme-demands", "put">> {
  return api("/programme-demands", { ...init, method: "PUT", body });
}

export function createOversightLevel(
  body: { organization_ref: string; ordinal: number; name: string },
  init?: FetchLike,
): Promise<Answer<"/api/oversight/levels", "post">> {
  return api("/oversight/levels", { ...init, method: "POST", body });
}

/** A person records the organization's position; the service never does. */
export function recordOversightPosition(
  body: {
    organization_ref: string;
    level_pid: string;
    effective_on: string;
    deciding_body: string;
    reason: string;
  },
  init?: FetchLike,
): Promise<Answer<"/api/oversight/positions", "post">> {
  return api("/oversight/positions", { ...init, method: "POST", body });
}

export function createOversightCriterion(
  body: { level_pid: string; name: string },
  init?: FetchLike,
): Promise<Answer<"/api/oversight/criteria", "post">> {
  return api("/oversight/criteria", { ...init, method: "POST", body });
}

export function createOversightMeasure(
  body: {
    criterion_pid: string;
    name: string;
    origin: "reported" | "derived";
    derivation?: string;
    unit: string;
    threshold: number;
    direction: "at_most" | "at_least";
    sustain: number;
  },
  init?: FetchLike,
): Promise<Answer<"/api/oversight/measures", "post">> {
  return api("/oversight/measures", { ...init, method: "POST", body });
}

/** A month's reading of a reported measure. `null` says the data is missing; it is never a pass. */
export function putOversightReading(
  measurePid: string,
  body: {
    period_on: string;
    value: number | null;
    evidence?: string;
    source_document?: string;
  },
  init?: FetchLike,
): Promise<Answer<"/api/oversight/measures/{pid}/readings", "put">> {
  return api(`/oversight/measures/${measurePid}/readings`, {
    ...init,
    method: "PUT",
    body,
  });
}

export function listOversightDerivations(init?: FetchLike): Promise<{
  derivations: Array<{ key: string; unit: string; definition: string }>;
}> {
  return api("/oversight/derivations", init);
}

/** One early warning: a condition first seen on a date, and when someone acknowledged it. */
export interface EarlyWarning {
  pid: string;
  kind: string;
  subject_pid: string | null;
  subject_name: string | null;
  first_true_on: string;
  cleared_on: string | null;
  acknowledged_on: string | null;
  days_open: number;
  days_to_acknowledge: number | null;
}

export interface EarlyWarnings {
  organization_ref: string;
  warnings: EarlyWarning[];
  unacknowledged: number;
  time_to_report_days: number | null;
  basis: string;
}

export function listEarlyWarnings(
  organization: string,
  init?: FetchLike,
): Promise<EarlyWarnings> {
  return api(
    `/early-warnings?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

/** Look now: open, close and notify. */
export function sweepEarlyWarnings(
  organization: string,
  init?: FetchLike,
): Promise<{ opened: number; cleared: number; told: number }> {
  return api(
    `/early-warnings/sweep?organization=${encodeURIComponent(organization)}`,
    { ...init, method: "POST" },
  );
}

export function acknowledgeEarlyWarning(
  pid: string,
  init?: FetchLike,
): Promise<EarlyWarning> {
  return api(`/early-warnings/${pid}/acknowledge`, { ...init, method: "POST" });
}

// ─── My board: development plan steps (WPM-T118 follow-up) ──────────────────

/** One skill step of a development plan: the card on the kanban board. */
export interface DevelopmentItem {
  pid: string;
  plan_pid: string;
  skill_pid: string;
  current_level: number;
  target_level: number;
  method: string;
  course_ref: string | null;
  due_on: string | null;
  status: "planned" | "in_progress" | "achieved" | "abandoned";
}

/** A worker's development plans with their steps. */
export interface DevelopmentPlans {
  worker_pid: string;
  plans: Array<{
    pid: string;
    kind: string;
    status: string;
    target_job_title: string | null;
    items: DevelopmentItem[];
  }>;
}

export function listDevelopmentPlans(
  workerPid: string,
  init?: FetchLike,
): Promise<DevelopmentPlans> {
  return api(`/workers/${workerPid}/development-plans`, init);
}

/** One goal with its measures and check-ins (WPM-R224). Nothing here is a score. */
export interface GoalView {
  /** The goal's words as read: a change and an agreement name it, and `409` says they changed since (WPM-D271). */
  revision: string;
  goal: {
    pid: string;
    worker_pid: string;
    title: string;
    description: string | null;
    period_start: string;
    period_end: string;
    status: string;
    proposed_by: "worker" | "manager";
    agreed_on: string | null;
    skill_pid: string | null;
    skill_target_level: number | null;
    plan_item_pid: string | null;
    aligns_to: string | null;
  };
  /** The linked skill's name; a link whose target has gone shows nothing. */
  skill_name: string | null;
  /** The skill the linked plan step builds. */
  plan_step: string | null;
  /** The person's declared level beside the goal's target; absent with no target (WPM-R234). */
  skill_evidence?: {
    target: number;
    declared: number | null;
    state: "reached" | "short" | "undeclared";
  } | null;
  measures: Array<{
    pid: string;
    name: string;
    kind: "number" | "milestone";
    unit: string | null;
    start_value: number | null;
    target_value: number | null;
    current_value: number | null;
    done: boolean | null;
  }>;
  check_ins: Array<{
    pid: string;
    checked_on: string;
    status: string;
    note: string | null;
  }>;
}

export function workerGoals(
  workerPid: string,
  init?: FetchLike,
): Promise<{ worker_pid: string; has_manager: boolean; goals: GoalView[] }> {
  return api(`/workers/${workerPid}/goals`, init);
}

/** The goals of everyone below you in the reporting line, by name. */
export interface TeamGoals {
  team: Array<{ worker_pid: string; display_name: string; goals: GoalView[] }>;
}

export function myTeamGoals(init?: FetchLike): Promise<TeamGoals> {
  return api("/me/team-goals", init);
}

/** A goal as proposed or changed (WPM-R224). `aligns_to` is a reference that is never opened (WPM-D166). */
export interface GoalBody {
  title: string;
  description?: string;
  period_start: string;
  period_end: string;
  skill_pid?: string;
  skill_target_level?: number;
  plan_item_pid?: string;
  aligns_to?: string;
  measures: Array<{
    name: string;
    kind: "number" | "milestone";
    unit?: string;
    start_value?: number;
    target_value?: number;
  }>;
}

/** A person's request to take a course whose recorded fee is not zero (WPM-R236). */
export interface CourseRequest {
  pid: string;
  course_ref: string;
  status: string;
  decided_on: string | null;
}

/** A course request waiting for a manager, with the catalogue's fee as it stands. Null is unknown, never free. */
export interface TeamCourseRequest {
  pid: string;
  worker_pid: string;
  display_name: string;
  course_ref: string;
  title: string | null;
  hours: number | null;
  fee_minor: number | null;
  fee_currency: string | null;
}

/** Start a course. The service enrols you on a recorded fee of zero, and otherwise asks a manager above you. */
export function startCourse(
  workerPid: string,
  courseRef: string,
): Promise<{
  has_manager: boolean;
  started: { outcome: "enrolled" | "requested"; pid: string };
}> {
  return api(ownPath(workerPid, true, "course-requests"), {
    method: "POST",
    body: { course_ref: courseRef },
  });
}

/** Your own course requests, newest first. */
export function myCourseRequests(
  workerPid: string,
  init?: FetchLike,
): Promise<{ has_manager: boolean; requests: CourseRequest[] }> {
  return api(ownPath(workerPid, true, "course-requests"), init);
}

/** Course requests waiting for your decision. */
export function teamCourseRequests(
  init?: FetchLike,
): Promise<{ waiting: TeamCourseRequest[] }> {
  return api("/me/team-course-requests", init);
}

/** Approve a request from someone below you, which enrols them. */
export function approveCourseRequest(pid: string): Promise<unknown> {
  return api(`/me/course-requests/${pid}/approve`, { method: "POST" });
}

/** Decline a request from someone below you. No reason is kept. */
export function declineCourseRequest(pid: string): Promise<unknown> {
  return api(`/me/course-requests/${pid}/decline`, { method: "POST" });
}

/** Take back your own course request. */
export function withdrawCourseRequest(pid: string): Promise<unknown> {
  return api(`/me/course-requests/${pid}/withdraw`, { method: "POST" });
}

/** Propose a goal of your own. */
export function proposeMyGoal(
  workerPid: string,
  goal: GoalBody,
): Promise<{ pid: string }> {
  return api(ownPath(workerPid, true, "goals"), {
    method: "POST",
    body: goal,
  });
}

/** Propose a goal for someone in your reporting line. */
export function proposeGoalFor(
  workerPid: string,
  goal: GoalBody,
): Promise<{ pid: string }> {
  return api(`/me/reports/${workerPid}/goals`, { method: "POST", body: goal });
}

/** Change a goal until it is agreed. A change to the other person's proposal comes back to them to agree (WPM-D177). */
export function editGoal(
  pid: string,
  goal: GoalBody & { revision: string },
): Promise<{ pid: string }> {
  return api(`/me/goals/${pid}`, { method: "PUT", body: goal });
}

/** Agree a goal the other party proposed. */
export function agreeGoal(
  pid: string,
  revision: string,
): Promise<{ pid: string; status: string }> {
  return api(`/me/goals/${pid}/agree`, { method: "POST", body: { revision } });
}

/** Move a goal on. */
export function moveGoal(
  pid: string,
  to: string,
): Promise<{ pid: string; status: string }> {
  return api(`/me/goals/${pid}/status`, { method: "POST", body: { to } });
}

/** A dated entry on an open goal, optionally updating one measure. */
export function checkInGoal(
  pid: string,
  checkIn: {
    status: string;
    note?: string;
    measure_pid?: string;
    current_value?: number;
    /** For a measure that is done or not. */
    done?: boolean;
  },
): Promise<{ pid: string }> {
  return api(`/me/goals/${pid}/check-ins`, { method: "POST", body: checkIn });
}

/** The goals of a review's period; a shared review answers from its snapshot (WPM-D165). */
export interface ReviewGoalsView {
  review_pid: string;
  frozen: boolean;
  goals: Array<{
    goal_pid: string;
    view?: GoalView;
    snapshot?: { title: string; status: string } | null;
    reviewer_outcome: string | null;
    reviewee_outcome: string | null;
  }>;
}

export function reviewGoals(
  reviewPid: string,
  init?: FetchLike,
): Promise<ReviewGoalsView> {
  return api(`/reviews/${reviewPid}/individual-goals`, init);
}

/** Record your own outcome for a goal in a review. */
export function recordGoalOutcome(
  reviewPid: string,
  goalPid: string,
  outcome: string,
): Promise<{ review_pid: string; goal_pid: string }> {
  return api(`/me/reviews/${reviewPid}/goals/${goalPid}/outcome`, {
    method: "PUT",
    body: { outcome },
  });
}

// ─── The separation record (WPM-R222) ───────────────────────────────

/** Built from the leaver record. The pay summary is a reference, never an amount. WPM submits nothing. */
export interface SeparationRecord {
  movement_pid: string;
  worker_pid: string;
  last_day: string;
  reason_code: string | null;
  final_pay_on: string | null;
  pay_summary_ref: string | null;
  missing: string[];
}

export function getSeparationRecord(
  movementPid: string,
  init?: FetchLike,
): Promise<SeparationRecord> {
  return api(`/movements/${movementPid}/separation-record`, init);
}

export function saveSeparationRecord(
  movementPid: string,
  body: { final_pay_on: string | null; pay_summary_ref: string | null },
): Promise<SeparationRecord> {
  return api(`/movements/${movementPid}/separation-record`, {
    method: "PUT",
    body,
  });
}

/** Where the CSV is read (a link; the browser downloads it). */
export function separationExportUrl(
  organization: string,
  from: string,
  to: string,
): string {
  const query = new URLSearchParams({ organization, from, to });
  return `/api/proxy/separation-records/export?${query}`;
}

// ─── The personal development review (WPM-R172) ─────────────────────

/** Where someone stands against the twelve-month cycle. `unknown` has no date, and none is invented. */
export interface PadrDue {
  standing: "current" | "overdue" | "unknown";
  due_on: string | null;
}

/** One PADR in a list: where it has got to, and no content. */
export interface PadrLine {
  pid: string;
  status: string;
  completed_on: string | null;
  version: number | null;
  period_start: string | null;
  period_end: string | null;
}

export interface MyPadrs {
  worker_pid: string;
  due: PadrDue;
  padrs: PadrLine[];
  team: Array<{
    worker_pid: string;
    display_name: string;
    due: PadrDue;
    padrs: PadrLine[];
  }>;
}

export function myPadrs(workerPid: string, init?: FetchLike): Promise<MyPadrs> {
  return api(ownPath(workerPid, true, "padrs"), init);
}

/** Open a PADR with someone in your reporting line. You become its reviewer. */
export function openPadr(
  workerPid: string,
  period: { period_start: string; period_end: string },
): Promise<{ pid: string }> {
  return api(`/me/reports/${workerPid}/padrs`, {
    method: "POST",
    body: period,
  });
}

export interface PadrNeed {
  need: string;
  plan_item_pid?: string | null;
}

/** A goal as a signed version keeps it. */
export interface FrozenObjective {
  pid: string;
  title: string;
  status: string;
  period_start: string;
  period_end: string;
  measures: GoalView["measures"];
}

export interface PadrVersion {
  frozen: boolean;
  complete: boolean;
  version: {
    pid: string;
    version: number;
    period_start: string;
    period_end: string;
    values_summary: string | null;
    wellbeing_offered: boolean | null;
    development_needs: PadrNeed[];
    reviewer_signed_on: string | null;
    reviewee_signed_on: string | null;
    reviewee_comment: string | null;
    objectives: FrozenObjective[] | null;
  };
}

export interface PadrView {
  pid: string;
  worker_pid: string;
  display_name: string;
  role: "reviewee" | "reviewer" | "manager";
  status: string;
  completed_on: string | null;
  versions: PadrVersion[];
  /** The latest version's content as read: a change names it, and `409` says it changed since (WPM-D271). */
  revision: string;
  /** The content and the objectives as read: a signature names it. */
  sign_revision: string;
  /** The live goals of an unsigned version's period; a signed version holds its own. */
  objectives: GoalView[];
}

export function getPadr(pid: string, init?: FetchLike): Promise<PadrView> {
  return api(`/me/padrs/${pid}`, init);
}

export function editPadr(
  pid: string,
  body: {
    period_start: string;
    period_end: string;
    values_summary?: string;
    wellbeing_offered: boolean | null;
    development_needs: PadrNeed[];
    revision: string;
  },
): Promise<{ pid: string; revision: string }> {
  return api(`/me/padrs/${pid}`, { method: "PUT", body });
}

export function signPadr(
  pid: string,
  signRevision: string,
): Promise<{ pid: string; complete: boolean }> {
  return api(`/me/padrs/${pid}/sign`, {
    method: "POST",
    body: { sign_revision: signRevision },
  });
}

export function commentOnPadr(
  pid: string,
  comment: string,
): Promise<{ pid: string }> {
  return api(`/me/padrs/${pid}/comment`, { method: "POST", body: { comment } });
}

/** A correction: a new unsigned version, with the signed one kept. */
export function correctPadr(
  pid: string,
): Promise<{ pid: string; version: number }> {
  return api(`/me/padrs/${pid}/versions`, { method: "POST" });
}

/** People by where they stand, by department, with the floor. Counts only. */
export interface PadrRollupView {
  organization: string;
  departments: Array<{
    department: string;
    by_status: Record<string, number> | null;
  }>;
  floor: number;
  derivation: string;
}

export function padrRollup(
  organization: string,
  init?: FetchLike,
): Promise<PadrRollupView> {
  return api(
    `/padrs/rollup?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

/** Goals by status and department, with the floor. Counts only. */
export interface GoalsRollupView {
  organization: string;
  departments: Array<{
    department: string;
    by_status: Record<string, number> | null;
  }>;
  floor: number;
  derivation: string;
}

export function goalsRollup(
  organization: string,
  init?: FetchLike,
): Promise<GoalsRollupView> {
  return api(`/goals/rollup?${new URLSearchParams({ organization })}`, init);
}

/** Why a learning figure could not be worked out, or the figure (WPM-D172). */
export type HoursCostView =
  | {
      status: "resolved";
      currency: string;
      hours: number;
      hourly_minor: number;
      minor: number;
      on_cost_bp: number;
      full_time_annual_hours: number;
    }
  | { status: "unresolved"; missing: string[] };

/** A plan's recorded fees, and the cost of its hours beside them (WPM-R227, WPM-R228). */
export interface PlanCostView {
  plan_pid: string;
  cost: {
    fees: Record<string, number>;
    courses_with_fee: number;
    courses_without_fee: number;
    hours: number;
    estimated_hours: number;
  };
  hours_cost: HoursCostView;
  derivation: string;
}

export function developmentPlanCost(
  pid: string,
  init?: FetchLike,
): Promise<PlanCostView> {
  return api(`/development-plans/${pid}/cost`, init);
}

/** One way of assessing a plan. */
export interface PlanFigures {
  rate_bp: number;
  npv_minor: number | null;
  investment_minor: number;
  benefit_minor: number;
  payback: { periods: number; fraction_bp: number } | null;
  discounted_payback: { periods: number; fraction_bp: number } | null;
  verdict: "viable" | "break_even" | "not_viable" | "unmeasured";
  absent: string | null;
}

/** A stated yearly benefit with its source (WPM-D173). */
export interface PlanBenefit {
  pid: string;
  year: number;
  amount_minor: number;
  currency: string;
  source: string;
  stated_by: string | null;
  stated_on: string;
}

/** A plan's viability on the fees and with the hours (WPM-R230). */
export interface PlanViabilityView {
  plan_pid: string;
  viability: {
    currency: string | null;
    rate_bp: number | null;
    on_fees: PlanFigures | null;
    with_hours: PlanFigures | null;
    missing: string[];
  };
  benefits: PlanBenefit[];
  derivation: string;
}

export function developmentPlanViability(
  pid: string,
  init?: FetchLike,
): Promise<PlanViabilityView> {
  return api(`/development-plans/${pid}/viability`, init);
}

/** State a benefit on your own plan. */
export function stateMyPlanBenefit(
  planPid: string,
  benefit: {
    year: number;
    amount_minor: number;
    currency: string;
    source: string;
  },
): Promise<PlanBenefit> {
  return api(`/me/development-plans/${planPid}/benefits`, {
    method: "POST",
    body: benefit,
  });
}

/** Remove a benefit from your own plan. */
export function removeMyPlanBenefit(pid: string): Promise<{ pid: string }> {
  return api(`/me/development-plan-benefits/${pid}`, { method: "DELETE" });
}

/** Train or hire (WPM-R229). `train` and `hire` are absent when the candidate has no pay on record. */
export interface TrainOrHireView {
  position_pid: string;
  candidate_pid: string;
  currency?: string;
  answer: "train" | "hire" | "similar" | "unknown";
  missing: string[];
  salary_visible?: boolean;
  train?: {
    total_minor: number | null;
    fees_minor: number | null;
    hours_cost_minor: number | null;
    ramp_up_minor: number | null;
  };
  hire?: {
    total_minor: number | null;
    recruitment_minor: number | null;
    vacancy_minor: number | null;
    ramp_up_minor: number | null;
    pay_difference_minor: number | null;
  };
}

export function trainOrHire(
  positionPid: string,
  candidatePid: string,
  init?: FetchLike,
): Promise<TrainOrHireView> {
  return api(
    `/positions/${positionPid}/train-or-hire?candidate=${candidatePid}`,
    init,
  );
}

/** Recorded fees against each department's budget (WPM-R227). */
export interface LearningBudgetView {
  organization: string;
  year: number;
  departments: Array<{
    department: string;
    lines: Array<{
      currency: string;
      budget_minor: number | null;
      spent_minor: number;
      remaining_minor: number | null;
    }>;
    completions_without_fee: number;
  }>;
  derivation: string;
}

export function learningBudget(
  organization: string,
  year: number,
  init?: FetchLike,
): Promise<LearningBudgetView> {
  const params = new URLSearchParams({ organization, year: String(year) });
  return api(`/learning-budgets?${params}`, init);
}

export function setLearningBudget(budget: {
  organization_ref: string;
  department: string;
  year: number;
  amount_minor: number;
  currency: string;
}): Promise<{ pid: string }> {
  return api("/learning-budgets", { method: "PUT", body: budget });
}

/** Move one step to another status. Claiming `achieved` does not change the declared proficiency. */
export function setDevelopmentItemStatus(
  itemPid: string,
  status: DevelopmentItem["status"],
  init?: FetchLike,
): Promise<Answer<"/api/development-plan-items/{pid}", "put">> {
  return api(`/development-plan-items/${itemPid}`, {
    ...init,
    method: "PUT",
    body: { status },
  });
}

// ─── My details: what a worker does about themself (WPM-R124–R130, WPM-T215) ───
// Each call names which of the person's records is meant (WPM-D269, WPM-T814).

export type MyContactDetails = {
  address_line1: string | null;
  address_line2: string | null;
  city: string | null;
  region: string | null;
  postcode: string | null;
  /** The whole address as one free-text block in the person's own order (WPM-D152). */
  address_text: string | null;
  country: string | null;
  phone_mobile: string | null;
  phone_home: string | null;
  /** Derived by the service (WPM-D152): the number's ASCII digits, and its E.164 form where derivable, else null. */
  phone_mobile_digits?: string | null;
  phone_mobile_e164?: string | null;
  phone_home_digits?: string | null;
  phone_home_e164?: string | null;
  personal_email: string | null;
  on_behalf: boolean;
};

/** The caller's own home address, telephone numbers and personal e-mail, or null. */
export function getMyContactDetails(
  workerPid: string,
  init?: FetchLike,
): Promise<{ contact_details: MyContactDetails | null }> {
  return api(ownPath(workerPid, true, "contact-details"), init);
}

/** Replace the caller's own contact details as a whole; a blank field is cleared. */
export function setMyContactDetails(
  workerPid: string,
  body: Partial<Omit<MyContactDetails, "on_behalf">>,
): Promise<{ contact_details: MyContactDetails }> {
  return api(ownPath(workerPid, true, "contact-details"), {
    method: "PUT",
    body,
  });
}

/** The country codes the caller's organization added that ISO 3166-1 lacks (WPM-D152), for the country picker. */
export function getMyCountries(
  workerPid: string,
  init?: FetchLike,
): Promise<{ deployer_codes: Array<{ code: string; name: string | null }> }> {
  return api(ownPath(workerPid, true, "countries"), init);
}

/** Remove every contact detail held for the caller. */
export function clearMyContactDetails(
  workerPid: string,
): Promise<Answer<"/api/me/contact-details", "delete">> {
  return api(ownPath(workerPid, true, "contact-details"), {
    method: "DELETE",
  });
}

export type MyTimeOff = Answer<"/api/me/time-off", "get">;

/** The caller's allowances, requests and past absence for a year, in calendar days. */
export function getMyTimeOff(
  workerPid: string,
  year?: number,
  init?: FetchLike,
): Promise<MyTimeOff> {
  return api(
    `${ownPath(workerPid, true, "time-off")}${year ? `&year=${year}` : ""}`,
    init,
  );
}

/** Request leave for the caller; a person with authority decides it. */
export function requestMyLeave(
  workerPid: string,
  body: {
    kind: string;
    start_on: string;
    end_on: string;
    reason?: string;
  },
): Promise<Answer<"/api/me/leave-requests", "post">> {
  return api(ownPath(workerPid, true, "leave-requests"), {
    method: "POST",
    body,
  });
}

/** Cancel one of the caller's own requests. */
export function cancelMyLeave(
  workerPid: string,
  pid: string,
): Promise<Answer<"/api/me/leave-requests/{pid}/cancel", "post">> {
  return api(ownPath(workerPid, true, `leave-requests/${pid}/cancel`), {
    method: "POST",
  });
}

export type MyFlexibleRequest = {
  pid: string;
  kind: string;
  requested_on: string;
  proposed_start: string;
  proposed_fte_percent: number | null;
  status: string;
  decide_by: string;
  overdue: boolean;
  decided_on: string | null;
  decision_reason: string | null;
  decision_note: string | null;
  counter_note: string | null;
  counter_fte_percent: number | null;
  trial_until: string | null;
  can_appeal: boolean;
  hr_to_apply_fte_percent: number | null;
};

/** The caller's flexible working requests, newest first. */
export function listMyFlexibleRequests(
  workerPid: string,
  init?: FetchLike,
): Promise<MyFlexibleRequest[]> {
  return api(ownPath(workerPid, true, "flexible-working"), init);
}

/** Ask for a different working arrangement. */
export function requestFlexibleWorking(
  workerPid: string,
  body: {
    kind: string;
    proposed_start: string;
    proposed_fte_percent?: number;
    effect_on_team?: string;
    how_to_manage?: string;
  },
): Promise<Answer<"/api/me/flexible-working", "post">> {
  return api(ownPath(workerPid, true, "flexible-working"), {
    method: "POST",
    body,
  });
}

/** `withdraw`, `respond` (accept or decline a counter-proposal) or `appeal` a request. */
export function actOnFlexibleRequest(
  workerPid: string,
  pid: string,
  action: "withdraw" | "respond" | "appeal",
  body?: { response?: "accept" | "decline"; note?: string },
): Promise<
  Answer<
    | "/api/me/flexible-working/{pid}/withdraw"
    | "/api/me/flexible-working/{pid}/respond"
    | "/api/me/flexible-working/{pid}/appeal",
    "post"
  >
> {
  return api(ownPath(workerPid, true, `flexible-working/${pid}/${action}`), {
    method: "POST",
    body: body ?? {},
  });
}

export type MyResignation = {
  pid: string;
  status: string;
  logged_on: string;
  proposed_last_day: string;
  agreed_last_day: string | null;
  reason: string | null;
  notice_calendar_days: number;
};

/** The caller's latest resignation, or null. */
export function getMyResignation(
  workerPid: string,
  init?: FetchLike,
): Promise<{ resignation: MyResignation | null }> {
  return api(ownPath(workerPid, true, "resignation"), init);
}

/** Log an intent to resign; a person accepts it, nothing ends here. */
export function logMyResignation(
  workerPid: string,
  body: { proposed_last_day: string; reason?: string },
): Promise<Answer<"/api/me/resignation", "post">> {
  return api(ownPath(workerPid, true, "resignation"), {
    method: "POST",
    body,
  });
}

/** Take the resignation back while it awaits acceptance. */
export function withdrawMyResignation(
  workerPid: string,
): Promise<Answer<"/api/me/resignation/withdraw", "post">> {
  return api(ownPath(workerPid, true, "resignation/withdraw"), {
    method: "POST",
  });
}

export type MyEquality =
  | { enabled: false }
  | {
      enabled: true;
      lawful_basis: string;
      categories: Record<string, string[]>;
      declarations: Record<string, string>;
      small_group_floor: number;
      notice: string;
    };

/** Whether equality monitoring is on, what is offered and the caller's own answers. */
export function getMyEquality(
  workerPid: string,
  init?: FetchLike,
): Promise<MyEquality> {
  return api(ownPath(workerPid, true, "equality-monitoring"), init);
}

/** Declare or change answers for the categories given. */
export function declareMyEquality(
  workerPid: string,
  declarations: Record<string, string>,
): Promise<Answer<"/api/me/equality-monitoring", "put">> {
  return api(ownPath(workerPid, true, "equality-monitoring"), {
    method: "PUT",
    body: { declarations },
  });
}

/** Take back one answer, or every answer. */
export function withdrawMyEquality(
  workerPid: string,
  category?: string,
): Promise<
  Answer<
    "/api/me/equality-monitoring" | "/api/me/equality-monitoring/{category}",
    "delete"
  >
> {
  return api(
    ownPath(
      workerPid,
      true,
      `equality-monitoring${category ? `/${encodeURIComponent(category)}` : ""}`,
    ),
    { method: "DELETE" },
  );
}

export type MyHealthRequirements =
  | { enabled: false }
  | {
      enabled: true;
      requirements: Array<{
        requirement: { pid: string; name: string; description: string | null };
        standing: string;
        cleared: boolean;
        recorded_on: string | null;
        next_due: string | null;
        reminder: boolean;
      }>;
      notice: string;
    };

/** Each workplace health requirement that applies to the caller, with their own standing. */
export function getMyHealthRequirements(
  workerPid: string,
  init?: FetchLike,
): Promise<MyHealthRequirements> {
  return api(ownPath(workerPid, true, "health-requirements"), init);
}

/** Where the caller stands on one policy version (the service's `Standing`). */
export type PolicyStanding =
  | { kind: "done"; on: string }
  | { kind: "waiting"; due_on: string }
  | { kind: "overdue"; due_on: string; calendar_days_late: number };

/** The caller's own policies: the newest version in force aimed at them, and where they stand. */
export type MyPolicies = {
  worker_pid: string;
  waiting: number;
  policies: Array<{
    policy: string;
    version: {
      pid: string;
      version: number;
      title: string;
      document_ref: string;
      effective_on: string;
      audience: string;
      audience_value: string | null;
      acknowledge_within_days: number;
    };
    standing: PolicyStanding;
  }>;
};

/** The policies the caller is asked to acknowledge, and their own standing on each. */
export function getMyPolicies(
  workerPid: string,
  init?: FetchLike,
): Promise<MyPolicies> {
  return api(ownPath(workerPid, true, "policies"), init);
}

/** The caller says they have read a version. Their own act; the first day is kept. */
export function acknowledgePolicy(
  workerPid: string,
  versionPid: string,
): Promise<{ acknowledged_on: string }> {
  return api(ownPath(workerPid, true, "policy-acknowledgements"), {
    method: "POST",
    body: { version_pid: versionPid },
  });
}

/** Asset kinds and the two ways an issue closes (mirror `rules::equipment`). */
export const ASSET_KINDS = ["laptop", "phone", "pass", "key", "other"] as const;
export const ASSET_OUTCOMES = ["returned", "written_off"] as const;

export type Asset = {
  pid: string;
  organization_ref: string;
  kind: string;
  tag: string;
  owner_role: string;
  out: boolean;
};

export type WorkerEquipment = {
  worker_pid: string;
  out: number;
  issues: Array<{
    issue_pid: string;
    asset_pid: string;
    kind: string | null;
    tag: string | null;
    issued_on: string;
    returned_on: string | null;
    outcome: string | null;
    note: string | null;
  }>;
};

/** What a worker holds and has held. The worker themself and HR. */
export function getWorkerEquipment(
  workerPid: string,
  init?: FetchLike,
): Promise<WorkerEquipment> {
  return api(`/workers/${workerPid}/equipment`, init);
}

/** A manager's count of direct reports holding equipment (mirror `rules::equipment::TeamHolding`). No item, kind or name. */
export type TeamHolding =
  | { kind: "shown"; holding: number; none: number }
  | { kind: "withheld" }
  | { kind: "no_one" };

/** For a manager: how many direct reports hold equipment, from the floor; under it, nothing. */
export function getTeamEquipmentCount(
  managerPid: string,
  init?: FetchLike,
): Promise<{ manager_pid: string; floor: number; count: TeamHolding }> {
  return api(`/workers/${managerPid}/team-equipment-count`, init);
}

/** The organization's assets and whether each is out (HR). */
export function listAssets(
  organization: string,
  init?: FetchLike,
): Promise<{ assets: Asset[] }> {
  return api(`/assets?organization=${encodeURIComponent(organization)}`, init);
}

export function createAsset(body: {
  organization_ref: string;
  kind: string;
  tag: string;
  owner_role: string;
}): Promise<{ pid: string }> {
  return api("/assets", { method: "POST", body });
}

export function issueAsset(
  assetPid: string,
  workerPid: string,
): Promise<{ pid: string }> {
  return api(`/assets/${assetPid}/issue`, {
    method: "POST",
    body: { worker_pid: workerPid },
  });
}

export function closeAssetIssue(
  issuePid: string,
  body: { outcome: string; note?: string },
): Promise<{ pid: string; outcome: string }> {
  return api(`/asset-issues/${issuePid}/return`, { method: "POST", body });
}

/** One credential issuance: that it was issued and whether it is revoked. The credential itself is not kept. */
export type CredentialIssuance = {
  pid: string;
  kind: string;
  source_pid: string;
  issued_at: string;
  revoked_at: string | null;
  status_index: number;
};

/** The caller's own credential issuances. */
export function listMyCredentials(
  workerPid: string,
  init?: FetchLike,
): Promise<{ credentials: CredentialIssuance[] }> {
  return api(ownPath(workerPid, true, "credentials"), init);
}

/** Issue a credential for one of the caller's own verified CPD entries. The signed credential comes back once. */
export function issueMyCredential(
  workerPid: string,
  cpdEntryPid: string,
): Promise<{
  pid: string;
  status_index: number;
  format: string;
  credential: string;
}> {
  return api(ownPath(workerPid, true, "credentials"), {
    method: "POST",
    body: { cpd_entry_pid: cpdEntryPid },
  });
}

/** The caller revokes one of their own credentials. */
export function revokeMyCredential(
  workerPid: string,
  pid: string,
): Promise<{ pid: string; revoked: boolean }> {
  return api(ownPath(workerPid, true, `credentials/${pid}/revoke`), {
    method: "POST",
  });
}

/** How sure a skills mapping is, and what it rests on (mirror `rules::crosswalk`). */
export const MAPPING_CONFIDENCES = [
  "exact",
  "close",
  "broader",
  "narrower",
] as const;
export const MAPPING_BASES = ["authority", "judgement"] as const;

export type SkillMapping = {
  pid: string;
  from_skill_pid: string;
  to_skill_pid: string;
  from_skill: string | null;
  to_skill: string | null;
  confidence: string;
  basis: string;
  source: string;
  counts: boolean;
};

export function listSkillMappings(
  init?: FetchLike,
): Promise<{ note: string; mappings: SkillMapping[] }> {
  return api("/skill-mappings", init);
}

export function createSkillMapping(body: {
  from_skill_pid: string;
  to_skill_pid: string;
  confidence: string;
  basis: string;
  source: string;
}): Promise<{ pid: string }> {
  return api("/skill-mappings", { method: "POST", body });
}

export function deleteSkillMapping(pid: string): Promise<unknown> {
  return api(`/skill-mappings/${pid}`, { method: "DELETE" });
}

/** Who a policy version is aimed at (mirror `rules::policy`). */
export const POLICY_AUDIENCES = ["all", "department", "job_title"] as const;

export type PolicyVersion = MyPolicies["policies"][number]["version"];
export type PolicyWithVersions = {
  pid: string;
  name: string;
  versions: PolicyVersion[];
};

/** The organization's policies and every version. */
export function listPolicies(
  organization: string,
  init?: FetchLike,
): Promise<{ policies: PolicyWithVersions[] }> {
  return api(
    `/policies?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

export function createPolicy(body: {
  organization_ref: string;
  name: string;
}): Promise<{ pid: string }> {
  return api("/policies", { method: "POST", body });
}

/** Correct a policy's name. Its versions and acknowledgements are unchanged. */
export function renamePolicy(
  policyPid: string,
  name: string,
): Promise<{ pid: string; name: string }> {
  return api(`/policies/${policyPid}`, { method: "PATCH", body: { name } });
}

/** Add the next version. A version is never edited; a change is a new version everyone in its audience acknowledges again. */
export function addPolicyVersion(
  policyPid: string,
  body: {
    title: string;
    document_ref: string;
    effective_on: string;
    audience: string;
    audience_value?: string;
    acknowledge_within_days?: number;
  },
): Promise<{ pid: string; version: number }> {
  return api(`/policies/${policyPid}/versions`, { method: "POST", body });
}

/** HR's named record for one version: everyone in its audience, with the day they acknowledged or null. Audited. */
export function getPolicyAcknowledgements(
  versionPid: string,
  init?: FetchLike,
): Promise<{
  version: PolicyVersion;
  people: Array<{
    worker_pid: string;
    worker_number: string;
    acknowledged_on: string | null;
  }>;
}> {
  return api(`/policy-versions/${versionPid}/acknowledgements`, init);
}

/** A manager's team count for one version: from the floor, else nothing. */
export type TeamPolicyCount =
  | { kind: "shown"; acknowledged: number; waiting: number }
  | { kind: "withheld" }
  | { kind: "no_one" };

export function getTeamPolicyCount(
  managerPid: string,
  versionPid: string,
  init?: FetchLike,
): Promise<{ version_pid: string; floor: number; count: TeamPolicyCount }> {
  return api(
    `/workers/${managerPid}/team-policy-counts?version_pid=${encodeURIComponent(versionPid)}`,
    init,
  );
}

/** A figure the service shows, withholds or cannot work out (mirror `rules::pay_range::Figure`). */
export type PayRangeFigure<T> =
  | { kind: "shown"; value: T }
  | { kind: "withheld" }
  | { kind: "unknown"; reason: "no_pay" | "would_reveal" | "no_width" };

export type PayRangeStat = {
  workers: number;
  compa_mean_bp: number;
  penetration: PayRangeFigure<{ workers: number; mean_bp: number }>;
};

export type PayRangeOutlier =
  | { kind: "no" }
  | { kind: "above"; delta_bp: number }
  | { kind: "below"; delta_bp: number }
  | { kind: "unknown" };

export type PayRangeLeft =
  { kind: "exactly"; workers: number } | { kind: "under_floor" };

export type PayRange = {
  organization: string;
  as_of: string;
  currency: string | null;
  basis: string;
  derivation: string;
  report: {
    floor: number;
    cutoff_bp: number;
    overall: PayRangeFigure<PayRangeStat>;
    groupings: Array<{
      by: "band" | "level" | "department" | "location";
      groups: Array<{
        key: string;
        figure: PayRangeFigure<PayRangeStat>;
        outlier: PayRangeOutlier;
      }>;
    }>;
    excluded: { no_pay: PayRangeLeft; no_band: PayRangeLeft };
  };
};

/** Where pay sits inside its band, per band, level, department and location. Needs a payroll-level read; audited. */
export function getPayRange(
  organization: string,
  options: { asOf?: string; cutoff?: number; currency?: string } = {},
  init?: FetchLike,
): Promise<PayRange> {
  const query = new URLSearchParams({ organization });
  if (options.asOf) query.set("as_of", options.asOf);
  if (options.cutoff !== undefined) query.set("cutoff", String(options.cutoff));
  if (options.currency) query.set("currency", options.currency);
  return api(`/reports/pay-range?${query.toString()}`, init);
}

export type PayCategory = {
  pid: string;
  organization_ref: string;
  name: string;
  basis: string;
  job_titles: string[];
};

export function listPayCategories(
  organization: string,
  init?: FetchLike,
): Promise<PayCategory[]> {
  return api(
    `/pay-categories?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

export type PayCategoryBody = {
  organization_ref: string;
  name: string;
  basis: string;
  job_titles: string[];
};

export function createPayCategory(
  body: PayCategoryBody,
): Promise<{ pid: string }> {
  return api("/pay-categories", { method: "POST", body });
}

export function changePayCategory(
  pid: string,
  body: PayCategoryBody,
): Promise<{ pid: string }> {
  return api(`/pay-categories/${pid}`, { method: "PUT", body });
}

export function removePayCategory(pid: string): Promise<unknown> {
  return api(`/pay-categories/${pid}`, { method: "DELETE" });
}

/** A figure of the gap report: shown, withheld, or unknown with its reason (mirror `rules::pay_gap::Figure`). */
export type GapFigure<T> =
  | { status: "shown"; value: T }
  | { status: "withheld" }
  | {
      status: "unknown";
      value:
        | "no_workers"
        | "one_sided"
        | "no_base"
        | "no_category"
        | "no_sex_recorded"
        | "variable_not_recorded";
    };

export type Gap = { female_minor: number; male_minor: number; gap_bp: number };
export type Excluded =
  { status: "exactly"; value: number } | { status: "under_floor" };

export type PayGapReport = {
  organization: string;
  as_of: string;
  currency: string | null;
  basis: { pay: string; variable: string; variable_gap_taken_over: string };
  reporting: {
    every_years: number;
    first_report_on: string;
    next_report_on: string;
  } | null;
  derivation: string;
  report: {
    floor: number;
    mean_gap: GapFigure<Gap>;
    mean_variable_gap: GapFigure<Gap>;
    median_gap: GapFigure<Gap>;
    median_variable_gap: GapFigure<Gap>;
    receiving_variable: GapFigure<{ female_bp: number; male_bp: number }>;
    quartiles: Array<GapFigure<{ female_bp: number; male_bp: number }>>;
    categories: Array<{
      category: string;
      basic: GapFigure<Gap>;
      variable: GapFigure<Gap>;
    }>;
    exclusions: {
      no_sex_declared: Excluded;
      sex_not_female_or_male: Excluded;
      no_pay_recorded: Excluded;
      variable_unknown: Excluded;
      uncategorised: Excluded;
    };
  };
};

export type GapQuery = { asOf?: string; currency?: string; variable?: string };

function gapQuery(organization: string, o: GapQuery): string {
  const q = new URLSearchParams({ organization });
  if (o.asOf) q.set("as_of", o.asOf);
  if (o.currency) q.set("currency", o.currency);
  if (o.variable) q.set("variable", o.variable);
  return q.toString();
}

/** The seven pay-gap indicators. Needs a payroll-level read; audited. */
export function getPayGapReport(
  organization: string,
  options: GapQuery = {},
  init?: FetchLike,
): Promise<PayGapReport> {
  return api(
    `/pay-transparency/gap-report?${gapQuery(organization, options)}`,
    init,
  );
}

/** Where the CSV of the same report is read (a link; the browser downloads it). */
export function payGapCsvUrl(
  organization: string,
  options: GapQuery = {},
): string {
  return `/api/proxy/pay-transparency/gap-report/csv?${gapQuery(organization, options)}`;
}

export type PayInformationStanding = "open" | "overdue" | "answered";

export type PayInformationRequest = {
  pid: string;
  asked_on: string;
  due_on: string;
  answered_on: string | null;
  standing: PayInformationStanding;
};

/** A request as HR sees it: who asked is needed to answer it, and no figure. */
export type PayInformationQueueItem = PayInformationRequest & {
  worker_pid: string;
  worker_number: string;
  display_name: string;
  organization_ref: string;
};

export function listMyPayInformationRequests(
  workerPid: string,
  init?: FetchLike,
): Promise<PayInformationRequest[]> {
  return api(ownPath(workerPid, true, "pay-information-requests"), init);
}

/** Ask for your own pay level and the average pay, by sex, of your category of workers. One request waits at a time. */
export function askForPayInformation(workerPid: string): Promise<{
  pid: string;
  due_on: string;
}> {
  return api(ownPath(workerPid, true, "pay-information-requests"), {
    method: "POST",
  });
}

export function listPayInformationRequests(
  options: { organization?: string; status?: string } = {},
  init?: FetchLike,
): Promise<PayInformationQueueItem[]> {
  const q = new URLSearchParams();
  if (options.organization) q.set("organization", options.organization);
  if (options.status) q.set("status", options.status);
  const text = q.toString();
  return api(`/pay-information-requests${text ? `?${text}` : ""}`, init);
}

export type PayInformationAnswer = {
  request_pid: string;
  asked_on: string;
  due_on: string;
  standing: PayInformationStanding;
  currency: string | null;
  category: { name: string; basis: string } | null;
  answer: {
    own_pay_minor: number | null;
    female_average_minor: GapFigure<number>;
    male_average_minor: GapFigure<number>;
  };
  small_group_floor: number;
  derivation: string;
};

/** Work out the answer to give. Computed now, never stored; needs a payroll-level read, audited. */
export function getPayInformationAnswer(
  requestPid: string,
  init?: FetchLike,
): Promise<PayInformationAnswer> {
  return api(`/pay-information-requests/${requestPid}/answer`, init);
}

/** Record that the answer was given, and when. The figures are not recorded. */
export function markPayInformationAnswered(
  requestPid: string,
): Promise<PayInformationRequest> {
  return api(`/pay-information-requests/${requestPid}/answered`, {
    method: "POST",
  });
}

/** The closed outcomes of a joint pay assessment (mirror `rules::joint_assessment::OUTCOMES`). */
export const ASSESSMENT_OUTCOMES = [
  "no_unjustified_difference",
  "difference_found_remedy_planned",
  "difference_remedied",
] as const;

export type AssessmentSignal =
  | { status: "unknown"; why: "gap_withheld" | "gap_unknown" }
  | {
      status: "not_due";
      why: "below_threshold" | "justified" | "remedied" | "assessed";
    }
  | { status: "pending"; remedy_by: string | null }
  | { status: "due"; remedy_by: string };

export type AssessmentRecord = {
  pid: string;
  organization_ref: string;
  category: string;
  reported_on: string;
  justified: boolean;
  justification: string | null;
  remedied_on: string | null;
  assessed_on: string | null;
  outcome: string | null;
  representatives: string | null;
};

export type JointAssessment = {
  organization: string;
  as_of: string;
  threshold_bp: number;
  remedy_months: number;
  derivation: string;
  categories: Array<{
    category: string;
    gap: GapFigure<Gap>;
    reported_on: string | null;
    signal: AssessmentSignal;
    record: AssessmentRecord | null;
  }>;
};

/** Whether a joint pay assessment is due for each category. Reports; a person records. Needs a payroll-level read; audited. */
export function getJointAssessment(
  organization: string,
  options: GapQuery = {},
  init?: FetchLike,
): Promise<JointAssessment> {
  return api(
    `/pay-transparency/joint-assessment?${gapQuery(organization, options)}`,
    init,
  );
}

export type AssessmentRecordBody = {
  organization_ref: string;
  category: string;
  reported_on: string;
  justified: boolean;
  justification?: string;
  remedied_on?: string;
  assessed_on?: string;
  outcome?: string;
  representatives?: string;
};

/** Record, for a category and a report date, the justification, the remedy and the assessment. Replaces what was there. */
export function putAssessmentRecord(
  body: AssessmentRecordBody,
): Promise<{ pid: string }> {
  return api("/pay-transparency/assessment-records", { method: "PUT", body });
}

/** What a deployer may say a scoring feature is, under Annex III point 4 of the AI Act (mirror `rules::ai_register::CATEGORIES`). */
export const AI_CATEGORIES = [
  "recruitment_selection",
  "work_relationship_decisions",
  "task_allocation",
  "monitoring_evaluation",
  "not_high_risk",
] as const;

/** A recorded value, or the plain fact that nothing is recorded. */
export type AiField<T> =
  { status: "unknown" } | { status: "recorded"; value: T };

export type AiFeatureRow = {
  feature: {
    id: string;
    name: string;
    computed_by: string;
    informs: string;
    made_of: string;
  };
  advisory: string;
  annex_category: AiField<string>;
  overseer_role: AiField<string>;
  representatives_informed_on: AiField<string>;
  workers_informed_on: AiField<string>;
  log_retention_months: AiField<number>;
  retention_note: AiField<string>;
  retention_below_minimum: boolean;
};

export type AiRegister = {
  applies_from: string;
  applies_now: boolean;
  features: AiFeatureRow[];
  minimum_log_months: number;
  note: string;
};

/** The AI and scoring deployer register: what the deployer recorded per scoring feature; unrecorded is unknown. */
export function getAiRegister(init?: FetchLike): Promise<AiRegister> {
  return api("/ai-register", init);
}

export type AiRegisterBody = {
  annex_category?: string;
  overseer_role?: string;
  representatives_informed_on?: string;
  workers_informed_on?: string;
  log_retention_months?: number;
  retention_note?: string;
  /** The consultation record for a new or changed score, if there is one. */
  consultation_pid?: string;
};

/** Replace what is recorded for a feature; a field left out is cleared. HR and administrators. */
export function putAiRegisterEntry(
  featureId: string,
  body: AiRegisterBody,
): Promise<{ pid: string; feature: string; decision_gate: GateCheck }> {
  return api(`/ai-register/${featureId}`, { method: "PUT", body });
}

export const BODY_KINDS = ["union", "works_council", "staff_forum"] as const;
export const BODY_BASES = [
  "voluntary_agreement",
  "statutory",
  "other",
] as const;

/** A body the organization recognises. It has a contact role and no members, representatives or contact person. */
export type RecognisedBody = {
  pid: string;
  organization_ref: string;
  name: string;
  kind: string;
  basis: string;
  recognised_on: string;
  contact_role: string;
  units: number;
};

/** How many a unit covers: a count from the floor, nothing under it, or no one. */
export type UnitCoverage =
  | { kind: "shown"; covered: number }
  | { kind: "withheld" }
  | { kind: "no_one" };

export type BargainingUnit = {
  pid: string;
  name: string;
  department: string | null;
  location: string | null;
  employment_type: string | null;
  job_title: string | null;
  coverage: UnitCoverage;
};

/** The bodies an organization recognises (HR). */
export function listRecognisedBodies(
  organization: string,
  init?: FetchLike,
): Promise<{ bodies: RecognisedBody[] }> {
  return api(
    `/recognised-bodies?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

export type RecognisedBodyBody = {
  organization_ref: string;
  name: string;
  kind: string;
  basis: string;
  recognised_on: string;
  contact_role: string;
};

/** Record a recognised body; the contact is a role, never a person. HR. */
export function createRecognisedBody(
  body: RecognisedBodyBody,
): Promise<{ pid: string }> {
  return api("/recognised-bodies", { method: "POST", body });
}

/** A body's bargaining units, each with its coverage counted from the floor. HR. */
export function listBargainingUnits(
  bodyPid: string,
  init?: FetchLike,
): Promise<{
  body_pid: string;
  floor: number;
  derivation: string;
  units: BargainingUnit[];
}> {
  return api(`/recognised-bodies/${bodyPid}/units`, init);
}

export type BargainingUnitBody = {
  name: string;
  department?: string;
  location?: string;
  employment_type?: string;
  job_title?: string;
};

/** Add a unit: a name and rules over department, location, employment type and job title (at least one). HR. */
export function addBargainingUnit(
  bodyPid: string,
  body: BargainingUnitBody,
): Promise<{ pid: string }> {
  return api(`/recognised-bodies/${bodyPid}/units`, { method: "POST", body });
}

export const CONSULTATION_PROFILES = [
  "great_britain",
  "eu_directive_98_59",
] as const;
export const CONSULTATION_TOPICS = [
  "redundancy",
  "restructuring",
  "transfer",
  "pay",
  "working_time",
  "other",
] as const;
export const CONSULTATION_OUTCOMES = [
  "agreed",
  "no_agreement",
  "withdrawn",
] as const;

/** A consultation record: counts, dates and a document reference. No attendee, representative or minutes. */
export type Consultation = {
  pid: string;
  organization_ref: string;
  body_pid: string;
  plan_pid: string | null;
  establishment: string;
  profile: string;
  establishment_size: number;
  dismissals: number;
  earliest_termination_on: string;
  topics: string[];
  document_ref: string | null;
  started_on: string | null;
  ended_on: string | null;
  outcome: string;
  agreement_pid: string | null;
};

export type Timeliness =
  | { kind: "nothing_due" | "no_fixed_period" | "begun_in_time" }
  | { kind: "not_begun"; days_left: number }
  | { kind: "not_begun_and_late" | "begun_late"; days_late: number };

export type ConsultationTimeline = {
  consultation: Consultation;
  assessment: {
    profile: string;
    source: string;
    may_apply: boolean;
    evidence: { counted: number; needed: number; window_days: number };
    consultation_days: number | null;
    latest_consultation_start: string | null;
    latest_authority_notice: string | null;
    days_remaining: number | null;
    already_late: boolean;
    checklist: string[];
    agreed_period_days: number | null;
    deployer_to_confirm: string;
  };
  timeliness: Timeliness;
  derivation: string;
};

/** The consultation register (HR). */
export function listConsultations(
  organization: string,
  init?: FetchLike,
): Promise<{ consultations: Consultation[] }> {
  return api(
    `/consultations?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

export type ConsultationBody = {
  body_pid: string;
  establishment: string;
  profile: string;
  establishment_size: number;
  dismissals: number;
  earliest_termination_on: string;
  topics: string[];
  document_ref?: string;
};

/** Open a record for a proposal: counts, a date, topics and a document reference. HR. */
export function openConsultation(
  body: ConsultationBody,
): Promise<{ pid: string }> {
  return api("/consultations", { method: "POST", body });
}

/** Record the day consultation began (once, not in the future). HR. */
export function beginConsultation(
  pid: string,
  body: { started_on: string; document_ref?: string },
): Promise<{ pid: string }> {
  return api(`/consultations/${pid}/begin`, { method: "POST", body });
}

/** End a consultation: agreed, no agreement or withdrawn. HR. */
export function closeConsultation(
  pid: string,
  body: { outcome: string; ended_on: string },
): Promise<{ pid: string }> {
  return api(`/consultations/${pid}/close`, { method: "POST", body });
}

/** The record with the pure rules read over it: a suggestion with its evidence, never a verdict. HR. */
export function consultationTimeline(
  pid: string,
  init?: FetchLike,
): Promise<ConsultationTimeline> {
  return api(`/consultations/${pid}/timeline`, init);
}

/** A count from the floor, or withheld (under it, or hidden so another cannot be worked out). */
export type PackCell = { kind: "shown"; count: number } | { kind: "withheld" };

export type PackGroup = {
  group: string;
  headcount: PackCell;
  fte_hundredths: number | null;
};

export type InformationPack = {
  unit_pid: string;
  floor: number;
  derivation: string;
  pack: {
    as_of: string;
    headcount: number | null;
    by_department: PackGroup[];
    by_employment_type: PackGroup[];
    by_pay_band: PackGroup[];
    starters_last_year: PackCell;
    leavers_last_year: PackCell;
    contingent: PackGroup[];
  };
  vacancies:
    { kind: "shown"; open_posts: number } | { kind: "unknown"; reason: string };
};

/** The aggregates a body bargains on. Reading it is the disclosure, and the service logs it. HR. */
export function readInformationPack(
  unitPid: string,
  init?: FetchLike,
): Promise<InformationPack> {
  return api(`/bargaining-units/${unitPid}/information-pack`, init);
}

export type FacilityPeriod = {
  pid: string;
  period_start: string;
  period_end: string;
  minutes: number;
  hours: number | string;
  budget_minutes: number | null;
  over_budget: boolean;
};

/** Facility time released for a body, per period. Not per person. HR. */
export function listFacilityTime(
  bodyPid: string,
  init?: FetchLike,
): Promise<{
  body_pid: string;
  periods: FacilityPeriod[];
  total_minutes: number;
}> {
  return api(`/recognised-bodies/${bodyPid}/facility-time`, init);
}

/** Record minutes released for a body over a period; the budget is optional. HR. */
export function addFacilityTime(
  bodyPid: string,
  body: {
    period_start: string;
    period_end: string;
    minutes: number;
    budget_minutes?: number;
  },
): Promise<{ pid: string }> {
  return api(`/recognised-bodies/${bodyPid}/facility-time`, {
    method: "POST",
    body,
  });
}

export type DecisionGate = {
  pid: string;
  change_kind: string;
  body_pid: string;
  note: string | null;
};

export type GateStanding =
  | { kind: "no_gate" | "reference_given" }
  | { kind: "reference_needed"; bodies: number };

export type GateCheck = {
  change: string;
  standing: GateStanding;
  consult: {
    organization_ref: string;
    body_pid: string;
    note: string | null;
  }[];
  equality_impact_template: string | null;
  note: string;
};

/** The changes that may be gated, and the gates an organization has set. HR. */
export function listDecisionGates(
  organization: string,
  init?: FetchLike,
): Promise<{ changes: string[]; gates: DecisionGate[] }> {
  return api(
    `/decision-gates?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

/** Point a kind of change at a body to consult. HR. */
export function createDecisionGate(body: {
  organization_ref: string;
  change_kind: string;
  body_pid: string;
  note?: string;
}): Promise<{ pid: string }> {
  return api("/decision-gates", { method: "POST", body });
}

/** What a change needs: the bodies to consult, advice and never a block. HR. */
export function checkDecisionGate(
  organization: string,
  change: string,
  init?: FetchLike,
): Promise<GateCheck> {
  return api(
    `/decision-gates/check?organization=${encodeURIComponent(organization)}&change=${encodeURIComponent(change)}`,
    init,
  );
}

/** Whose a default is: a jurisdiction code (`EU`, `GB`) or none, what it rests on, and whether that was read (WPM-T384). */
export type DefaultOrigin = {
  regime: string | null;
  reference: string;
  /** `read`, `unverified`, `example` or `starting_point`. */
  status: string;
};

/** One profile row behind a resolved value: its jurisdiction code, layer, status and source (WPM-D144). */
export type ProfileOrigin = {
  code: string;
  layer: string;
  status: string;
  source: string;
  effective_from: string;
};

/**
 * Where a value in force came from (WPM-D153): the jurisdiction profile (with the rows behind it), the deployer's
 * `WORKFORCE_PLANNING_MANAGEMENT_*` setting, or the default. `profile` says why a profile that was looked at gave nothing usable.
 */
export type CameFrom = {
  kind: "profile" | "setting" | "default";
  setting?: string;
  status?: string;
  from?: ProfileOrigin[];
  profile?: { resolution?: { state?: string; reason?: string } };
};

export type StatutoryDefault = {
  setting: string;
  area: string;
  /** The jurisdiction profile's registry key, or null where the setting is one value per deployment. */
  key: string | null;
  /** Whose chain the reader resolves over: one worker's place of work, or the organization's home jurisdiction. */
  reader: "worker" | "organization" | null;
  /** The value in force, as its feature reads it: a number, text, a flag, a list of reasons or of reporting tiers. */
  value: unknown;
  /** Whether the deployer set it (a value that does not check is set, and the default is then in force). */
  set: boolean;
  default: string;
  default_from: DefaultOrigin;
  came_from: CameFrom;
  /** For a worker-level setting asked for one organization: the value for work done at each code the organization keeps. */
  by_place?: { code: string; value: unknown; came_from: CameFrom }[];
};

export type StatutoryDefaults = {
  organization_ref: string | null;
  home_jurisdiction: string | null;
  settings: StatutoryDefault[];
  derivation: string;
};

/**
 * Every setting whose default is one regime's value or a starting point, whose it is, and where the value in force came
 * from. With an organization, its home jurisdiction's profile for an organization-level setting, and each place for a
 * worker-level one (WPM-D153). Any signed-in caller in scope.
 */
export function getStatutoryDefaults(
  organization?: string,
  init?: FetchLike,
): Promise<StatutoryDefaults> {
  const query = organization
    ? `?organization=${encodeURIComponent(organization)}`
    : "";
  return api(`/statutory-defaults${query}`, init);
}

/** A person's qualifications and the gap against their current role. The person and HR. */
export function workerQualifications(
  pid: string,
  init?: FetchLike,
): Promise<QualificationList> {
  return api(`/workers/${pid}/qualifications`, init);
}

/** The signed-in person's own qualifications (WPM-T760). */
export function myQualifications(
  workerPid: string,
  init?: FetchLike,
): Promise<QualificationList> {
  return api(`/me/qualifications?worker=${workerPid}`, init);
}

/** The signed-in person joins a group, as a member; naming a lead stays with HR (WPM-T760). */
export function joinMyGroup(
  groupPid: string,
  workerPid: string,
): Promise<Answer<"/api/groups/{pid}/members", "post">> {
  return api(`/me/groups/${groupPid}/membership?worker=${workerPid}`, {
    method: "POST",
  });
}

/** Add a qualification; it is declared until HR verifies it. */
export function addQualification(
  pid: string,
  body: {
    kind: string;
    title: string;
    awarding_body?: string;
    framework?: string;
    level?: number;
    awarded_on?: string;
    expires_on?: string;
  },
  mine = false,
): Promise<{ pid: string }> {
  return api(ownPath(pid, mine, "qualifications"), {
    method: "POST",
    body,
  });
}

/** HR verifies a qualification with a reference to where the proof is held. */
export function verifyQualification(
  pid: string,
  evidenceRef: string,
): Promise<{ pid: string; status: string }> {
  return api(`/qualifications/${pid}/verify`, {
    method: "POST",
    body: { evidence_ref: evidenceRef },
  });
}

/** Remove a qualification. */
export function removeQualification(
  pid: string,
  mine = false,
): Promise<{ pid: string }> {
  return api(`${mine ? "/me" : ""}/qualifications/${pid}`, {
    method: "DELETE",
  });
}

/** The qualifications a role profile asks for. */
export function roleQualificationRequirements(
  rolePid: string,
  init?: FetchLike,
): Promise<{
  role_profile_pid: string;
  requirements: QualificationRequirement[];
}> {
  return api(`/role-profiles/${rolePid}/qualification-requirements`, init);
}

/** Add a qualification requirement to a role profile; a framework and its minimum level go together. */
export function addRoleQualificationRequirement(
  rolePid: string,
  body: {
    title: string;
    kind?: string;
    framework?: string;
    min_level?: number;
  },
): Promise<{ pid: string }> {
  return api(`/role-profiles/${rolePid}/qualification-requirements`, {
    method: "POST",
    body,
  });
}

/** HR's roll-up of the qualification gap per role and requirement, from the floor. */
export function qualificationRollup(
  organization: string,
  init?: FetchLike,
): Promise<{
  organization: string;
  as_of: string;
  floor: number;
  requirements: QualificationRollupRow[];
}> {
  return api(
    `/qualifications/rollup?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

/** HR: the organization's coverage records in force, each with its standing today. */
export function listCoverageEvidence(
  organization: string,
  init?: FetchLike,
): Promise<CoverageRecord[]> {
  return api(
    `/coverage-evidence?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

/** HR adds a coverage record. A private policy names its insurer and policy reference; a certificate is a reference, never a file. */
export function addCoverageEvidence(body: {
  organization: string;
  jurisdiction: string;
  kind: string;
  insurer?: string;
  policy_reference?: string;
  minimum_cover_minor?: number;
  currency?: string;
  valid_from?: string;
  valid_to?: string;
  certificate_ref?: string;
}): Promise<{ pid: string }> {
  return api("/coverage-evidence", { method: "POST", body });
}

/** HR retires a record from today. */
export function retireCoverageEvidence(pid: string): Promise<{ pid: string }> {
  return api(`/coverage-evidence/${pid}/retire`, { method: "POST" });
}

/** HR: the organization's incidents, latest first, each with its reports. Audited. */
export function listInjuryRecords(
  organization: string,
  init?: FetchLike,
): Promise<InjuryRecord[]> {
  return api(
    `/injury-records?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

/** HR records an incident. There is no description field, and any unknown field is refused. */
export function addInjuryRecord(body: {
  organization: string;
  jurisdiction: string;
  kind: string;
  class: string;
  worker_pid?: string;
  occurred_at: string;
  learned_at?: string;
  absence_days?: number;
  people_affected?: number;
  statutory_record_ref?: string;
  keep_until?: string;
}): Promise<{ pid: string }> {
  return api("/injury-records", { method: "POST", body });
}

/** HR adds a report an incident owes. */
export function addInjuryReport(
  pid: string,
  body: { recipient: string; due_at?: string },
): Promise<{ pid: string }> {
  return api(`/injury-records/${pid}/reports`, { method: "POST", body });
}

/** HR says when and how a report went. */
export function markInjuryReportSent(
  pid: string,
  body: { sent_at: string; method: string; reference?: string },
): Promise<{ pid: string }> {
  return api(`/injury-reports/${pid}`, { method: "PUT", body });
}

/** A deduction line on a payslip. */
export type PayslipDeduction = { label: string; amount_minor: number };

/** A payslip query as its owner sees it (WPM-R178). */
export type PayslipQuery = {
  pid: string;
  comment: string;
  raised_on: string;
  closed_on: string | null;
  open: boolean;
};

/** One of the caller's own payslips, from an approved or paid run. */
export type MyPayslip = {
  pid: string;
  period_start: string;
  period_end: string;
  run_status: string;
  currency: string;
  gross_minor: number;
  statutory_overtime_minor: number;
  deductions: PayslipDeduction[];
  net_minor: number;
  query: PayslipQuery | null;
};

/** The totals of one tax year in one currency, derived from the payslips. */
export type PayslipYearToDate = {
  starts_on: string;
  ends_on: string;
  currency: string;
  payslips: number;
  gross_minor: number;
  deductions: PayslipDeduction[];
  net_minor: number;
};

/** `year_to_date` is null where no tax year start is configured: never a guess. */
export type MyPayslips = {
  payslips: MyPayslip[];
  year_to_date: PayslipYearToDate[] | null;
};

/** A query in payroll's list. */
export type PayslipQueryRow = PayslipQuery & {
  worker_pid: string;
  display_name: string;
  payslip_pid: string;
  run_pid: string | null;
  period_start: string | null;
  period_end: string | null;
};

/** The caller's own payslips and year to date; the read is audited. */
export function myPayslips(
  workerPid: string,
  init?: FetchLike,
): Promise<MyPayslips> {
  return api(ownPath(workerPid, true, "payslips"), init);
}

/** Flag one of your own payslips for payroll. Changes no amount. */
export function raisePayslipQuery(
  pid: string,
  comment: string,
): Promise<PayslipQuery> {
  return api(`/me/payslips/${pid}/query`, {
    method: "POST",
    body: { comment },
  });
}

/** Open payslip queries, oldest first (HR and payroll). */
export function listPayslipQueries(
  init?: FetchLike,
): Promise<PayslipQueryRow[]> {
  return api("/payslip-queries", init);
}

/** Close a payslip query. Changes no amount. */
export function closePayslipQuery(pid: string): Promise<PayslipQuery> {
  return api(`/payslip-queries/${pid}/close`, { method: "POST" });
}

function allocationWindow(from?: string, months?: number): string {
  const params = new URLSearchParams();
  if (from) params.set("from", from);
  if (months !== undefined) params.set("months", String(months));
  const query = params.toString();
  return query ? `?${query}` : "";
}

/** A person's allocations with each month's standing (WPM-R275). The person, their line managers, HR and resource managers. */
export function getWorkerAllocations(
  workerPid: string,
  from?: string,
  months?: number,
  init?: FetchLike,
): Promise<WorkerAllocations> {
  return api(
    `/workers/${workerPid}/allocations${allocationWindow(from, months)}`,
    init,
  );
}

/** The people of an organization with their allocations and month standings, by name (HR and resource managers). One page. */
export function listAllocations(
  organization: string,
  from?: string,
  months?: number,
  source?: string,
): Promise<Page<WorkerAllocations>> {
  const params = new URLSearchParams({ organization });
  if (from) params.set("from", from);
  if (months !== undefined) params.set("months", String(months));
  if (source) params.set("source", source);
  return apiPage(`/allocations?${params.toString()}`);
}

/** Move an allocation: tentative and confirmed either way, either to ended. HR and resource managers. */
export function setAllocationStatus(
  pid: string,
  to: "tentative" | "confirmed" | "ended",
): Promise<{ pid: string; status: string }> {
  return api(`/allocations/${pid}/status`, { method: "POST", body: { to } });
}

/** Remove an allocation made in error. HR and resource managers. */
export function deleteAllocation(
  pid: string,
): Promise<{ pid: string; deleted: boolean }> {
  return api(`/allocations/${pid}`, { method: "DELETE" });
}

/** One assignment as the allocation and grade panels need it: what it is, whether it is in force, and its grade. */
export interface AssignmentSummary {
  pid: string;
  job_title: string;
  department: string;
  fte_percent: number;
  current: boolean;
  is_primary?: boolean;
  starts_on?: string;
  ends_on?: string | null;
  grade_scale?: string | null;
  grade_band?: string | null;
  grade_pay_point?: number | null;
}

/** The jobs a worker holds and has held (the worker and HR). */
export function getWorkerAssignments(workerPid: string): Promise<{
  worker_pid: string;
  fte_total: number;
  assignments: AssignmentSummary[];
}> {
  return api(`/workers/${workerPid}/assignments`);
}

/** Change an assignment from `effective_on` (defaults to today), including setting or clearing its grade (WPM-R255). */
export function changeAssignment(
  assignmentPid: string,
  body: {
    effective_on?: string;
    grade?: { scale: string; band: string; pay_point?: number };
    clear_grade?: boolean;
  },
): Promise<AssignmentSummary> {
  return api(`/assignments/${assignmentPid}/change`, {
    method: "POST",
    body,
  });
}

/** Allocate a share of one of a worker's assignments (HR and resource managers, not for themselves). */
export function createAllocation(
  workerPid: string,
  body: {
    assignment_pid: string;
    source_ref: string;
    from_month: string;
    to_month: string;
    fte_centi: number;
    status?: "tentative" | "confirmed";
    pool_pid?: string;
    note?: string;
  },
): Promise<{ pid: string }> {
  return api(`/workers/${workerPid}/allocations`, { method: "POST", body });
}

export type WebhookDeliveryStatus =
  "pending" | "delivered" | "rejected" | "given_up";

export interface WebhookDeliveryCounts {
  pending: number;
  delivered: number;
  rejected: number;
  given_up: number;
}

export interface WebhookSubscription {
  pid: string;
  name: string;
  url: string;
  kinds: string[];
  secret_ref: string;
  secret_set: boolean;
  active: boolean;
  created_by?: string | null;
  deliveries: WebhookDeliveryCounts;
}

export interface WebhookDelivery {
  pid: string;
  subscription_pid: string;
  event_id: string;
  kind: string;
  subject: string;
  occurred_at: string;
  status: WebhookDeliveryStatus;
  attempts: number;
  last_status: number | null;
  last_error: string | null;
  next_attempt_at: string | null;
  delivered_at: string | null;
  replay_id: string | null;
}

export interface WebhookReplayResult {
  replay_id: string;
  queued: string[];
  already_delivered: string[];
  already_pending: string[];
  not_eligible: string[];
}

/** Outbound webhook subscriptions with delivery counts (administrators only; WPM-R151, WPM-R249). */
export function listWebhookSubscriptions(
  init?: FetchLike,
): Promise<{ kinds: string[]; subscriptions: WebhookSubscription[] }> {
  return api("/webhook-subscriptions", init);
}

/** Delivery outcomes for one subscription, newest first — never payloads (WPM-R249). */
export function listWebhookDeliveries(
  subscriptionPid: string,
  opts: { status?: WebhookDeliveryStatus; limit?: number } = {},
  init?: FetchLike,
): Promise<WebhookDelivery[]> {
  const params = new URLSearchParams();
  if (opts.status) params.set("status", opts.status);
  if (opts.limit !== undefined) params.set("limit", String(opts.limit));
  const qs = params.toString();
  return api(
    `/webhook-subscriptions/${subscriptionPid}/deliveries${qs ? `?${qs}` : ""}`,
    init,
  );
}

/** Replay an administrator-chosen batch of given-up deliveries (WPM-R250, WPM-D198). */
export function replayWebhookDeliveries(
  subscriptionPid: string,
  deliveryPids: string[],
): Promise<WebhookReplayResult> {
  return api(`/webhook-subscriptions/${subscriptionPid}/deliveries/replay`, {
    method: "POST",
    body: { delivery_pids: deliveryPids },
  });
}

export type PoolActualSource = "pool_owner" | "ppm";
export type PoolPlannedBasis = "active_claim" | "confirmed_allocations";
export type PoolVarianceStatus =
  "unknown" | "over" | "under" | "on_plan" | "withheld";

export interface PoolMonthVariance {
  month: string;
  /** `null` when withheld from this reader (too few people), which is not none. */
  planned_fte_centi: number | null;
  actual_fte_centi: number | null;
  variance_fte_centi: number | null;
  status: PoolVarianceStatus;
  actual_source: PoolActualSource | null;
  recorded_at: string | null;
  age_days: number | null;
}

export interface PoolCumulativeVariance {
  planned_fte_centi: number | null;
  planned_for_known_months_fte_centi: number | null;
  actual_fte_centi: number | null;
  variance_fte_centi: number | null;
  known_months: number;
  unknown_months: number;
  complete: boolean;
}

export interface PoolVarianceSeries {
  pool_pid: string;
  pool_name: string;
  source_ref: string;
  planned_basis: PoolPlannedBasis;
  months: PoolMonthVariance[];
  cumulative: PoolCumulativeVariance;
}

export interface PlannedVsActualReport {
  organization_ref: string;
  as_of: string;
  from: string;
  months: number;
  planned_basis: PoolPlannedBasis;
  series: PoolVarianceSeries[];
}

export interface RecordedPoolActual {
  pid: string;
  pool_pid: string;
  source_ref: string;
  month: string;
  actual_fte_centi: number;
  source: PoolActualSource;
  recorded_at: string;
}

/** Monthly and cumulative planned-versus-actual variance per `(pool, source)` (WPM-R260, WPM-D211). */
export function plannedVsActual(
  organization: string,
  opts: { from?: string; months?: number; pool?: string; source?: string } = {},
  init?: FetchLike,
): Promise<PlannedVsActualReport> {
  const params = new URLSearchParams({ organization });
  if (opts.from) params.set("from", opts.from);
  if (opts.months !== undefined) params.set("months", String(opts.months));
  if (opts.pool) params.set("pool", opts.pool);
  if (opts.source) params.set("source", opts.source);
  return api(`/capacity/planned-vs-actual?${params.toString()}`, init);
}

/** Record or update an aggregate pool-level actual FTE for `(pool, source_ref, month)` (WPM-R260). */
export function recordPoolActual(body: {
  pool_pid: string;
  source_ref: string;
  month: string;
  actual_fte_centi: number;
  source?: PoolActualSource;
}): Promise<RecordedPoolActual> {
  return api("/capacity/actuals", { method: "PUT", body });
}

export interface ServiceFloorRow {
  pid: string;
  organization_ref: string;
  service_ref: string;
  pool_pid: string;
  pool_name?: string;
  critical: boolean;
  minimum_fte_centi: number;
}

/** List configured critical-service minimum FTE floors for an organization (WPM-R258). */
export function listServiceFloors(
  organization: string,
  pool?: string,
  init?: FetchLike,
): Promise<ServiceFloorRow[]> {
  const params = new URLSearchParams({ organization });
  if (pool) params.set("pool", pool);
  return api(`/service-floors?${params.toString()}`, init);
}

/** Define or update a service's minimum FTE floor on a skill pool (WPM-R258). */
export function setServiceFloor(body: {
  service_ref: string;
  pool_pid: string;
  critical: boolean;
  minimum_fte_centi: number;
}): Promise<ServiceFloorRow> {
  return api("/service-floors", { method: "PUT", body });
}

/** Soft-delete a service floor (WPM-R258). */
export function deleteServiceFloor(pid: string): Promise<{ pid: string }> {
  return api(`/service-floors/${encodeURIComponent(pid)}`, {
    method: "DELETE",
  });
}

export interface ServiceDeliveryRow {
  pid: string;
  organization_ref: string;
  unit_ref: string;
  service_ref: string;
  pool_pid: string;
  pool_name: string;
}

/** List service delivery mappings (unit, service, skill pool) for an organization (WPM-R258). */
export function listServiceDelivery(
  organization: string,
  opts: { service?: string; pool?: string } = {},
  init?: FetchLike,
): Promise<ServiceDeliveryRow[]> {
  const params = new URLSearchParams({ organization });
  if (opts.service) params.set("service", opts.service);
  if (opts.pool) params.set("pool", opts.pool);
  return api(`/service-delivery?${params.toString()}`, init);
}

/** Record which organizational unit delivers a service using which skill pool (WPM-R258). */
export function setServiceDelivery(body: {
  organization_ref: string;
  unit_ref: string;
  service_ref: string;
  pool_pid: string;
}): Promise<ServiceDeliveryRow> {
  return api("/service-delivery", { method: "PUT", body });
}

/** Soft-delete a service delivery mapping (WPM-R258). */
export function deleteServiceDelivery(pid: string): Promise<{ pid: string }> {
  return api(`/service-delivery/${encodeURIComponent(pid)}`, {
    method: "DELETE",
  });
}

export interface ServiceReservationSlice {
  service_ref: string;
  reservation_bp: number;
}

export interface ServiceReservationsView {
  pool_pid: string;
  pool_name: string;
  operations_reservation_bp: number;
  slices: ServiceReservationSlice[];
  unassigned_bp: number;
}

/** Per-service breakdown of a skill pool's operations reservation (WPM-R258). */
export function getServiceReservations(
  poolPid: string,
  init?: FetchLike,
): Promise<ServiceReservationsView> {
  return api(
    `/skill-pools/${encodeURIComponent(poolPid)}/service-reservations`,
    init,
  );
}

/** Replace per-service basis-point slices of a skill pool's operations reservation (WPM-R258). */
export function setServiceReservations(
  poolPid: string,
  slices: ServiceReservationSlice[],
): Promise<ServiceReservationsView> {
  return api(
    `/skill-pools/${encodeURIComponent(poolPid)}/service-reservations`,
    { method: "PUT", body: { slices } },
  );
}

export interface PoolSlackCell {
  month: string;
  status: "slack" | "no_slack" | "unknown";
  free_fte_centi: number | null;
}

export interface CriticalConflictRow {
  pool_pid: string;
  pool_name: string;
  month: string;
  service_ref: string;
  minimum_fte_centi: number;
  claims: Array<{ claim_pid: string; source_ref: string; fte_centi: number }>;
  combined_fte_centi: number;
  /** `unknown` while a partner who has not answered for the month could still cover the gap. */
  standing: "below_floor" | "unknown";
  /** `null` when the standing is unknown. */
  shortfall_centi: number | null;
}

export interface ReallocationSuggestionRow {
  month: string;
  from_pool_pid: string;
  from_pool_name: string;
  to_pool_pid: string;
  to_pool_name: string;
  from_free_fte_centi: number;
  qualified_member_count: number;
  qualified_fte_centi: number;
  to_shortfall_centi: number;
  movable_fte_centi: number;
  matched_skills: Array<{ skill_pid: string; min_proficiency: number }>;
}

export interface CapacitySignalsReport {
  organization_ref: string;
  from: string | null;
  months: string[];
  slack_threshold_bp: number;
  pools: Array<{
    pool_pid: string;
    pool_name: string;
    cells: PoolSlackCell[];
  }>;
  critical_conflicts: CriticalConflictRow[];
  reallocation_suggestions: ReallocationSuggestionRow[];
  advisory: string;
}

/** Under-use (slack), critical-service claim conflicts, and advisory reallocation suggestions (WPM-R259). */
export function capacitySignals(
  organization: string,
  opts: { from?: string; months?: number; slack_threshold_bp?: number } = {},
  init?: FetchLike,
): Promise<CapacitySignalsReport> {
  const params = new URLSearchParams({ organization });
  if (opts.from) params.set("from", opts.from);
  if (opts.months !== undefined) params.set("months", String(opts.months));
  if (opts.slack_threshold_bp !== undefined) {
    params.set("slack_threshold_bp", String(opts.slack_threshold_bp));
  }
  return api(`/capacity/signals?${params.toString()}`, init);
}

export interface CapacitySettings {
  organization_ref: string;
  wip_limit: number | null;
  allocation_tracked: boolean;
  slack_threshold_bp: number;
}

/** The organization's capacity settings. */
export function capacitySettings(
  organization: string,
  init?: FetchLike,
): Promise<CapacitySettings> {
  return api(
    `/capacity/settings?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

/** Set the capacity settings. An absent `wip_limit` clears it, so a change of anything else sends the one in force. */
export function setCapacitySettings(body: {
  organization_ref: string;
  wip_limit?: number;
  slack_threshold_bp?: number;
}): Promise<CapacitySettings> {
  return api("/capacity/settings", { method: "PUT", body });
}

export type ExternalRequestKind = "partner_request" | "contractor_requisition";

export interface InternalFirstCheckBody {
  kind: ExternalRequestKind;
  requested_fte_centi: number;
  /** `unknown`: none was found, and a pool that could matter has no known standing for the month. */
  standing: "slack" | "no_slack" | "unknown";
  /** Each person counted once, so it can be less than the sum of the pools; `null` when unknown. */
  total_matching_slack_centi: number | null;
  matching_pools: Array<{
    pool_pid: string;
    pool_name: string;
    month: string;
    matching_fte_centi: number;
  }>;
  reason_required: boolean;
}

export interface InternalFirstReport {
  organization_ref: string;
  month: string;
  slack_threshold_bp: number;
  check: InternalFirstCheckBody;
  advisory: string;
}

/** Internal-first evidence check before a partner request or contractor requisition (WPM-R259, WPM-D210). */
export function checkInternalFirst(
  params: {
    organization: string;
    kind: ExternalRequestKind;
    month: string;
    requested_fte_centi: number;
    pool_pid?: string;
    role_profile_pid?: string;
    slack_threshold_bp?: number;
  },
  init?: FetchLike,
): Promise<InternalFirstReport> {
  const qs = new URLSearchParams({
    organization: params.organization,
    kind: params.kind,
    month: params.month,
    requested_fte_centi: String(params.requested_fte_centi),
  });
  if (params.pool_pid) qs.set("pool_pid", params.pool_pid);
  if (params.role_profile_pid) {
    qs.set("role_profile_pid", params.role_profile_pid);
  }
  if (params.slack_threshold_bp !== undefined) {
    qs.set("slack_threshold_bp", String(params.slack_threshold_bp));
  }
  return api(`/capacity/internal-first?${qs.toString()}`, init);
}

export interface InternalFirstDecisionRow {
  pid: string;
  organization_ref: string;
  request_kind: ExternalRequestKind;
  request_ref: string | null;
  pool_pid: string | null;
  role_profile_pid: string | null;
  month: string;
  requested_fte_centi: number;
  matched_slack_centi: number | null;
  /** The share in force when it was decided; `null` on rows recorded before it was kept. */
  slack_threshold_bp: number | null;
  decision: "proceed" | "use_internal";
  reason: string | null;
  decided_at: string;
}

/** Record an internal-first decision; proceeding despite matching slack needs a recorded reason (WPM-R259, WPM-D210). */
export function recordInternalFirstDecision(body: {
  organization_ref: string;
  kind: ExternalRequestKind;
  request_ref?: string;
  pool_pid?: string;
  role_profile_pid?: string;
  month: string;
  requested_fte_centi: number;
  decision: "proceed" | "use_internal";
  reason?: string;
}): Promise<InternalFirstDecisionRow> {
  return api("/capacity/internal-first/decisions", { method: "POST", body });
}

/** Recorded internal-first decisions for an organization, newest first (WPM-R259). */
export function listInternalFirstDecisions(
  organization: string,
  init?: FetchLike,
): Promise<InternalFirstDecisionRow[]> {
  return api(
    `/capacity/internal-first/decisions?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

export interface ScenarioLeverSet {
  budget?:
    | { kind: "change_percent"; from_month: string; delta_bp: number }
    | {
        kind: "change_amount";
        from_month: string;
        delta_minor: number;
        currency: string;
      }
    | { kind: "freeze"; from_month: string }
    | null;
  hiring_freezes?: Array<{
    scope:
      | { scope: "all" }
      | { scope: "unit"; name: string }
      | { scope: "role"; name: string };
    from_month: string;
    until_month?: string | null;
  }>;
  shortages?: Array<{
    scope:
      | { scope: "all" }
      | { scope: "pool"; pool_pid: string }
      | { scope: "unit"; name: string }
      | { scope: "role"; name: string };
    from_month: string;
    until_month?: string | null;
    loss_fte_centi: number;
    label: string;
  }>;
  recruitment_lags?: Array<{
    scope:
      | { scope: "default" }
      | { scope: "unit"; name: string }
      | { scope: "role"; name: string };
    lag_months: number | null;
  }>;
  priority_order?: string[];
}

export interface PlanVersionRow {
  pid: string;
  plan_pid: string;
  organization_ref: string;
  parent_plan_pid: string | null;
  parent_version_number: number | null;
  version_number: number;
  state: "draft" | "published";
  levers: ScenarioLeverSet;
  forecast_snapshot: {
    captured_on?: string;
    total_demand_lines?: number;
    total_target_headcount?: number | null;
    /** `null`: the forecast could not work it out, which is not none (as for the total below). */
    unmet_line_count?: number | null;
    unknown_line_count?: number;
    total_unmet_centi?: number | null;
    levers_applied?: string[];
    levers_not_applied?: string[];
  } | null;
  published_by: string | null;
  published_on: string | null;
  published_at: string | null;
}

export interface ComparedVersionRow {
  pid: string;
  plan_pid: string;
  plan_name: string;
  version_number: number;
  parent_plan_pid: string | null;
  parent_version_number: number | null;
  published_by: string | null;
  published_on: string | null;
  levers: ScenarioLeverSet;
  levers_applied: string[];
  levers_not_applied?: string[];
  total_target_headcount: number | null;
  headcount_delta_vs_first: number | null;
  total_unmet_centi: number | null;
  unmet_centi_delta_vs_first: number | null;
}

export interface VersionComparisonReport {
  count: number;
  versions: ComparedVersionRow[];
}

/** Copy a workforce plan into a new draft scenario recording its parent plan and version (WPM-R261). */
export function copyPlanAsScenario(
  pid: string,
  body: { name: string; rationale?: string },
): Promise<{
  pid: string;
  name: string;
  parent_plan_pid: string;
  parent_version_number: number;
  version_pid: string;
  version_number: number;
  state: "draft";
}> {
  return api(`/workforce-plans/${encodeURIComponent(pid)}/copy`, {
    method: "POST",
    body,
  });
}

/** List draft and immutable published versions of a workforce plan (WPM-R261, WPM-D212). */
export function listPlanVersions(
  pid: string,
  init?: FetchLike,
): Promise<PlanVersionRow[]> {
  return api(`/workforce-plans/${encodeURIComponent(pid)}/versions`, init);
}

/** Save scenario levers on the draft version of a workforce plan (WPM-R261). */
export function setPlanLevers(
  pid: string,
  levers: ScenarioLeverSet,
): Promise<PlanVersionRow> {
  return api(`/workforce-plans/${encodeURIComponent(pid)}/levers`, {
    method: "PUT",
    body: levers,
  });
}

/** Publish the current draft as an immutable numbered version (WPM-D212). */
export function publishPlanVersion(pid: string): Promise<PlanVersionRow> {
  return api(`/workforce-plans/${encodeURIComponent(pid)}/versions/publish`, {
    method: "POST",
  });
}

/** Compare 2 to 4 immutable published scenario versions side by side (WPM-R261, WPM-D212). */
export function comparePlanVersions(
  versionPids: readonly string[],
  init?: FetchLike,
): Promise<VersionComparisonReport> {
  const qs = new URLSearchParams({ versions: versionPids.join(",") });
  return api(`/workforce-plans/versions/compare?${qs.toString()}`, init);
}

/** Adopt a draft scenario as the active plan, archiving the previous active plan (WPM-R261). */
export function adoptScenarioPlan(
  pid: string,
): Promise<{ pid: string; status: "active"; archived_plan_pids: string[] }> {
  return api(`/workforce-plans/${encodeURIComponent(pid)}/adopt`, {
    method: "POST",
  });
}

export interface TemporaryCover {
  pid: string;
  category: "acting_up" | "secondment" | "interim";
  substantive_position_pid: string | null;
  starts_on: string;
  /** The planned last day, when one was set. */
  ends_on: string | null;
  /** The first day without the cover; `null` while no end is recorded. */
  actual_ended_on: string | null;
  end_plan: "return" | "recruit" | "abolish" | "not_decided";
}

/** The temporary cover recorded for one post. Names no person (WPM-R291). */
export function temporaryCovers(
  positionPid: string,
  init?: FetchLike,
): Promise<{ position_pid: string; covers: TemporaryCover[] }> {
  return api(
    `/positions/${encodeURIComponent(positionPid)}/temporary-covers`,
    init,
  );
}

/** Record when a cover ended and by which plan, or correct that; the arrangement is never deleted (WPM-D131). */
export function endTemporaryCover(
  coverPid: string,
  body: { actual_ended_on: string; end_plan: TemporaryCover["end_plan"] },
): Promise<{
  pid: string;
  position_pid: string;
  actual_ended_on: string;
  end_plan: string;
}> {
  return api(`/temporary-covers/${encodeURIComponent(coverPid)}/end`, {
    method: "POST",
    body,
  });
}

export interface GradeDifferenceItem {
  position_pid: string;
  position_number: string | null;
  cost_centre: string;
  title: string;
  worker_pid: string;
  worker_number: string;
  difference: "band_differs" | "pay_point_differs";
  post_grade: {
    scale: string | null;
    band: string | null;
    pay_point: number | null;
  };
  holder_pay_position: {
    scale: string | null;
    band: string | null;
    step: number | null;
  };
}

export interface GradeDifferencesSummary {
  held_positions: number;
  matched: number;
  band_differs: number;
  pay_point_differs: number;
  unknown_post_grade: number;
  unknown_holder_pay_position: number;
}

export interface PositionGradeDifferencesReport {
  organization: string;
  reconciled_automatically: boolean;
  summary: GradeDifferencesSummary;
  differences: GradeDifferenceItem[];
}

/** HR-only comparison of each held position's grade against its holder's own pay position (WPM-R255, WPM-D208). */
export function positionGradeDifferences(
  organization: string,
  init?: FetchLike,
): Promise<PositionGradeDifferencesReport> {
  return api(
    `/positions/grade-differences?organization=${encodeURIComponent(organization)}`,
    init,
  );
}

export const ANALYSIS_DIMENSIONS = [
  "organizational_unit",
  "engagement_basis",
  "role",
  "job_title",
  "band",
  "pay_point",
  "fte_band",
  "cost_centre",
] as const;

export type AnalysisDimension = (typeof ANALYSIS_DIMENSIONS)[number];
export type AnalysisMeasure = "headcount" | "fte" | "vacancy" | "cost";
export type AnalysisCostBasis = "salary" | "post_grade";

export type AnalysisFigure<T> =
  | { status: "shown"; value: T }
  | { status: "withheld" }
  | { status: "unknown" };

export interface AnalysisCellMeasures {
  headcount: AnalysisFigure<number> | null;
  fte_centi: AnalysisFigure<number> | null;
  vacancy_centi: AnalysisFigure<number> | null;
  cost_minor: AnalysisFigure<number> | null;
}

export interface AnalysisCell {
  key: string[];
  suppressed: boolean;
  measures: AnalysisCellMeasures;
}

export interface AnalysisMarginal {
  key: Array<string | null>;
  measures: AnalysisCellMeasures;
}

export interface AnalysisTable {
  organization: string;
  as_of: string;
  dimensions: AnalysisDimension[];
  cost_basis: AnalysisCostBasis | null;
  salary_visible: boolean;
  /** The one currency every cost figure is in; `null` when there is none to give: mixed currencies, or no cost. */
  currency?: string | null;
  min_group: number;
  cells: AnalysisCell[];
  marginals: AnalysisMarginal[];
  grand_total: AnalysisCellMeasures;
}

/** Combined-dimension workforce analysis with small-cell and complementary suppression (WPM-R256, WPM-D209). */
export function analyzeWorkforce(body: {
  organization: string;
  dimensions: AnalysisDimension[];
  measures: AnalysisMeasure[];
  cost_basis?: AnalysisCostBasis;
  as_of?: string;
  min_group?: number;
  filters?: Partial<Record<AnalysisDimension, string>>;
}): Promise<AnalysisTable> {
  return api("/analysis/workforce", { method: "POST", body });
}

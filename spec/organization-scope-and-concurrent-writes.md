# Organization scope on writes, subject access, concurrent writes and webhook endpoints (2026-12-01)

> **Status: built; tested except as WPM-T682 says.** Requirements **WPM-R302–R305**, decisions **WPM-D242–D244** and tasks **WPM-T681–T684**
> ([tasks.md](tasks.md)). The work was found in the working tree on 2026-11-30 as a large change with no requirement, decision or
> task, and it broke the integration suite (every enforcement test failed with `404` on its first write). It was held back, specified
> here, and fixed. What each part has and has not been tested for is in its task. The `doc/audits/antigravity.md` review that
> prompted some of it was not read by this record and is not evidence for it.

## Requirements

### WPM-R302 — A write into an organization needs that organization in the caller's scope

With sign-in on (`WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH`), a request that creates or changes a record belonging to an
organization is served only if the caller's scope contains that organization: their live memberships' organizations and, through
confederation edges, their descendants ([auth.md](auth.md)). Otherwise the answer is `404`, as for a scoped read, so the existence
of the record is not disclosed.

- **A persona by attribute is outside this rule.** A token whose `attrs` carry `hr`, `payroll`, `svc` or `access=admin`, or
  `occupational_health` (which records health requirements across organizations), is not scoped by memberships: the policy
  and the masking rules are their control. The test is `need_to_know::has_privileged_attrs` plus the occupational-health
  attribute, in one function (`is_org_unscoped`).
- **A person is never scoped away from their own record.** Reading a worker record and the subject-access export for the caller's
  own `person_ref` works whatever their memberships.
- The rule covers every controller that writes an organization's records (81 call sites in 19 controllers) and the worker record's
  read, update and status change, plus **every payroll run read and write** (`POST|GET /api/payroll-runs`, `GET /api/payroll-runs/{pid}`,
  `calculate`, `approve`, `pay`, `reopen`, `/payslips`, `/minimum-wage-check`, and `/overtime-check`) and benchmark comparison (`WPM-T666`):
  deployment-wide token attribute personas (`has_privileged_attrs`: `hr`, `payroll`, `svc`, `access=admin`) act across all organizations in list,
  detail, statutory checks, and transitions alike, while membership-scoped callers see and act only within their direct and inherited
  organizations (`404` outside; payslip masking and worker self-service unchanged). Sign-in off behaves as before: no scope.
- **A record about a person is in that person's organization.** A review and its feedback, a training enrolment, a
  development or succession record, a placement and its supervisor, an adjustment request, a 360° appraisal and its raters,
  and a rota assignment are written only with the person's organization in the caller's scope. A succession candidate also
  needs the plan's incumbent in scope, where the plan has one; a plan with no incumbent belongs to no organization.
- **A rota names no assignee outside the caller's scope.** A shift belongs to no organization, so `GET /api/shifts` lists
  each shift and its cover, which counts every seat, and names the assignments of the organizations a list would show the
  caller, and the caller's own.
- **A role in an organization reaches that organization (WPM-D312).** On a read that only an HR or payroll role by
  membership opened (the *Privileged* reads of [auth.md](auth.md)), the caller's scope is the organizations where they hold
  such a role, and what those contain; a plain membership elsewhere adds nothing. Another person's organization memberships
  are read the same way: by an `org_admin`, `hr_admin` or `payroll_admin`, for those organizations only.
- **WPM-D259 — Government audit goes through an anonymous compliance inspector, not a wider persona (the owner's decision,
  2026-12-10, WPM-T743).** The minimum-wage and overtime checks keep this rule (a `payroll` persona acts across organizations). A
  government entity audits through the separate `payroll_compliance_inspector` role (WPM-R316), which reads anonymous aggregates of
  finalised runs across every organization and is refused every other route ([payroll-compensation.md](payroll-compensation.md)).
- **A list follows its record (the owner's decision, 2026-12-25, WPM-T819).** An `hr`, `payroll`, `svc` or `access=admin` persona may open one
  worker, applicant or vacancy in any organization, so a list of them shows every organization's, with no membership
  (`controllers::list_scope`). The lists are: workers, the directory, the org chart and its size, the chain above and below a worker, possible duplicates,
  engagements with no end date, vacancies, applicants, expiring training, succession plans and their gaps, one talent pipeline, one learning path's progress, the skills
  matrix, skill gaps, training demand, interest in moves, ergonomic issues, working time, health clearance and compliance, and the headcount history. A caller
  by membership sees their own organizations in each, as before. **Where the single record is read by membership alone, so is its list**, whatever the token:
  rotas, groups, announcements, movements, resignations, flexible working, conversion plans, funding, pay-information and payslip queries, plans, capacity and key-person
  risk. The equality-monitoring summary also stays with membership. The occupational-health persona is not in the decision, so these lists show it its own organizations.
- **A view counts what its caller sees.** The workforce-intelligence `overview`, `capability`, `capability-analysis`,
  `metrics`, `insights`, `succession` and `pipelines` views count the people, plans, vacancies, placements and pipeline
  subjects of the organizations a list would show the caller (`controllers::list_scope`); a manager outside them is not
  named. `metrics`, `insights` and `GET /api/succession-plans/gaps` take `?organization=` to count one; an organization
  outside the caller's scope is `404`. The sittings of an application are read within its vacancy's organization (`404`
  outside). Payroll runs are read by the same four personas across organizations; occupational health sees those of its
  memberships. *Acceptance:* `tests/enforcement_org_scope.rs` reads each of these over two organizations.
- A deployment-wide stream, the audit trails, the retention report and sweep, and another person's organization memberships are
  for the unscoped personas, or for the person themselves; a membership-scoped caller is refused with `403`.

*Acceptance (records about a person):* `tests/enforcement_org_scope.rs` tries each of these writes about a person of another
organization (`404`) and of the caller's own, reads a shift of each, and reads an audit trail, an applicant's export and
somebody's memberships as the HR administrator of one organization who is a member of the other.

*Acceptance (lists):* `tests/enforcement_org_scope.rs` reads every list named above as each of the four personas with no membership, who see both of two
organizations, and as HR by membership, who sees one; compliance is read by the personas only, since its counts are for them. The same test holds that a group's list stays
with its members and that occupational health sees no other organization's workers.

*Acceptance:* a test, in its own process under a policy that allows every signed-in caller (so the scope rule alone answers), in
which a caller with one membership creates a worker in that organization and is refused (`404`) in another, an operator is not
refused, and the person reads their own record with no membership; a mutation check (the scope function made to allow all) fails it.
The 24 existing enforcement suites pass; the two that created workers with a membership-less token now give it a membership.
The same test shows a status change and an update of another organization's worker are `404` for a membership-only caller and reach
the deciding rule in their own. *Not tested:* a membership-only caller's *read* of another organization's worker, which the
need-to-know guard refuses (`403`) before the scope rule is reached, even under an open policy; and the 81 sites one by one.

### WPM-R303 — Subject access is for the subject, and for callers who may read pay unmasked and are HR or administrators

`GET /api/workers/{pid}/subject-access` discloses salary and payslips, so it needs two things. It needs an **unmasked read**
(a masked caller, HR alone, gets a *masked* export, below). And, new, the caller must be the worker themselves, or hold the
`hr`, `svc` or `access=admin` attribute, or an `hr_admin` or `org_admin` membership in the worker's organization; a payroll-only caller is
refused, because [auth.md](auth.md) excludes payroll from HR, adjustment, injury, review and PADR records and the export holds them all.
In effect it is served in full to the worker, a service token, an administrator, and a caller who is both HR and payroll. An HR persona
alone, and an HR admin by membership, get a **masked export**: the worker's salary and currency are redacted, the sections that hold money
(`payslips`, `payslip_queries`, `pay_position`, `contractor_details`, `expense_claims`, `expense_items`) are replaced by a note, and the
export says `"masked": true` and names the withheld sections; the audit action is `subject_access_exported_masked`. Payroll alone and a
stranger are refused (`403`). The export of a candidate's data is limited to
candidates who applied to a requisition in the caller's scope, unless the caller is an unscoped persona. On erasure the free-text
reason of a worker's leave requests is scrubbed (WPM-D22).

A pulse-survey result also follows the repo's complementary-suppression rule (WPM-D35): where the total is shown, what it holds
beyond the shown departments is nothing or at least the floor; further departments, smallest first, and failing that the total,
are hidden until it is, so hidden departments cannot be worked out by subtraction (WPM-T730). Wellbeing uptake is for HR,
counts the organizations where the reader holds that role, and withholds a small group (WPM-D313).

*Acceptance:* `tests/enforcement/subject_access.rs` (the worker, a service token, an administrator and an HR-and-payroll caller
get the full export; HR alone and an HR admin by membership get a masked one with the salary redacted and the money sections withheld; payroll alone and a stranger do not; with the new gate removed the
payroll-only case fails it); the candidate scope in `tests/enforcement_org_scope.rs`; the personal-data inventory test; the pulse test
asserts the complementary cell.

### WPM-R304 — Concurrent changes to one record serialise

Two requests that change the same state at once must not both succeed where the rules allow only one. The service takes a row lock,
or a transaction-scoped advisory lock, and re-reads the state under it, for: a worker's manager (no two requests may close a
cycle); a worker's status change; a payroll run's calculation and lifecycle (WPM-T667); an expense claim's items and submission;
a learning-path enrolment per worker; a rota swap's acceptance against its cancellation; a worker's time entries (the 24-hour day
cap, WPM-R4), leave approval (the balance, WPM-R5) and shift assignments (no double booking, WPM-R6); and a plan's status, an
escalation, an engagement's extension and end decision, a conversion plan, and an allocation, which are refused rather than written over when
they changed meanwhile (WPM-T821). A shift list filters by date
in the database before its limit, so older shifts never hide the day asked for, and never exposes a leave's kind or dates to a
scheduler (WPM-D29, WPM-D73).

*Acceptance:* for each, a test that sends the two requests at once and sees one succeed, and fails with the lock removed.
**Met for all nine** (`tests/requests/concurrent_writes.rs`): status change, manager, time entry, shift assignment, path
enrolment, leave approval, expense claim submission, swap acceptance and payroll calculation. Not raced: a swap's cancellation
against its acceptance, an expense item added against a submission, and a payroll approval against a calculation.

**Extended (2026-12-24, WPM-T771)** to flexible-working decisions and their yearly limit, resignations, individual goals, a position's holder,
requisition and grade, and a leave request for days already asked for (WPM-R325). The people a flexible-working move concerns are told in its own transaction. A performance
review's goals and feedback are refused once it is shared, judged under the review's lock, so what the person was shown does not change afterwards.
*Acceptance:* a test for each holds the row's lock, changes the row once a request is waiting for it, and sees the request refused; not raced: a rescinded
resignation, a goal's edit, and a position's grade.

### WPM-R305 — A webhook endpoint is https and not local in production

Creating or changing a webhook subscription refuses an endpoint that is not `https`, or whose host is `localhost`, `127.0.0.1` or
`::1`, unless the environment is not production-like (development, test) or is `demo`.

*Acceptance:* a unit test of the check over the schemes and hosts, in both modes (`controllers/webhooks.rs`).

## Design decisions

### WPM-D242 — Scope by membership, exempt by attribute, `404` outside

The existing rule for scoped reads is `404` for an organization the caller cannot see, so a write uses it too: one answer for read
and write, nothing disclosed by the difference. Personas by attribute are exempt because the ABAC policy, not memberships, is
their control, and because the tests and the demo depend on an HR or service token acting across organizations; scoping them by
membership would make every operator hold a membership in every organization. A list asks the same question as its record (WPM-T819): a
persona who may open each record was told that there were none, which reads as "nobody", not as "not shown to you". **Rejected:** scoping the operators as well (an
operator would need a membership per organization); a `403` outside scope (it would say the record exists).

### WPM-D312 — A role in one organization does not travel with a plain membership of another (2026-12-31)

A read for HR and payroll is opened by holding the role somewhere, and was then scoped by every membership, so an HR
administrator of one organization who was also a member of a second read the second's applicants and audit trail. The guard
now records that a role opened the request, and the scope is taken from the memberships that hold it. **The owner may change
this**: a deployment that serves one family of organizations, and wants any membership to widen an HR reader's view, would
give that person the role in each. **Rejected:** asking each of the privileged handlers to check the role (one that forgot
would be open).

### WPM-D243 — Subject access follows the record-level rules, not the masked fallback

The export gathers every table keyed to a person, so its audience is the narrowest audience of any table in it, not the widest:
the subject, and callers who are both entitled to HR records and may read pay. That excludes a
payroll-only caller (not HR). HR alone is entitled to the record but not to pay, so it gets the export with the money withheld rather
than a refusal (owner's decision, 2026-12-02): HR can answer a subject-access request without payroll, and cannot see pay by it.
**Rejected:** refusing HR alone (it could not answer the request).

### WPM-D244 — A lock, then a re-read, inside one transaction

A check made before the transaction can be stale by the time the write lands. The state is read again under the lock, in the same
transaction as the write. **Rejected:** retrying on a unique-key violation (not every rule is a unique key); an application-level
mutex (it holds only within one process).

### WPM-D271 — Two people writing one record name the revision they read (2026-12-24)

A lock settles which of two writes comes first; it does not tell the second writer that the words changed. A yearly review and a proposed goal
are written by two people, and each signs or agrees the other's words. So a read of either carries a **revision**, a hash of the content itself
(`rules::revision`), and a change, a signature or an agreement names the revision its writer read. Another revision is refused `409`, and none
is refused `422`. A review has two: `revision` is its content, which a change replaces, and `sign_revision` is the content with the objectives,
which a signature is also given to. The person's comment and the first of two signatures make neither
old. The browser waits for a fresh read after a review save because the save returns only the content
revision. Dropping an edit must restore the latest saved words, and signing must use the revision that
includes the objectives (WPM-T803). **Rejected:** a
counter in a column (a migration, and every writer must remember to raise it); `updated_at` (these writes do not set it, and it says that a
row changed, not that its words did); `If-Match` with an `ETag` (one read carries many goals, each with a revision of its own);
the last write wins (a person could sign words they never saw).

## Tasks

[WPM-T681–T684](tasks.md): the organization scope on writes (T681); subject access and the gates around it (T682); the
concurrent-write tests (T683); the webhook endpoint check (T684).

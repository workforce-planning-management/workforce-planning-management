# Announcements, insights and the CEO dashboard (WPM-R47–R49)

Telling people things, saying what the numbers mean, and one screen for the
person at the top. Delivered as WPM-T69, T74, T82–T86.

## WPM-R47 — Announcement feed

*As a person I read my organization's news; as an editor I post it.*

- Plain text only (title ≤ 200, body ≤ 5000): the API stores a body verbatim
  and the UI shows it escaped with line breaks, so a post can never carry
  markup. Pinned first, then newest published; optional **publish day** and
  **expiry day** (live from the publish day through the expiry day inclusive).
- Everyone who can read an organization reads its **live** posts. **Posting,
  editing, retiring and seeing scheduled or expired posts belong to the
  organization's `hr_admin` / `org_admin`** when auth is on.
- **Department audience:** a post may be aimed at one department; only that
  department (case-insensitive) and editors see it — enforced from the
  caller's own worker records when auth is on; `?department=` previews it.
- **Links:** up to three `{label, url}`, **https only** (no `http:`,
  `javascript:`, `data:`, protocol-relative or spaced addresses); the UI
  re-checks and opens them `rel="noopener noreferrer"`. (There is no file
  storage, so no uploads.)
- **Read receipts** (WPM-D35): a person marks a post read and sees which they
  have read; **editors see only a count, never who**. A post for another
  department is a 404 to someone outside it.
- `POST|GET /api/announcements` (`?organization=&department=&include=all`),
  `GET|PUT|DELETE /api/announcements/{pid}`,
  `POST …/read`, `GET /api/workers/{pid}/announcement-reads`. UI:
  `/announcements`, a latest-three panel on the signed-in home page.

## WPM-R48 — CEO dashboard

*As the CEO I see the state of the workforce on one screen, with no
scrolling, on an iPad.*

- `/ceo`: **six tiles** — headcount (with change over the period), turnover,
  open vacancies (+ median time-to-fill), succession gaps, a six-month
  headcount line, and the top insights. A **period** control (30 calendar days · 90
  calendar days · 12 months · year to date; default 12 months) applies to turnover,
  leavers, time-to-fill, the headcount change and the insights; it is in the
  URL (`?range=`). Every tile links to the page behind it.
- **Fits one screen** (WPM-D36): sized for an **iPad (9th generation), 2160 ×
  1620 device pixels = 1080 × 810 CSS pixels at 2×**. Sizes are in `em` off
  the viewport's short side with a grid that shares the height, so the same
  layout fits that screen and a literal 2160 × 1620 one.
- **Which organizations** (WPM-D301): for a reader of one organization the
  succession gaps, metrics and insights are asked for by that organization;
  for a reader of several, the screen says that the figures cover every
  organization they can see.
- No new numbers: the figures are the existing views. A figure that cannot be
  loaded shows "—", never 0. The trend is month-end headcount computed from
  hire and termination dates, so it needs no snapshot job.
- Charts follow the data-viz method: one 2 px series with a direct end label
  and no legend box, hairline grid, hover/touch crosshair, a visually hidden
  data table, the reference palette's light and dark tokens (the series colour
  validated in both modes), status shown as icon + label, never colour alone.

## WPM-R49 — Workforce insights

*As HR I see which of the numbers deserve attention, and what to look at
next.*

- `GET /api/workforce-intelligence/insights?from=&to=` derives findings from
  the shared metrics ([`/metrics`](glossary.md#metrics), WPM-T44): high
  turnover (≥ 20%), headcount shrinking or growing (≥ 10%), spans of control
  too wide (> 12) or narrow (< 3), slow time-to-fill (> 60 calendar days). Thresholds
  are published heuristics (`thresholds` in the payload), not benchmarks. A
  metric that is unknown yields no finding.
- Each finding has a stable `code`, the English text, and **`params`** (the
  figures), so the UI renders it in the viewer's language from
  `insights.<code>.observation|suggestion` strings and falls back to the
  server's English for a code it does not know.

## Design decisions

- **WPM-D35 — Read receipts count; they do not watch.** A reader sees their
  own reads; editors get a number. Reads are the person's data: exported and
  erased with them.
- **WPM-D36 — A dashboard is a view of existing derivations, and it fits.**
  It adds no figures of its own; it is tested at its target viewport(s) for
  page scroll **and** for any tile clipping its own content (tiles hide
  overflow, so a page-level check alone would miss it).
- **WPM-D301 The CEO dashboard has no organization picker.** The open-requisitions read takes no organization, so a picker
  would mix scopes. With one organization the other reads name it; with several the screen says it covers them all.

## Policies and acknowledgements (WPM-R156; spec round WPM-T268, built WPM-T283)

- **A policy** has versions; a **version** has a title, an effective date and an audience (all workers, a department, a role
  profile, an organization). The text is held by reference (a document the deployer keeps); WPM stores no policy body.
- **An acknowledgement** is one worker saying they have read one version, dated. A new version needs a new acknowledgement; the
  worker sees what is waiting for them, and an overdue one is flagged, not forced.
- **Counts for managers, the named record for HR** (WPM-D105): a manager sees how many of their team have acknowledged a version and
  how many have not, with the floor; **HR sees who**, because evidence is sometimes required, and that read is audited. A worker sees
  only their own.
- **Not done.** No e-signature (an acknowledgement is not a signed contract term), no quiz, no policy authoring. Delivery: WPM-T283.

**Built (WPM-T283).** Migration `m20261024_000089_policies` (`policies`, `policy_versions`, `policy_acknowledgements`; **no column for
policy text**), `rules::policy` (pure), `controllers/policies.rs`.
- **Policies and versions.** `GET|POST /api/policies`, `POST /api/policies/{pid}/versions` (HR and the like write; any signed-in
  caller in the organization reads). A version is numbered by the service, never edited (a change is a new version), and holds a
  title, a `document_ref` (a reference with no spaces, so a sentence cannot be pasted in), an effective day, an audience and the
  calendar days allowed to acknowledge (1 to 365, default 30). **Audiences built:** `all`, `department` and `job_title` (matched
  whatever the case and the spaces around it). The spec's "role profile" and "organization" are not built: a policy belongs to one organization already,
  and WPM has no worker-to-role-profile link to match on.
- **What a worker is asked.** The **newest version in force** of each policy aimed at them (`current`); a version not yet in force
  is not asked about, and an older one is superseded. Standing is `done` (with the day), `waiting` (with the day due) or `overdue`
  (with calendar days late): flagged, never forced; a late acknowledgement is just `done`. The days allowed count from the version's effective
  day, or from the worker's first day when that is later (WPM-T823).
- **The acknowledgement is the worker's own act.** `POST /api/me/policy-acknowledgements` (body `version_pid`) and `GET
  /api/me/policies` resolve the worker from the caller's token; there is no route that acknowledges for someone else, so HR cannot.
  Only the newest version in force can be acknowledged (422 otherwise); a version not aimed at them is 404; idempotent, the first day
  kept; audited in the same transaction. `GET /api/workers/{pid}/policies` is the same list for the worker or HR to read.
- **Counts for a manager (WPM-D105).** `GET /api/workers/{pid}/team-policy-counts?version_pid=`, read as the manager `{pid}`: of
  their direct reports in the audience (employed today), how many have acknowledged and how many have not, from the floor (10); with
  fewer in the audience, `withheld`, because two numbers would name them. Someone other than the manager needs HR's access. The
  manager needs no organization membership to read their own team's counts.
- **The named record, HR only.** `GET /api/policy-versions/{pid}/acknowledgements` lists everyone in the audience with the day they
  acknowledged or null; it is need-to-know "privileged" and **every read is audited** (`policy_acknowledgements_read`, with the size of
  the audience, not the names).
- **Subject access and erasure.** The export lists the person's acknowledgements; erasure deletes them. Policies and versions stay.
- **Renaming (WPM-T291).** `PATCH /api/policies/{pid}` (body `name`) corrects a policy's name: 1 to 120 characters after trimming, unique
  within the organization (its own name is not a clash). Versions, their titles and every acknowledgement are unchanged. HR only;
  audited (`policy_renamed`) in the same transaction, and refused if the audit cannot be written.
- **The reminder (WPM-T291).** The task `policy_reminders [days_ahead:0-30] [as_of:YYYY-MM-DD]` (default 3 calendar days) tells a
  worker, by an in-app notification of kind `policy_due`, that the newest version in force aimed at them is waiting, once its day due
  is within the window or has passed (`rules::policy::remind_now`). Even overlapping runs send and count only one reminder per worker and version (WPM-T851). Nobody
  who has acknowledged, was not employed that day or has been erased is told. The message names the policy and the day due and holds
  no policy text; it forces nothing. The service scheduler runs it daily when enabled ([deployment](operations/deployment.md)).
- **Not built:** role-profile audiences; an acknowledgement requirement on joiners' checklists; the document reached through WPM (only
  the reference is held); a second reminder for a version that stays unacknowledged; a manager's reminder about their team.


### Design decision

- **WPM-D105 — Acknowledgements are counted for managers.** Managers see how many have acknowledged a version; the named record is
  HR-only and audited. This follows WPM-D35: a read or an acknowledgement is the worker's own data, and a count does not watch.

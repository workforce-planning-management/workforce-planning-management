# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Security

- Signing out now ends the session at the authentication service; before, only the browser's cookie was cleared.
- The session's CSRF value is kept in an httpOnly cookie and sent with the token exchange. The privacy notice names it.
- The planning overview no longer shows figures from outside the chosen organization.
- A sign-in link opened in another browser asks for confirmation before it signs in.
- The organization shape screen shows "withheld" for a headcount, span or change the service withholds.

### Changed

- The CEO dashboard asks for one organization by name, or says that it covers all the reader can see (WPM-T933).

- Raised the combined line coverage minimum from 95% to 96.35%. New tests exercise delayed and
  failed writes for contacts, leave, adjustments, expenses, planning, conversions and yearly reviews, partial backup
  reads, and the server's locale handling (WPM-T803).

- `pnpm check` now fails on warnings. Replaced deprecated template declarations, class directives
  and the sign-in form action with their Svelte 5 and SvelteKit 3 equivalents (WPM-T855).

- Aligned CI, the UI container and Pages on pnpm 12.31.0 (WPM-T846).

- Refreshed the OpenAPI document for service 0.4.2. The schema is unchanged (WPM-T847).

- Updated the Lily date-time and time-zone pickers to 0.4.1 and refreshed the transitive dependencies (WPM-T846).

- Updated `@lilydesignsystem/*`, `@sveltejs/kit 3.7.0`, `@sveltejs/vite-plugin-svelte 7.4.0`,
  `@sveltejs/adapter-node 6.0.8`, `svelte 5.63.0`, `svelte-check 4.8.2`, `vite 8.4.6`, `globals 17.15.1`, and
  `typescript-eslint 8.77.0` (holding `typescript` at `^6.0.3` for `typescript-eslint` and `svelte-check`
  compatibility) (WPM-T835).
- **Hardened UI container image and release packaging** (WPM-T715, WPM-R331, WPM-R333, WPM-T834): refreshes Debian
  security updates in runtime stage, strips package managers, uses explicit numeric `USER 10001:10001`, supports
  `NODE_IMAGE` override for Docker-Hub-free builds (`deploy/base/`), and is built, scanned, exported as a portable
  `.oci.tar` archive, given a CycloneDX 1.5 SBOM and SLSA v1.0 provenance, and signed by `scripts/container-release.sh`.

### Fixed

- A leaver's record page shows and acts on only the person in the address; closing a consultation starts empty and
  asks first (WPM-T910).

- A failing sign-in service is reported as unavailable, not as signed out (WPM-T910).

- A downloaded CSV keeps its file name, and two dates are shown in the reader's format (WPM-T910).

- Unknown and withheld figures on the planning and capacity screens are worded as such, never shown as zero or
  none (WPM-T930, WPM-T931).

- Levers that were not applied are explained in the reader's language instead of as codes (WPM-T930).

- A paused webhook subscription no longer offers a replay (WPM-T934).

- Sign-in keeps the authentication service's CSRF token and sends it when the session is exchanged; sign in again
  after upgrading (WPM-T880).

- The planning overview reads workforce figures and succession gaps for the chosen organization (WPM-T883).

- Workforce analysis shows no cost when the currency is unknown or mixed (WPM-T884).

- Saving scenario levers keeps the levers the form does not edit; versions can be compared across plans;
  publishing asks first (WPM-T881).

- Planned versus actual covers a chosen period; a new actual starts blank; month fields take a month (WPM-T882,
  WPM-T885).

- Unknown spare capacity and unknown service floors are said, not shown as none or met (WPM-T883).

- A change of organization or subscription takes the previous records down; a failed read says so and can be
  retried (WPM-T885).

- The webhook delivery list asks for the newest 500 and says when it is full (WPM-T885).

- The worker page refreshes the engagement after a conversion decision and the
  department and employment type after completion. Proposals wait for the
  current write. Confirmation names the worker number, intent and target date
  and leaves out the reason. A failed refresh can be retried without repeating
  a change (WPM-R98, WPM-T803).
- A failed programme report leaves the contingent workforce figures available,
  and vice versa. A list that was closed cannot replace a newer list of worker
  numbers. The page distinguishes withheld programmes from an empty report
  and formats funding months for the reader (WPM-R83, WPM-R86).

- On the planning page, a refused change leaves the saved objective links on screen.
  A slow save preserves newer edits to an objective or tolerance. A forecast, cost,
  alignment, tolerance or history that fails to load can be retried independently.
  Switching plans clears the previous plan's draft fields. Archiving, deleting demand
  and raising or deciding an escalation now ask first. Wide tables scroll by keyboard
  on phones, and the page formats FTE figures for the reader (WPM-T803).
- When a forecast suggests converting a contract to a permanent post, it now shows
  current contractor and fixed-term FTE separately and links to the HR funding
  view in the same language (WPM-R63).

- Leave and adjustment requests keep later edits when a save finishes. A refused agreement keeps
  the practical note. Cancelling leave, declining an adjustment, and marking one in place ask first.
  Retrying a failed refresh only reads. Sick leave never displays a reason (WPM-T803).
- The leave balance table scrolls by keyboard on narrow screens. Adjustment questions have visible
  labels. Worker tables and the leave calendar wait for their data, training links require HTTPS,
  and certificate dates follow the page locale (WPM-T803).

- Expense forms keep draft titles and items when an earlier save finishes. Irreversible decisions
  ask for confirmation by claim title. Failed reads can be retried without repeating a write (WPM-T803).
- Yearly reviews wait for a fresh read before signing. Later comments and objective titles survive
  earlier saves. A person can drop a comment edit or an objective draft separately. An objective
  drafted while the other person signs stays available to copy (WPM-T803).

- Saving contact details, an emergency contact, or a backup keeps any text entered while the reply
  was pending. The forms prevent overlapping writes. A failed refresh drops obsolete records and
  offers a read-only retry. The backup list, today's cover, and the colleague picker can each load
  independently (WPM-T803).

- Changing an expense filter or directory search immediately clears the old list and its next-page cursor (WPM-T849).

- Payroll shows the organization, asks before approval and payment, and approves only the calculation reviewed, after all
  pages of exceptions have loaded. Changing runs or recalculating clears the wage check. Each offer keeps its own worker
  number (WPM-T830).
- Coverage rejects empty unit and browser measurements (WPM-T831).

### Added

- Scenario comparison shows how each version differs from the first chosen (WPM-T930).

- The positions screen lists a post's temporary cover and records when it ended (WPM-T932).

- The slack threshold can be set from the capacity signals view (WPM-T931).

- Workforce planning screens: scenarios, levers, versions and comparison, workforce analysis, capacity signals,
  planned versus actual, and a planning overview (WPM-R254–R266, WPM-T553–T573).

- The overtime check says when nobody has set whether daily overtime counts towards the week, in every language (WPM-T826). The translations other than English are the AI assistant's and were not
  read by a speaker.

### Fixed — a write that cannot be taken back asks first (WPM-T828, 2026-12-24)

- **Asked about first, by name:** retiring a rota, an announcement, a mandatory-learning requirement or coverage evidence, withdrawing a resignation, revoking a credential,
  completing a joiner's or leaver's record, and removing a pay category. Each was one click.
- **Role profiles:** choosing another profile quickly no longer shows the first one's skills or coverage under the second one's name.
- **Role profiles and Learning:** a part that cannot be read says so in its own place, and the other parts still show. "No learning paths" is said only when the list was read.

### Fixed — an allowance that is not recorded says so (WPM-T794, 2026-12-24)

- "My time off" shows "unknown" where no allowance is recorded. The cell was empty. The page's type now comes from the service's document, which says it can be absent.

### Fixed — what tests of the untested writes found (WPM-T803, 2026-12-24)

- **A leaver's checklist:** a reason typed for skipping one item is not left for the next. The reason for leaving and the handover trail are words in the page's
  language, not codes. Cancelling the record asks first.
- **Closing a health entitlement** asks first. It was one click.
- **Lists typed with an Arabic, Chinese or Japanese comma** are split in mandatory learning, health entitlements and cutovers too. They were saved as one entry.
- **"None recorded" is said only when the list was read.** Fifteen panels and pages, such as emergency contacts, backups, expense claims, job level and seats, also said it while
  the answer was on its way or after it failed. An on-call panel that cannot be read says so.
- **HR for more than one organization:** the goals and yearly-review roll-ups, the learning budget and the separation export offer each of them. They read only the first.
- **Changing the organization** clears the other one's recognised bodies, seats and groups, also when the new ones cannot be read. A group's members are not shown under
  another group.
- **Two jobs on `/me`:** choosing the other record starts every panel again, so nothing typed for one is sent for the other.
- **Groups:** when naming the lead fails, the group is there to join and is not made twice.
- A contractor's rate reads "£450.00 per day", not "/ per day". Counts and measures use the page's number format.

### Added — line coverage of unit and browser tests together (WPM-R327, WPM-T803, 2026-12-24)

- `pnpm run coverage` runs both suites, joins them line by line, lists the files with the most lines not run, and fails below 95%. Measured: 95.35%.
- Development dependencies: `@vitest/coverage-v8`, `@bcoe/v8-coverage` and `ast-v8-to-istanbul` (all MIT).

### Fixed — English text left in every language (WPM-R94, WPM-T781, 2026-12-24)

- **Field names, card titles and notices that were English in every language are translated:** skill lists and their levels, the occupation search, past roles and
  levels, plan and change boards, what a demand line serves, "never" and "any".
- **How the service worked something out** is shown as its own words, says so, and is read by a screen reader as English.
- **Buttons that showed only ✓, ✕ or +** have a name. Counts use the page's number format.
- The competencies a new 360 starts with are in the page's language, and may be separated by an Arabic or Chinese comma.
- New text in 21 languages was translated by AI and has not been reviewed.

### Fixed — refusals are said, and nothing irreversible is one click (WPM-T822, WPM-T824, 2026-12-24)

- **A change you may not make says so** on six pages that showed nothing.
- **Asked about first:** removing a qualification, making somebody permanent, and the retention sweep, which deletes for good.
- **Goals:** a check-in can mark a measure done or not, and a typed value is never dropped. Somebody who changed job starts from the job they have.
- **360 reviews:** scores and comment start empty for each rater. They used to start at 3, and one rater's comment stayed for the next.
- **Announcements** go on past the first twenty.
- **Changing the organization** closes a joint pay assessment that was being recorded for the other one.
- **Nothing is sent that is not on the page:** a funding date hidden by a later choice, or a consultation reference typed for another AI feature. A consultation's
  size and dismissals start empty, not at 0.
- **What is shown is what is recorded:** an aspiration's visibility after a failed change, an equality answer set back to unanswered, one consultation's dates under
  another, and a capacity demand that is not known (`?`, not 0).
- A skill added by search keeps the level you declared. A review is named by its cycle and period. Enter in the occupation search searches.
- New text in 21 languages was translated by AI and has not been reviewed.

### Changed — a page downloads one language (WPM-R328, WPM-T782, 2026-12-24)

- **The text of the other 24 languages is no longer downloaded.** They were 737 kB compressed on every first visit; one language is at most 62 kB. A language that
  cannot be fetched shows the page in English.
- `pnpm run build` now fails when a page's script files grow past a size budget (`scripts/size-budget.mjs`).
- **Worker's page:** each section shows when its own answer arrives, and an action reads again only the sections it can change, not all fourteen.

### Fixed — a double click or a retry does a thing once (WPM-R326, WPM-T778, 2026-12-24)

- **Pressing twice sends one request.** The second press shares the first one's answer. Each click used to have a key of its own, so a double click could make two
  records.
- **Trying again after a failure repeats the same request under its first key,** so a change whose answer was lost is not made twice. This holds for ten minutes, or until
  another change succeeds.
- A change that takes more than a moment shows "Saving…" (translated by AI, not reviewed).

### Fixed — typed text survives a reload and a refusal (WPM-R326, WPM-T777, 2026-12-24)

- **Yearly review:** adding or agreeing an objective, or saving a comment, no longer empties what you typed and had not saved. The review cannot be signed while there is
  unsaved text; save it, or drop it.
- **When the other person changed the review or the goal while you were writing,** the page shows what it says now and keeps your text; saving again replaces theirs.
  Before, the last one to save won without a word, and a goal could be agreed in words the reader had not seen.
- When the review was signed while you were writing, your text stays on the page to copy.
- **Planning:** an escalation or decision note stays when it is refused, and saving one tolerance leaves what is typed in the others.
- Skills ticked and not saved stay when the framework role is chosen again.
- The eight new messages are translated by AI and not reviewed.

### Fixed — a failed read is never shown as none (WPM-R326, WPM-T779, 2026-12-24)

- When your organizations cannot be read, every page says so and offers to try again. Before, pages said that you belong to none.
- The workforce page, the home page and the organization chart say what could not be read in its own place, and show the rest: leave can be decided while the
  working-time read is down.
- **Choosing another organization clears the last one's records at once.** When the new ones could not be read, the old ones used to stay under the new name, with
  their buttons (coverage evidence, qualifications, mandatory learning, injury records, consultations, decision gates).
- One skill's training hours can no longer be saved to another after a failed read.
- Allocations, plans, announcements and the lists that forms choose from say when they could not be read. A weekly pace outside the range keeps its field.
- An announcement is no longer marked unread when what you have read is not known.
- The proxy answers `502`, not `500`, when the demo service is down, and the sign-in page says that the request failed when the authentication service is.
- The three new messages are translated by AI and not reviewed.

### Fixed — numbers are read or refused (WPM-R326, WPM-T780, 2026-12-24)

- "12 or so", "2.5" or "about 3" in a whole-number field is refused, and the message names the field. Before, wellbeing rules, injury records, mandatory
  learning, qualification levels and the pay point lookup dropped it, cut it short or sent it as something else.
- **A course fee, a learning budget, a plan's benefit and a minimum cover are typed as ordinary amounts** ("1,250.50"), read with the currency's own minor unit. They
  used to be asked for in cents, or read as such.
- Digits of any script are read on any page, the full-width digits of a Japanese keyboard included.
- A qualification framework and its level are asked for together; one without the other was dropped without a word.
- The two new messages are translated by AI and not reviewed.

### Changed — succession plans and expiring certificates are paged (WPM-R306, WPM-T785, 2026-12-24)

- The development page shows the first 500 of each and offers the rest, instead of stopping without a word.

### Added — benefits a payroll run did not deduct (WPM-T772, 2026-12-24)

- After a calculation, the run's page lists each benefit cost left off the payslips because it is in another currency than the pay (translations AI-written, not
  reviewed).

### Changed — which record a page is about (WPM-R318, WPM-T817, 2026-12-24)

- My payslips, My goals, personal development reviews and development plans ask a person with several records which one they are about, and the links from My
  profile keep the choice. What is waiting on My profile covers every record.
- A goal proposed from a skill gap or a review goes to the record it is about; before, it went to the default one.

### Fixed — too many requests (WPM-T811, 2026-12-24)

- When the service refuses a request because there were too many, the page says so and to wait a minute, in every locale (AI-written, not reviewed).

### Changed — what an employee does for themselves (WPM-R318, WPM-T761, WPM-T783)

- An employee's own answers, requests, interests and expense claims go by their own routes, so they work under the reference policy. A person
  with several worker records changes the one on the screen.
- Starting a group, verifying a qualification, naming a dotted-line manager and deciding an adjustment are offered only to someone who may.
- An announcement can be marked read only by someone with a record in its organization, and is not shown as unread to anyone else.
- **"My details" asks a person with several records which one it is about** (WPM-T814), and every panel reads and writes that one; before, they silently used
  the default. The same holds for policies, credentials and pay information on My profile, and emergency contacts show there again.
- Starting a 360, nominating raters, moving it on and answering for a rater are offered only to someone who may (WPM-T814).

### Changed — Lily (2026-12-23)

- `@lilydesignsystem/svelte-picker-bar` 0.13.0, `svelte-kanban-board` 0.9.0, `svelte-gantt-chart` 0.9.0 and `svelte-calendar` 0.8.0. Their `labels` prop is now `messages`;
  nothing on a page changes.

### Fixed — lost data and wrong actions, from the audit of 2026-12-22 (WPM-R326)

- **Contact details cannot be wiped by a failed read** (WPM-T775). There is no form until the first read succeeds; when it fails, "Try again".
- **Cancel sends nothing** (WPM-T776). Agreeing an adjustment and noting an ergonomic issue are forms in the page, not a browser prompt whose Cancel still saved.
- **Approve acts on the expense claim shown** (WPM-T810), on the worker's page and My page.
- **Two deductions of one name both show** on a payslip (WPM-T810); before, the page did not render.

### Added — who a payroll run leaves off (WPM-R321, WPM-T766, 2026-12-22)

After a calculation the run's page lists each person employed in the month who has no payslip, and why. Strings in every locale
(AI-written, not reviewed by native speakers).

### Changed — Vitest Node environment for pure unit tests (WPM-T762, 2026-12-18)

- Added `// @vitest-environment node` to the 55 pure non-DOM unit test files under `tests/unit/`, keeping the 7 component, `localStorage`, and SvelteKit-redirect suites on `jsdom`. Warm `vitest run` dropped from 7.00 s (7.55 s wall) to 2.33 s (2.87 s wall) across the same 62 files and 523 tests.

### Added — an emergency contact can be changed (WPM-T756, 2026-12-18)

Each contact on the profile and worker pages has an Edit button that opens a side panel (Lily's record editor). It names the field to
correct, sends only what changed, and keeps what was typed when a save fails. Strings in every locale (AI-written, not reviewed by
native speakers).

### Fixed — a person can use their own profile page (WPM-T760, 2026-12-19)

With sign-in on, the controls for skills, roles, career history, aspirations, backups, groups, qualifications and rota swaps were
refused to the person they belong to. They now use the person's own routes. Someone with several worker records is not helped yet (WPM-T761).

### Fixed — a person's own emergency contacts, job level and pay band (WPM-T756, WPM-T759, 2026-12-18)

With sign-in on, these panels were missing from a person's own pages. The contacts use the person's own route; the level and the band
are shown without a form when the person may not change them.

### Changed — Lily packages updated; every installed theme is offered (WPM-T756, WPM-T757, 2026-12-18)

The theme picker lists all 74 themes of `@lilydesignsystem/themes` 0.16.0, "NHS Wales DHCW Light" and "NHS Wales DHCW Dark" included, with the
United Kingdom and United States themes last. The data grid's `labels` property is now `messages`. The publish-age rule has a standing
exception for `@lilydesignsystem` packages, approved by the owner.
### Fixed — withheld or blank is not zero (WPM-T723, WPM-D260, 2026-12-10)

A payslip amount the reader may not see reads "Withheld" on the payroll run page and the worker page, never 0.00; a withheld row sorts
last, and an employer total with a withheld payslip in it reads "Withheld". The service's `withheld` flag decides; an older service's
all-zero shape is still read as withheld. A blank "amber from" tolerance is left out of the request, and an unset tolerance shows blank.

### Fixed — a save through the interface is not refused as another site's (WPM-T752, 2026-12-11)

The interface's calls to the API and the authentication service go out as plain server calls (`handleFetch`); the framework had been
adding an `Origin` header that the API refused wherever it lists no browser origin, so nothing could be saved in the container demo.

### Changed — one read for the planning, wellbeing and cutover screens (WPM-T722, 2026-12-11)

Each screen asks once for what it shows (falling back to bounded per-item reads on an older service), a failed item or batch says so,
and the cutover list is paged.

### Added — a container image for the interface (WPM-T715, part, 2026-12-10)

`Containerfile` (digest-pinned Node, non-root, read-only root), built and run by the repository's `compose.yaml`.

### Added — the shift board says when an assigned person is not available (WPM-T711, 2026-12-10)

The filled figure counts who can come, and a shift with an assigned person away says so in words, never why. The calendar's agenda
view now shows each event's fields after its title.

### Fixed — no list stops without saying so (WPM-T721, 2026-12-10)

Dashboard and chief-executive tiles that count one page read "3+" and say so when more exist; the directory is paged; every worker
picker says when it holds only the first people and offers more. The skills page's confirmations are localized, and calendar days
outside the month meet contrast.

### Fixed — the shift board shows shifts from today onward, a page at a time (WPM-T710, 2026-12-10)

The board asked for every shift and was cut at 1,000 without a word. It now asks from today (the UTC date), says so, and offers
"Show more" while more follow.

### Added — a skip link, and the remaining unlocalized labels (WPM-T724, 2026-12-10)

"Skip to content" is the first focusable element and moves focus to the main landmark. "Theme", the Gantt's control labels and caption,
the payroll approve and reopen names, the administration page's title and the erase confirmation come from the catalogue; the rota's
counts and the rest-gap duration are formatted for the locale. Strings in every locale (AI-written, not reviewed by native speakers).

### Changed — a registration's status is labelled as an expiry status (WPM-T713, WPM-R317, 2026-12-10)

The CPD page shows `not_started` with its own chip and says, under the heading, that the status comes from the recorded dates and is
not a check against the regulator's register.

### Added — a payroll compliance screen for the inspector (WPM-R316, WPM-T745, 2026-12-10)

`/payroll-compliance` lists finalised payroll runs, and `/payroll-compliance/[pid]` shows one run's anonymous minimum-wage and overtime
counts, a withheld count reading "Withheld", never 0. Strings in every locale (AI-written, not reviewed by native speakers).

### Fixed — "Show more" after a refresh (WPM-T705, 2026-12-05)

A list that refreshed while its next page was still loading left the button disabled. The overtaken page is still discarded.

### Added — the API proxy proves a state-changing request is its own (WPM-R299, WPM-T673, part done, 2026-11-29)

A `POST`, `PUT`, `PATCH` or `DELETE` to `/api/proxy/…` is served only with `Sec-Fetch-Site: same-origin`, or, with no Fetch Metadata,
an `Origin` equal to the site's own; otherwise `403` (`not_same_origin`). A body that is not JSON is `415`. `GET` and `HEAD` are
unchanged. `WORKFORCE_PLANNING_MANAGEMENT_PUBLIC_URL` is **required when `APP_ENV=production`**: the build and the server refuse to start without it, so a build that runs with `APP_ENV=production` needs it too. A value that is not an http or https address is refused in every environment. A script that is not a browser calls the API with a bearer token.

### Fixed — Vietnamese count messages (WPM-T664, 2026-11-28)

All nine Vietnamese count messages now supply both CLDR 49 forms, `one` and `other`.
Both forms use the existing Vietnamese wording and keep the count placeholders.

### Added — positions by band, vacancy age, critical posts and one seat's holders (WPM-T558, WPM-T648, WPM-T649, WPM-T660, 2026-11-27)

- `/positions`: the establishment grouped by cost centre, band or band and pay point; the vacancy age by cost centre, band or the
  critical posts; the continuity of the critical posts over 36 months, with withheld groups in words; one seat's holder history
  (hidden from a reader the service refuses); a critical box when planning a seat; "Grade a seat". 46 strings in every locale
  (machine-translated, not reviewed by a native speaker).
- The path-map test covers every position call, which it had not.

### Fixed — the freeze reasons have words (WPM-T648, 2026-11-27)

- `values.reorganization`, `values.funding` and `values.demand_review` in every locale; `untranslated.test.ts` had failed without
  them since the freeze reasons were added.

### Fixed — a withheld figure no longer stops a page loading (WPM-T607, 2026-11-21)

- The exact-money check on API responses accepts the service's typed wrapper of an aggregate (`{ status, value }` under a
  `*_minor` key) when every number in it is a safe integer. A pay information answer with a withheld average loaded as an
  error before.

### Changed — settings are named `WORKFORCE_PLANNING_MANAGEMENT_*` (WPM-R278, WPM-T604, 2026-11-20)

- `WORKFORCE_PLANNING_MANAGEMENT_API_URL`, `_PUBLIC_URL` and `_DEMO_API_URL`, with `withLegacy` reading the old names
  with a warning.

### Added — the allocations grid (WPM-T599, part, 2026-11-20)

- `/allocations` for HR and resource managers: people by month with signals; add, confirm, end and remove.

### Added — a person's allocations on /me (WPM-T599, part, 2026-11-20)

- `MyAllocations` on `/me` and the worker page; `getWorkerAllocations`; strings in the 13 base locales.

### Changed — the API types include the allocation routes (WPM-T598, 2026-11-20)

- `src/lib/api/openapi.json` and `schema.d.ts` regenerated; no screen uses them yet (WPM-T599).

### Added — the resource manager role's label (WPM-T601, 2026-11-20)

- `values.resource_manager` in the 13 base locales (AI-written outside English, unreviewed); CMS config regenerated.

### Fixed — exact minor units at the JSON boundary (WPM-T552)

Money input, display and edit fields preserve every decimal digit through the
largest integer browsers can carry exactly in JSON. Values beyond that range
are refused before a request, and an unsafe API answer is not displayed or
exported as a changed amount.

### Fixed — injury record time entry (WPM-T551)

Each incident and report timestamp shows its time zone. The recorder can
choose a different zone for each field, correct a skipped local time, or pick
the UTC offset for a repeated time. The form sends the resulting UTC instant.

### Fixed — localized number entry (WPM-T550)

Expense claims, budgets, salaries, percentages, and FTE fields check digit
grouping before submission. A German entry of `12.50` now prompts for a
correction. `12,50` still means twelve and a half, and `1.234,50` means one
thousand two hundred and thirty-four and a half.

### Added — a footer that links to the privacy notice (WPM-T523)

Every page ends with a "Privacy notice" link to the notice on the website, in the app's language
(`https://workforce-planning-management.github.io/<locale>/privacy/`). The notice says what the app keeps in a browser: the
theme, text size and language, the sign-in cookie, the content editor's settings and SvelteKit's scroll positions. A new
string, `footer.privacyNotice`, in the 13 base catalogues.

### Changed — every Lily package to its latest (WPM-T505)

`svelte-calendar` 0.7.2, `svelte-data-grid` 0.11.2, `svelte-gantt-chart` 0.8.2, `svelte-headless` 0.9.0, `svelte-kanban-board`
0.8.3, `svelte-picker-bar` 0.6.0 and `themes` 0.6.2. The theme picker offers 63 themes, six more than before. No code changes.

### Changed — Lily's ThemePicker 0.3.2 (WPM-T504)

`@lilydesignsystem/svelte-theme-picker` 0.3.0 to 0.3.2, through `svelte-picker-bar` 0.5.1. The picker looks and behaves as
before; 0.3.2 adds a `themeColor` option and a native-select variant, neither turned on here.

### Fixed — error text is red again (WPM-T500)

Error text is the theme's error colour mixed 60 per cent with the reading colour, in oklab: red in light and in dark, at
5.8:1 and 8.5:1. Since WPM-T497 it had been Lily's own error text colour, which reads almost as body text.

### Changed — the theme follows the browser's light/dark setting (WPM-T499)

With no saved theme, the page is Lily `dark` when the browser asks for dark, and `light` otherwise; before, it was always
light. A theme chosen in the picker still wins.

### Fixed — the dark theme passes axe on every page (WPM-T497)

Links, filled buttons and error text failed WCAG contrast in Lily's dark theme. Links are now the theme's primary mixed
toward the reading colour, a filled button is the reading and panel colours inverted, and error text is Lily's own error
text colour. The axe spec runs every page in light and dark.

### Fixed — the demo banner is back (WPM-T493)

Every demo page again says the data is fictitious and walks the tour with Step n of 34, Previous and Next, and the demo
user is again a real worker in the demo data, an administrator of its organizations. Both were removed on 2026-11-12.

### Changed — Playwright 1.65 (WPM-T491)

`@playwright/test` 1.64.1 to 1.65.1, for the browser tests only.

### Added — my mandatory training and certifications (WPM-R245, WPM-T487)

`/me/required`, first on `/me`: training that applies and certifications the role asks for, most urgent first, with expiry days and
a link to act; `tests/e2e/my-required.spec.ts`, `tests/unit/required.test.ts`; 17 strings in 13 locales (AI-written, unreviewed).
The not-found page no longer takes the title of a page that failed while showing.

### Added — walkthroughs for an employee, a manager and HR (WPM-R244, WPM-T486)

`/tour/employee`, `/tour/manager`, `/tour/hr`, linked from the tour and help; `tests/e2e/guides.spec.ts`, `tests/unit/guides.test.ts`;
43 strings in 13 locales (AI-written, unreviewed).

### Changed — 360° appraisals easier to find and start (WPM-T485)

`/me` links to the person's own record at its appraisals; "New 360" asks which competencies (up to twelve). 3 strings in 13 locales.

### Added — getting help (WPM-R243, WPM-T484)

A Help link in the header, a public `/help` page, a next step and a help link under every error (`ErrorNote`), and a not-found page
(`+error.svelte`); `tests/e2e/help.spec.ts`; 30 strings in 13 locales (AI-written, unreviewed).

### Changed — "Show more" follows the service's cursor (WPM-R241, WPM-T478)

The five long lists (payroll runs, requisitions, the expense queue, joiners and leavers, conversion plans) ask for the next page with the
cursor the service gives in its `Link` header, which the proxy now forwards. "Showing 500 of 1,240" is gone, because the service no
longer says a total; only the button shows, while more rows follow. `paging.showing` is removed from the 13 locales.

### Added — starting a course from a goal (WPM-T464)

A recorded fee of zero enrols at once; anything else goes to a manager (WPM-R236).

### Added — the injury record (WPM-T421)

`/injury-records` for HR, with `tests/e2e/injury-records.spec.ts`; 57 strings in 13 locales (AI-written, unreviewed).

### Changed — why someone left (WPM-T460)

A movement's `reason` and `notes` are optional in the types: only HR receives them.

### Added — the separation record (WPM-T422)

`SeparationPanel` on a leaver's movement page, `SeparationExport` on `/movements`; 14 strings in 13 locales (AI-written, unreviewed).

### Added — the PADR and the goals screens (WPM-T317, WPM-T458, WPM-T459)

`/me/padr`, `/me/padr/[pid]`, `PadrVersionView`, `PadrRollup` on `/development`; `GoalForm`, shared by a person, a manager, a PADR's objective and a change to a proposal, with a skill, a plan step and an alignment reference; `WaitingForYou` on `/me`; a count of what waits on `/me/goals`; 59 strings in 13 locales (AI-written, unreviewed).

### Added — individual goals (WPM-T432, WPM-T433)

`/me/goals`, `GoalCard`, `ReviewGoals` on the worker page, `GoalsRollup` on `/development`; 48 strings in 13 locales (AI-written, unreviewed).

### Added — what learning costs and returns (WPM-T453)

`/me/development`, `PlanEconomics`, `TrainOrHire` on `/positions`, `LearningBudget` on `/learning`, and the fee on the training catalogue; 79 strings in 13 locales (AI-written, unreviewed).

### Added — my payslips (WPM-R178, WPM-T324)

`/me/payslips` with the year to date, a query form and a print stylesheet; a link on `/me`; `PayslipQueries` on `/payroll`; 23 strings in 13 locales (AI-written, unreviewed).

### Added — the employer cost of a payroll run (WPM-T423)

The run page totals the employer cost of its payslips, one total per currency, never mixed. A line that could not be resolved adds nothing. One string (`pay.employerTotal`) in 13 locales (AI-written, unreviewed).

### Added — employer cost on the payslip (WPM-T423)

A payslip column of employer cost lines, marked as not deducted, with an unresolved rate said in words. Two strings in 13 locales (AI-written, unreviewed).

### Added — position numbers (WPM-T434)

A position number on the plan-a-seat form and list, and a position field on the add-requirement form. Two strings in 13 locales (AI-written, unreviewed).

### Added — the coverage evidence screen (WPM-T420)

`/coverage-evidence` for HR: each record's standing, an add form (a private policy names its insurer and policy reference) and retire. 29 strings in 13 locales (AI-written, unreviewed).

### Added — a due-soon window on a learning requirement (WPM-T434)

The add-requirement form takes an optional window in days; blank uses the deployment's. One string in 13 locales (AI-written, unreviewed). The payroll page also shows the statutory overtime premium column (WPM-D169).

### Added — the statutory overtime check on a payroll run (WPM-R219, WPM-T419)

A button on `/payroll/{run}` asks for the advisory check; nothing is read on page load, because the read is audited. Each person shows a result, a reason in words where it cannot be derived (no status, no position, no place of work), overtime minutes, an indicative premium, and for an exempt post whether it is below the weekly floor or no floor is configured. It changes no payslip. 23 strings in 13 locales (AI-written, unreviewed).

### Added — my qualifications on `/me` (WPM-R171, WPM-T316)

A panel listing the person's qualifications (declared or verified), a form to add one, Verify (HR) and Remove, and the gap against their role: met, declared but not verified, expired, or not held; with no role recorded it says there is nothing to compare. 41 strings in 13 locales (AI-written, unreviewed). The vocabulary test also needed labels for the four qualification kinds.

### Added — statutory and mandatory learning screens (WPM-R170, WPM-T315 in part)

`/mandatory-learning`: HR's roll-up for an organization (counts per status, the rate, a small group shown as too few people, unknown counted apart, no name). A panel on `/me`: the person's own status against each requirement, with the last completion and expiry; unknown is said in words. 22 strings in the 13 `-001` locales (AI-written, unreviewed). A panel on `/me` for a manager lists the people below them by name who are due soon, expired, never completed or unknown. HR forms on `/mandatory-learning` to add a requirement, record a completion and retire one. **Not done:** screenshots looked at (WPM-T434).

### Added — the minimum-wage check on a payroll run (WPM-R218, WPM-T416)

A panel on `/payroll/[pid]` (not for a draft run) with a button that runs the advisory check on request, because the read is audited. It shows the server's indicative note, a count per outcome and a row per worker (outcome, reason, band; never an age). Nine strings in the 13 `-001` locales (AI-written, unreviewed). **Not done:** an axe run, a look at a screenshot, and a translation of the server's note.

### Changed — the statutory defaults page says where each value came from (WPM-T384 step 2, WPM-D153)

`/statutory-defaults` has an organization picker (the deployment, or an organization in scope); with one chosen it shows the home
jurisdiction, and each row says what it is read for (a worker's place of work, the organization's home, the whole deployment), where its
value came from (the profile's codes and status, this deployment's setting, or the default) and, for a worker-level setting, the value
at each place the organization keeps. `getStatutoryDefaults(organization?)`. 13 new strings in the 13 `-001` locales are machine drafts,
unreviewed. **Not tested:** right to left and phone width for the new columns.

### Changed — the API copy names the home jurisdiction route (WPM-T384 step 1, WPM-D153)

`src/lib/api/openapi.json` and `schema.d.ts` regenerated for `PUT /api/home-jurisdiction`. No client function or screen uses it yet.

### Changed — the country is a picker named in the page's language (WPM-T382, WPM-D152)

The contact details country is a list of every ISO 3166-1 country named by `Intl.DisplayNames` in the page's locale and sorted in it,
plus the organization's added codes (`getMyCountries`); the code is stored. A held value on neither list stays. Two strings in the 13
`-001` locales are machine drafts, unreviewed. **Not tested:** right to left; against a real service.

### Added — a saved number shows its digits and its international form (WPM-T382, WPM-D152)

Under each saved telephone number the contact details panel shows the ASCII digits the service stored for search and its E.164 form,
or says there is none. Three new strings in the 13 `-001` locales are machine drafts, unreviewed. **Not done:** no screen for HR's
search by number. **Not tested:** right to left and phone width for the new lines.

### Changed — the address follows the country's order and labels, with a free-text block for the rest (WPM-T382, WPM-D152)

`src/lib/address-formats.ts` is a per-country order and label table in the shape of Google libaddressinput data, for ten countries
(`DE`, `FR`, `GB`, `US`, `IN`, `BR`, `SA`, `JP`, `CN`, `KR`). The contact details panel asks for the country first, then shows the
address fields in that country's lines with its labels; for a country the table lacks it offers one free-text block; with none, the
neutral order. A field that holds a value is never hidden. 13 new strings in the 13 `-001` locales are machine drafts, unreviewed.
**Not verified:** every table entry is `unverified`, written from the AI assistant's recollection of the libaddressinput data, not read
against it. **Not tested:** the panel at phone width and right to left, and against a real service.

### Changed — the working-time panel shows each worker's own limit (WPM-T380)

`/workforce` reads `over_average` and `limits` from the API and shows the limit with the code it came from ("Over the 40h average limit
(QZ)", "Rest gap under 12h"), and a line counting workers with no limit configured. `wf.over48` and `wf.restBreach` are replaced by
`wf.overAverage`, `wf.restUnder` and the new `wf.notConfigured`; the 12 translations are machine drafts, unreviewed. Playwright covers
both. **Not tested:** right to left and phone width for the new line; against a real service.

### Changed — the statutory-defaults spec's Directive rows are `unverified` (WPM-T404)

The Playwright stub for `/statutory-defaults` gives the Directive's rows `unverified`, as the service now does, and the tiers row is
checked for "Not checked against the text". No page code or string changed. **Not tested:** the "Read against the text" label, which no
stubbed row uses now.

### Added — `/statutory-defaults`, whose each default is (WPM-T403)

A read-only page over `GET /api/statutory-defaults` (`getStatutoryDefaults` in `src/lib/api/wpm.ts`): one `DataTable` (Lily data grid)
with the setting, area, value in force (numbers and dates in the page's format, a flag as on or off, reporting tiers as labelled
figures), whose the default is, whether its source was read, whether it was set, the default and its reference (the service's English,
said on the page). Linked from the navigation; in `tests/e2e/axe-routes.ts`. Strings: `nav.statutoryDefaults`, its titles and 27
`statutoryDefaults.*` keys in all 13 `-001` locales (machine drafts, unreviewed, in `content/locales/REVIEW.md`); `static/admin/config.yml`
regenerated. Tests: the path-map test; `tests/e2e/statutory-defaults.spec.ts` (3 tests) and its axe check. **Not done:** editing a
setting; a translated name for the jurisdiction code. **Not tested:** right to left and phone width beyond axe; a real service.

### Changed — the API description has `GET /api/statutory-defaults` (WPM-T384)

`src/lib/api/openapi.json` and `schema.d.ts` regenerated from the service for the new route. No screen calls it yet.

### Changed — the workstation checklist in the reader's language (WPM-T386)

A default ergonomic checklist item is shown by its `item_key` as `erg.items.<key>` (`src/lib/ergonomics.ts`), in the worker panel and
the `/workforce` issues table; a custom item, or a key this client does not know, is shown as stored. The eight strings are in all 13
`-001` locales, machine-drafted and unreviewed (`content/locales/REVIEW.md`); `static/admin/config.yml` regenerated. Tests: 4 vitest and
1 Playwright test (`/de-001`).

### Changed — world English address labels; British and US ones as overrides (WPM-T382)

`en-001` says "City or locality", "State, province or region" and "Postal code" (it said "Town or city", "County or region",
"Postcode", which move to `en-gb`); `en-us` gets its first overrides, "City", "State" and "ZIP Code". **Not done:** other `en-001` terms
(`rota`, `redundancy`, `payslip`) were not reviewed; the translations of these labels were not re-read; the country box is still two
letters typed (proposed WPM-D152, question 3).

### Changed — names and labels sort by the page's locale (WPM-T381)

`compareText` in `src/lib/locale-format.ts` compares with `Intl.Collator` in the page's locale (numeric, one collator per locale) and
replaces every `localeCompare` with no locale: the org views (`orgViews.ts`), `/directory`, `/roles`, `/skill-gaps`, `RolePicker` and
`FrameworkRolePanel`. The whole display name is the key; no part is assumed. The locale-format scan now fails on a new `localeCompare`.
Tests: 3 vitest (Swedish, German and Spanish order; Cyrillic and Arabic names; numbers in labels; an invalid locale). **Not tested:**
the sorted lists in a browser (the Playwright specs over them pass, but none sorts in a non-English locale).

### Fixed — money uses the ISO 4217 minor unit, not CLDR's display digits (WPM-T400, WPM-D151)

`src/lib/money.ts` takes a currency's exponent from `MINOR_UNITS`, a copy of the service's `src/rules/currency.rs` table (a vitest test
reads the Rust file and fails when they differ), and falls back to `Intl` only for a code it does not hold. `Intl`'s
`maximumFractionDigits` is CLDR's, which shows 0 places for 16 codes where ISO 4217 has 2 (3 for IQD), so 1,500 forint typed was sent
as 1,500 fillér. Formatting now sets the minimum and maximum fraction digits to the ISO exponent, so a forint amount shows two places.
The header says the family's three `money.ts` files share the rule. Tests: 5 vitest (the tables equal; the 16 codes; the `XAU`
fallback; HUF, IDR, COP, JPY, KWD and CLF round trips in `en-001` and `de-001`, and IQD); forcing `Intl` first fails 3. **Stored amounts that could be wrong (not migrated):** only on a deployment that ran `main` between commit 5c9286f (WPM-T373) and this
fix (T373 is in no release; v0.1.3 predates it): an expense item (`expense_items.amount_minor`, by its claim's `currency`) or a plan
budget (`workforce_plans.budget_minor`, `budget_currency`) typed in the UI in AFN, ALL, COP, HUF, IDR, IRR, KPW, LAK, LBP, MGA, MMK,
PKR, SOS, SYP or YER is 1/100 of what was meant, and in IQD 1/1000. An operator lists those rows from that window and corrects one by
hand only where the person confirms what they typed: an API client that sent ISO minor units then stored the right amount, and the
two cannot be told apart (spec/worldwide.md, WPM-T400).
**Not tested:** no Playwright spec in one of the 16 currencies (the yen and KWD specs pass unchanged); a runtime without `Intl` currency data.

### Changed — today, week start and weekend are the reader's (WPM-T378, WPM-D149)

`src/lib/reader-calendar.ts`: `todayIso()` is today in the reader's time zone (it was the UTC date on five pages and in the calendar),
`isoDateIn()` places a shift on its day in that zone, and `weekInfo()` gives a calendar's first day and weekend from CLDR
(`Intl.Locale#getWeekInfo`) for the page locale's country, else the browser's first country, else the page locale's world data; a
fallback table for browsers without it is checked against the runtime's CLDR data. `CalendarPanel` now marks the weekend and starts the
week on the reader's day (the page locale plus `-u-fw-…`, so formatting is unchanged). API values stay ISO dates. Tests:
`tests/unit/reader-calendar.test.ts` (UTC+14 and UTC−11 zones, a Saturday week start and a Friday–Saturday weekend for Egypt on `ar-001`,
Saudi Arabia, Afghanistan, Iran, India, the table, a scan for the UTC "today") and five Playwright cases in `calendar.spec.ts` (today in
`Pacific/Kiritimati` and UTC; the week for `en-001`, a browser in `ar-EG` and one in plain `ar`). **Not done:** no stored user or
organization time zone or region. **Not tested:** a browser without `getWeekInfo`.

### Changed — right to left (WPM-T377)

Every physical left/right style in `src/` is logical: table cells `text-align: start`, the bed and home cards and calendar events
`border-inline-start` / `padding-inline-start`. A range of dates is `formatDateRange` / `formatDateTimeRange` in
`src/lib/locale-format.ts` (`Intl.DateTimeFormat#formatRange`: "1–30 Sept 2026"; an unknown end is "…"), and an arrow meaning
"becomes" is `arrow()` ("←" on an Arabic or Urdu page); the 33 literal "→" in 22 files are gone, three of them ranges that showed raw ISO
dates. The share button's arrow is mirrored under `dir="rtl"`. The payroll list's period column gets a header (`columns.period`, each
locale's existing `ceo.period` word): without one its sort button had no accessible name, which the new axe test found.
Tests: `tests/unit/right-to-left.test.ts` (a scan that fails on a new physical side or literal arrow, with a reasoned allowlist; range
and arrow unit tests) and `tests/e2e/right-to-left.spec.ts` (ar-001 and ur-001: a table, a period, the menu, axe; an en-001 control).
**Not done:** the Lily theme stylesheets are not scanned; the trend chart's time axis is left to right on every page. **Not tested:**
other pages in Arabic or Urdu, dark mode or phone width in right to left, a native reader.

### Changed — dependencies (WPM-T389)

`pnpm update`: `svelte` 5.57.3 and `@types/node` 26.6.6. The Lily `svelte-locale-translations` 0.3.0 to 0.4.0 and
`svelte-picker-bar` 0.4.0 to 0.5.1 (exact pins, as before); lint, svelte-check, vitest, Playwright and the build stay green.
**Held back:** TypeScript 7.0.2, tried again: `svelte-kit sync` fails to load it under SvelteKit 3.1.0, so it stays on 6.0.3.
`pnpm audit` reports one low advisory with no patched release (`deepmerge` 4.3.1 through `@sveltejs/vite-plugin-svelte`, a build
tool); the existing peer warning (`openapi-typescript` 7.13.0 wants TypeScript 5) is unchanged.

### Added — plural rules (WPM-T374)

`src/lib/i18n.svelte.ts` adds `tn(key, count, params)`: a *plural group* in the catalogue is an object keyed by CLDR category
(`{"one": "…", "other": "…"}` in English; `zero`, `one`, `two`, `few`, `many`, `other` in Arabic and Welsh), and the form is chosen with
`Intl.PluralRules` in the page's locale, falling back to the group's `other` before English. Nine strings converted: the eight "(s)" strings
and the save button in `FrameworkRolePanel`, which appended an English "s" in every language. Every `-001` locale holds exactly the
categories its language uses (ar, cy 6; ru 4; es, fr, pt 3; bn, de, en, hi, ur 2; id, zh 1), machine-translated and unreviewed. The CMS
offers all six categories for a plural group. Tests: `tests/unit/plurals.test.ts` (selection in en, ar, ru, cy, zh, id; categories per
locale; no "(s)" left), the parity test made plural-aware, five Playwright tests (the CPD requirement count in en, ru and ar). **Not done:**
other strings that fill a count still have one form. **Not verified:** no native speaker has read a form; decimal counts; screenshots.

### Changed — numbers, percentages and dates in the page's locale (WPM-T375)

One module, `src/lib/locale-format.ts`, on `Intl` with `i18n.locale`: numbers, fixed decimals, percentages, basis points and centi-FTE
(the point placed exactly), signed changes, dates (a civil date the same day everywhere, a timestamp in the reader's zone), date-times,
times and months; typed numbers through `money.ts`'s `parseAmount`. `format.ts` writes through it; `tf`/`tp` write a number placeholder
in the page's format; `DataTable` formats a number or ISO date in a column with no type of its own (sorting and export unchanged). About
85 raw ISO dates, 17 `toFixed` and hand-made percentages, two `toLocale*` calls in the browser's locale and the English "now" in
`CareerHistory` are gone. Eight decimal inputs (attrition, on-cost and line FTE on `/planning`, reservation and claim FTE on `/capacity`,
three amounts on `/cpd`) are `inputmode="decimal"` text read in the page's format and refused before a request when they are not a number
(`common.badNumber`, `common.badNumberAtLeast`: two new keys in the 13 full locales, machine-translated and unreviewed). Tests:
`tests/unit/locale-format.test.ts` (unit tests and a scan of `src/` for new hand-rolled formatting), three new Playwright tests (German
percentages sent as basis points, a payroll period in German and in Bengali digits), 26 assertions updated from ISO text.
**Not done:** bare counts in markup outside the headline tiles are not all converted and the scan cannot see them; multi-line `tf`/`tp`
calls are outside the scan; ranges still use "→" (WPM-T377); `type="date"` inputs follow the browser. **Not verified:** screenshots were
not looked at; no live service; Arabic-Indic digits typed on an Arabic page.

### Changed — money uses the currency's own minor unit and the reader's number format (WPM-T373, WPM-T376)

One formatter and parser, `src/lib/money.ts`, shared in behaviour with the sibling project-portfolio-management UI's `money.ts`
(its commit 956d9ed): the exponent comes from the currency through `Intl` (JPY 0, EUR 2, KWD 3, CLF 4), not a fixed 100, and the
format is the page's locale. Typed amounts (an expense item, a pay-scale salary, a plan budget) are read in the page's number format,
so "12,50" in German is 12.50; text that is not a number is refused before a request. The expense-claim and plan forms start with no
currency, and a claim or a budget cannot be sent without a three-letter code. The API contract (minor units plus a code) is unchanged.
Four new keys in the 13 full locales, machine-translated and unreviewed. Tests: `tests/unit/money.test.ts` (16), five new
Playwright tests (yen pay scale in German, yen and euro expense claims with axe on the panel, a KWD plan budget, no budget sends no
currency). **Not done:** percentages and other numbers (WPM-T375); the percentage inputs on `/planning` are still `type="number"`.
**Not verified:** screenshots were not looked at; no live service was used (stubbed API only); the CMS was not opened.

### Added — SFIA in roles, declared skills, job levels and the training plan (WPM-T183 to T185)

`/roles`: start from SFIA skills (with the category chosen) and the requirement table shows the native level, the mapping and, under it, the framework's wording. A
**Declared skills** panel on `/me` and the worker page declares a skill on WPM's 1–5 or SFIA's 1–7. `/job-levels` and the level pickers choose among ladders and show
attributes. The training plan lists SFIAplus pointers (source named, never booked, links only for `http(s)`). The `/roles` profile select no longer shows blank after seeding.
Strings in the 12 full locales (machine-drafted, unreviewed).

### Added — bargaining, consultations and decision gates (WPM-T178, part)

`/bargaining` (recognised bodies with a contact role, units as rules, coverage from the floor, the information pack with each reading logged by the service, facility time per body per period), `/consultations` (the register, a timeline that is a suggestion with its evidence, begin and close) and `/decision-gates` (set a gate, check a change: advice, never a block). The AI register shows the decision-gate pointer after a feature is recorded. Nothing names a member or a representative (WPM-D68). `bargaining.*`, `consultations.*`, `gates.*` in the 12 full locales (machine-drafted, unreviewed). Stubbed, axe and live specs.

### Added — team equipment on `/me` (WPM-T308)

A manager sees how many of their direct reports hold equipment, from the floor; `teamEquipment.*` in the 13 locales.

### Changed — Lily packages and vite (WPM-T305)

`@lilydesignsystem/svelte-headless` 0.6.1, `svelte-locale-translations` 0.3.0 and `themes` 0.6.0; `vite` 8.3.5. `svelte-check`, the unit tests and the Playwright suite pass unchanged. TypeScript stays on 6.0.3: version 7 breaks `svelte-check` and the SvelteKit loader. `pnpm audit` reports no known vulnerabilities.


### Security — the content manager's script is pinned and its page has a policy (WPM-T249)

`/admin` loaded Sveltia CMS from unpkg at whatever version was newest, with no integrity hash and no content security policy. It now loads 0.230.0 with its `sha384` hash, and the page sends a policy that lets only that script and its own hashed inline script run. Updating the CMS means changing the version and the hash in `src/lib/server/admin-page.ts`.

### Security — the API proxy forwards an allow-list (WPM-T248)

The proxy used to copy every browser header except four, so with no session a browser's own `authorization` and `x-forwarded-for` reached the API. It now sends only `accept`, `content-type`, `if-none-match`, a plain idempotency key, the version, its own bearer, and the caller's address as the server sees it. A path with an empty, `.` or `..` segment is refused with `400`.

### Added — My details (WPM-T215)

`/me/details`, linked from `/me`: contact details, emergency contacts, time off and leave requests, flexible working requests, a resignation, equality monitoring and workplace health requirements, all the signed-in person's own. 86 new strings in the 13 locales (machine drafts, unreviewed).

### Added — data tables fall back to the Lily label pack (WPM-T227)

The catalogue's `dataTable.*` strings stay first; `@lilydesignsystem/svelte-locale-translations` fills only the grid labels the catalogue does not name, for the page's language, loaded one chunk per language. Unreviewed machine drafts, like the catalogue.

### Added — a demo with a guided tour, the Lily link and search pickers, and two fixes (WPM-T118)

Signing in as `example@example.com`, where `WPM_DEMO_API_URL` names a separate service with fictitious data, opens `/demo`: a tour of
34 pages with a banner (Step n of 34, Previous, Next); `scripts/demo-data.py` fills the demo service. `@lilydesignsystem/*` upgraded; the
header gains the link picker (every page) and the search picker (the directory). Fixed: `/signin/sso` threw a 500; the pickers\' hover
tooltips moved a button from under the pointer; the role picker on `/me` re-asked for an empty list without end.

### Added — a demo with a guided tour, the Lily link and search pickers, and two fixes (WPM-T118)

Signing in as `example@example.com`, where `WPM_DEMO_API_URL` names a separate service with fictitious data, opens `/demo`: a tour of
34 pages with a banner (Step n of 34, Previous, Next); `scripts/demo-data.py` fills the demo service. `@lilydesignsystem/*` upgraded; the
header gains the link picker (every page) and the search picker (the directory). Fixed: `/signin/sso` threw a 500; the pickers' hover
tooltips moved a button from under the pointer; the role picker on `/me` re-asked for an empty list without end.

### Changed — the T118 pages can now write, speak the reader's language and read one organization (WPM-T118 follow-up)

Forms to plan a cutover (with its roles and pools, and remove), create skill pools, add members and set a programme's claim, add a level,
record the position, add criteria and measures and enter readings (a missing value carries no evidence); `/warnings` lists the early warnings
with acknowledge and "Look now"; the cutover reasons are said from the service's data (`details`) in the reader's language, in English
only for a code the page does not know; the "how this is worked out" texts are in the catalogue, with the service's own English beneath; the
key-person list reads the chosen organization; the month count no longer needs a plural. 88 more strings in the 13 `-001` locales; 13 more
Playwright specs (stubbed) and four live ones; refusals (403) are said in words and any other failure shows the service's message.

### Added — capacity, resilience, oversight with the monthly pack, and cutover readiness (WPM-T118)

`/capacity` (the heatmap: supply / demand in FTE by pool and month, each cell a mark and a word as well as a colour, an unknown month dashed
and never a zero), `/resilience` (critical skills with holders, backups and successors; single points of failure; governance hours),
`/oversight` (the level, the exit criteria and why a run stopped; the monthly packs: freeze, open, withdraw with a reason) and `/cutover`
(three checks and the worst, each a mark and a word). Ten client functions and path-map entries; 77 strings and 28 vocabulary values in the
13 `-001` locales, including 20 tokens earlier tasks had left without a value. 21 Playwright specs with light/dark and desktop/phone
screenshots (dark sets the saved theme).

### Fixed — the proxy forwarded to the wrong path (found on the first run against a real service)

`/api/proxy/x` went to `<WPM_API_URL>/x`, but the service serves under `/api/`, so every call was a 404 against a real service (the stubbed suite
never reaches the proxy). It now forwards to `<WPM_API_URL>/api/x`; `WPM_API_URL` is the service root. A unit test pins the target.

### Added — requisitions can be created in the UI, and a live suite

A form on `/requisitions` (organization, department, title, headcount, basis, a duration for a basis that ends, programme); with no
membership to choose from, the organization URN is typed (also on the plan form). `tests/live/` runs seven specs against a real service
(`WPM_LIVE_API=1`, `playwright.live.config.ts`). The Playwright `expect` timeout is 20 s: pages sometimes sat idle for several seconds at the
start of a parallel run.

### Added — contingent workforce, engagement, and plans by basis and programme (WPM-T143)

`/contingent` (HR): the share of FTE for contractors and fixed-term staff, engagements ending in 30, 60 and 90 calendar days, past their end,
extended and long-running, with "Show who" (worker numbers; the read is audited), funding ending by month, the trend and the programme
roll-up. A count of one to nine is shown as "withheld", never 0. A worker's page gains an engagement panel (basis, end, extensions,
decision, funding beside the contract end with a flag, a contractor's masked rate). The plan line form takes basis, FTE and programme, and the
forecast shows demand and supply by basis, the FTE gap, demand by programme and the levers in words (they were raw tokens). Requisition cards
show basis, duration and programme. 62 strings and 64 vocabulary values in the 13 `-001` locales; the `untranslated` test, which was failing,
passes. Phone layout: wide tables scroll inside their card.

### Added — an Idempotency-Key on every request that changes something (WPM-T221)

`api()` sends `Idempotency-Key` (a UUID) with POST, PUT, PATCH and DELETE, new for each action, reusable through `idempotencyKey` when
repeating one; the proxy forwards it only when it is a plain 16 to 64 character token. The API acts on it from WPM-T222 (a repeat of the same request returns the first answer).

### Changed — every page and component takes its text from the catalogue (WPM-T153, T154)

710 new keys (`pages.*`, `comp.*`, `titles.*`, `values.*`) in all 13 languages; new helpers `tf()` (with
values), `tv()` (a closed-vocabulary token) and `pageTitle()`; tests that fail on literal visible text,
on a locale repeating English, and on a server token with no translation. The translations are
AI-written and unreviewed (`content/locales/REVIEW.md`).

### Added — security headers and a content security policy (WPM-T127)

`src/lib/security-headers.ts` applied in `hooks.server.ts`, and `csp` in `vite.config.ts`.
A Playwright spec checks the headers and that the policy blocks nothing on two public
pages.

### Changed — durations say "calendar days" (WPM-T119)

`pr.horizon`, `common.days`, `metrics.days`, the time-to-fill insight, the CEO period
buttons and the pay step eligibility line say "calendar days" in the 13 `-001` locales
(AI-written, unreviewed).

### Changed — generic pay scale (WPM-T102)

Comments, test stubs and the pay-scales e2e spec use the generic scale id
`national-2026-27` and its generic name and source.

### Removed — bare-language forwarding (WPM-T100)

`/en/…` is no longer 301-redirected to `/en-001/…`; only a full content code is a locale prefix.
`LOCALE_ALIASES` is now `LANGUAGE_LOCALE` (tag matching only).

### Added — locale directory rule (WPM-T99)

Spec and test: every `content/locales/` directory is `<language>-<region>`; a bare language is never a
directory. (No two-letter directories existed, so none were deleted.)

### Added — bare `/` follows the browser's language (WPM-T98)

`localeFromNavigator` and a root-layout redirect: with no remembered locale, `/` goes to the locale
route for `navigator.languages` (`cy_GB` → `/cy-001/`), falling back to the server's `Accept-Language`
pick (and a `<noscript>` refresh). Other unprefixed paths are unchanged.

### Added — expense claims

`ExpenseClaims` panel on `/me` and the worker page, `/expenses` decision queue, `ExpenseClaimView`;
strings in the 12 `-001` locales. Fixed while building: the queue stayed open on a claim after the
filter changed; "Add item" wiped what was typed for the next item.

### Added — pay-position panel

`PayPosition` on `/me` and the worker page; strings in the 12 `-001` locales.

### Fixed — visual review of the new pages (2026-10-06)

Looked at `/pay-scales`, `/job-levels`, `/roles` and `/me` in light and dark at desktop, iPad and
phone widths. Fixed: band `8a` shown as `8A`; whole-pound pay shown as `£26,300.00` (now `£26,300`);
the lookup and grade forms' unaligned labels; the job-levels table unreadable on a phone (now scrolls
in its box); the level select overflowing the Grade panel on a phone. Added `PW_PORT` to the
Playwright config.

### Added — grade panels

`JobLevel` on `/me` and the worker page, `RoleGrade` on `/roles`; strings in the 12 `-001` locales.

### Added — job levels page

`/job-levels`: the L3–L11 table with a dash for anything the source does not state, in
the 12 `-001` locales (AI-written, unreviewed).

### Added — pay scales page

`/pay-scales`: the national pay scale table, allowances and a salary-placement
lookup, in all 12 `-001` locales (AI-written, unreviewed).

### Added — sitemap generator

`/sitemap.xml` (every public page in every locale with `hreflang` alternates and
`x-default`) and `/robots.txt`, generated per request from the locale list and the
public pages; optional `WPM_PUBLIC_URL` for a proxied deployment. The list of public
pages is now shared with the sign-in gate (`src/lib/publicPages.ts`).

### Added — joiners and leavers

`/movements`: who is joining and leaving, each with a dated checklist, how far
along it is, and how many items are late. A leaver's record also lists
everything they still hold on their last day — people they manage, groups,
on-call seats, shifts, mentorships, tasks and access — to reassign one by one or
all at once to a successor (access is revoked, not handed over), with an audit
trail of what went where.

### Added — skill gaps and training time

"My skill gaps" (on `/me` and a worker's page): what your role, your own
targets and — for you alone — your aspirations ask for against what you have
declared, ranked; a skill you have not declared shows as "Not declared", never
as a gap of some size. Under it, a **training plan**: the courses and hours
that would close each gap and when you would finish at a weekly pace. `/skill-gaps`
shows the workforce's gaps (counts only), the training hours they add up to,
and a catalogue editor for the courses behind each skill.

### Added — announcement audiences, links and read receipts; CEO period control

An announcement can be aimed at one department, carry up to three https
links, and be marked read; editors see how many have read it, never who.
On `/ceo`, a period control (30 calendar days, 90 calendar days, 12 months, year to date) and
every tile links to the page behind it.

### Added — CEO dashboard

`/ceo`: six tiles — headcount, turnover, vacancies, succession gaps, a
six-month headcount line, and the top insights — on one screen, no
scrolling, sized for an iPad (9th gen) at 2160 × 1620 pixels.

### Added — announcement feed; rota swap requests

`/announcements`: company and organization news, pinned first then newest,
plain text only. Editors (`hr_admin`, `org_admin`) post, retire and see
scheduled or expired posts; the latest three also show on the home page. On
`/rota` and "My on-call": ask a colleague to take your on-call days, and
accept, decline or cancel requests.

### Added — on-call rota

`/rota`: a rotation of workers where the duty passes to the next member
every few calendar days. Shows who is on call now, the next four weeks with why
(their turn, covering for someone away, or a swap) and days-on-call per
member; a member on approved leave is skipped to the next available
person. HR creates rotas and records swaps. `/me` shows your own on-call
stretches.

### Added — employee directory; emergency contacts and backups

`/directory`: a searchable list of who works where (employed workers in
the organizations you can read; no pay, dates or person reference). On
`/me` and `/workers/{pid}`: **Emergency contacts** (only you and HR can see
them) and **Backups** — the colleagues who cover when you are out, with
who is covering today.

### Added — locale content routes, `/en/` aliases, Sveltia CMS; metrics insights

UI strings now live in `content/locales/<locale>/ui.json` (16 locales,
`<language>-001` plus `en-gb`, `en-us`, `de-de`), edited through Sveltia
CMS at `/admin/` (`static/admin/config.yml`, generated by `pnpm
cms-config`). Pages are served under their locale: `/en-001/workers`,
`/cy-001/workers` (a `reroute` hook, `src/hooks.ts`; the route tree is
unchanged). `/en/…` and `/cy/…` redirect (301) to `/en-001/…` and
`/cy-001/…`; an unprefixed URL redirects (302) to the remembered or
`Accept-Language` locale. **Breaking for bookmarks and the
`mxi.wpm.locale` value:** locale codes are now `en-001`, not `en`/`en_US`
(old spellings are still accepted on read). `/metrics` also shows the
service's derived insights.

### Changed — PickerBar now uses Lily's default themes and text sizes, not app-specific lists

`spec/lily-design-system-svelte-with-picker-bar/index.md` calls for
"all Lily default themes (not any application-specific custom
themes)" and "all Lily default text sizes." Removed the hand-maintained
`THEMES` array (45 slugs — coincidentally the same *set* as Lily's own
`DEFAULT_THEMES`, but ordered with the UK/US government themes
interleaved alphabetically rather than grouped at the end) and
`SIZES`/`SIZE_LABELS` (a custom 4-step `small`/`medium`/`large`/
`x-large` scale). `PickerBar` now gets no `themes`/`sizes` prop at
all, so it uses its own `DEFAULT_THEMES` (45, alphabetical, UK/US
government themes grouped at the end, matching the spec) and
`DEFAULT_SIZES` (the 7-step `largest`…`smallest` scale) directly.

`src/app.css`'s `[data-text-size]` rules rewritten for the new 7-step
scale (was 3 rules for `small`/`large`/`x-large`; `normal`, formerly
`medium`, stays unscaled).

### Changed — chrome consolidated onto Lily `PickerBar`; locale picker restored

The top-of-page chrome (theme, text-size, share pickers) previously
wired `ThemePicker`/`TextSizePicker`/`SharePicker` individually in
`+layout.svelte`. Replaced with the single Lily
`lily-design-system-svelte-picker-bar` component, which composes all
four pickers — theme, locale, text-size, share — as one row.

This restores a locale picker to the chrome, which this project never
had: `PickerBar` bundles all four unconditionally with no way to omit
one. Wired with `applyDir={false}` and `onChange={(code) =>
i18n.set(code)}`, since this app's own `i18n.svelte.ts` store already
reflects `dir` onto `<html>` (the `lang` effect now also normalises
`i18n.locale` from `en_US` to `en-US` for BCP 47 validity, which it
previously did not need to do). The locale label reuses the existing
`chrome.language` string key, already present in every locale's
catalog rather than newly added.

`SHARE_TARGETS` gained an `email` (`mailto:`) target and now orders
Email / LinkedIn / Reddit / Bluesky / Mastodon (previously
LinkedIn / Mastodon / Bluesky / Reddit); the Mastodon target now
points at `mastodonshare.com` instead of `mastodon.social/share` (a
generic sharer rather than one specific instance).

New dependencies: `lily-design-system-svelte-locale-picker`,
`lily-design-system-svelte-picker-bar` (both `file:` deps on the
sibling Lily checkout, same pattern as the existing four).

Also added `en_US` ("English (United States)") to
`src/lib/i18n.svelte.ts`'s `LOCALES`/`LOCALE_LABELS`/`STRINGS` (a
duplicate of `en`'s copy) and taught `normaliseLocale` to match a
region variant like `en_US`/`en-US` exactly before falling back to
stripping to its primary subtag (previously `en_US` would have
silently collapsed to `en`, since only the primary subtag was ever
checked). `tests/unit/wpm.test.ts` gained a test pinning that
normalisation directly; the existing locale-parity test already
iterates `LOCALES` dynamically, so it covers `en_US` without change.

### Added — centralised null-not-zero format helpers (WPM-T39)

The training-completion rate, uptake rate, enrolment conversion,
learning-path progress, pulse mean, and appraisal competency mean were
each formatted with their own inline null-check, duplicated across
`routes/learning`, `routes/wellbeing`, and `routes/employees/[pid]` —
no `$lib/format.ts` counterpart to the CMS front-end's. New
`src/lib/format.ts` (`percent`/`workings`/`percentWithWorkings`/
`percentOf`/`mean`) plus a shared `Ratio` type in `src/lib/api/types.ts`
replacing three duplicated anonymous type literals in `src/lib/api/wpm.ts`.

Found and fixed two real inconsistencies while centralising, not just a
refactor: `routes/learning`'s completion-rate rendering always showed
the raw numerator/denominator even when the percentage was dashed
(`"— (0/5)"`), while `routes/wellbeing`'s uptake/conversion rates
collapsed to a bare `"—"` — `percentWithWorkings` now picks the latter
convention consistently; and `routes/wellbeing`'s pulse-mean label
silently rendered the literal string `"undefined"` when a cell's mean
was absent, now a proper `"—"` fallback via `mean()`.

`routes/mentorship` needed no change (it has no ratio/mean rendering,
only presence fallbacks); `routes/benchmarks`' below/above-min flag
chip was deliberately left alone — a single, non-duplicated presence
check with no math to centralise.

New `tests/unit/format.test.ts` (17 cases, each pinning the
null-not-zero direction both ways: a real `0` renders as `0%`/`0.0`,
never as "no data"). `npx vitest run` 30/30 (was 13); `svelte-check` 0;
`npx playwright test` 12/12 unchanged; `npm run build` clean. See
`spec/tasks.md` WPM-T39.

### Fixed — `/verify` crashed with a raw 500 when the authentication service was unreachable (WPM-T37)

`src/routes/verify/+page.server.ts` called `await verifyMagicLink(fetch,
token)` with no `try`/`catch`. A network-level failure (the
authentication service unreachable, timed out, connection reset) makes
`fetch` throw rather than resolve — uncaught, that propagated out of
`load` and SvelteKit rendered its generic 500 error page instead of
this route's own friendly UI. The same bug class was found and fixed
first in `place-front-end-with-svelte` (T-26) and
`thing-front-end-with-svelte` (T-23); ported here: a `try`/`catch`
around the call, a new `"serviceUnavailable"` error variant, and its
message in `+page.svelte`. New `tests/unit/verify.test.ts` unit-tests
the `load` function directly (missing token / service unavailable /
invalid token), verified to fail with the `try`/`catch` reverted and
pass with it restored. See spec §13 WPM-T37.

### Added — root sign-in gate (WPM-T38)

No `+layout.server.ts` existed anywhere under `src/routes`, so a
visitor with no session reached every page — profile, payroll,
wellbeing, all of them — and only discovered they were signed out once
an API call silently failed through the BFF proxy. New root
`src/routes/+layout.server.ts` redirects to `/signin` (303) when
`locals.sessionId` is `null`, excluding `/signin`/`/verify` themselves.
Chosen over person-front-end's narrower per-mutation-page guard: WPM's
pages mix read content with embedded actions (the retention sweep on
`/privacy`, payroll lifecycle actions, …) rather than separating reads
and writes onto dedicated routes, so a root gate fits WPM's actual page
shape better than a small mutation-only subset would.

This app runs SPA mode (`ssr = false`), so the redirect never appears
in the raw document response — it surfaces through SvelteKit's
client-side data fetch during hydration, confirmed empirically via
`curl .../employees/__data.json` returning
`{"type":"redirect","location":"/signin"}`. `tests/e2e/smoke.spec.ts`
gained a `signIn()` helper (injects a fake `__Host-mxi_session` cookie
via Playwright) and a new `"sign-in gate (WPM-T38)"` describe proving
the redirect; every pre-existing smoke test moved under a
`"signed-in smoke coverage"` describe whose `beforeEach` now signs in
first, verified green (all 12 Playwright + 10 vitest tests pass). See
`../spec/tasks.md` WPM-T38.

### Added — reasonable adjustments panel (WPM-T36 / WPM-R33, 2026-07-25)

- Employee profile: a Reasonable-adjustments panel — the
  barrier / impact / change prompts ("You do not need a diagnosis to
  ask"), practical category select, request list with status chips,
  and agree (with practical note) / decline / in-place actions.
  10 i18n keys × 13 locales.

### Added — ergonomics area (WPM-T34 / WPM-R32, 2026-07-25)

- Employee profile: a DSE assessments panel (open with the default
  checklist, answer ok/issue with an equipment note, complete).
  `/workforce`: an ergonomic-issues table (rota-tier). 7 i18n keys ×
  13 locales.

### Added — notifications panel (WPM-T33 / WPM-R31, 2026-07-25)

- Employee profile: an in-app Notifications panel (unread first) with
  mark-read. 2 i18n keys × 13 locales.

### Added — privacy area (WPM-T32 / WPM-R30, 2026-07-25)

- `/privacy`: the retention report (horizon, per-table past-horizon
  counts, expired-consent candidates, derivation) with the sweep
  button and its result counts.
- Employee profile: an **Erase (anonymise)** action for terminated /
  retired employees (confirm-gated; the record 404s afterwards, so
  the page navigates back to the list). 8 i18n keys × 13 locales.

### Added — subject-access download (WPM-T30 / WPM-R30, 2026-07-25)

- Employee profile: a "Download my data" link opening the audited
  subject-access JSON export. 1 i18n key × 13 locales.

### Added — "My 360 requests" (WPM-T29 / WPM-R29, 2026-07-25)

- Employee profile: a rater-side panel listing pending 360 requests
  (subject + group) with inline per-competency scoring and a comment;
  responding clears the request. 1 i18n key × 13 locales.

### Added — 360° appraisals panel (WPM-T28 / WPM-R29, 2026-07-25)

- Employee profile: a 360° panel — create a draft (default
  competencies), nominate raters by group, drive the lifecycle,
  submit per-competency responses for nominated raters, and read the
  group-floored report (withheld cells shown as "Withheld below 3
  responses"). 8 i18n keys × 13 locales (parity green).

### Added — wellbeing pulse (WPM-T27 / WPM-R28, 2026-07-25)

- Employee profile: a pulse card listing open surveys with 1–5 score
  buttons and an anonymous-thanks state. `/wellbeing`: k-floored
  results blocks per survey (overall + per-department cells, the
  suppressed state shown as "Hidden below 5 responses", derivation
  line). 5 i18n keys × 13 locales (parity green).

### Added — working-time panel (WPM-T26 / WPM-R27, 2026-07-25)

- `/workforce` gains a Working-time panel: flagged employees with the
  over-48h average chip (hours/week) and 11-hour rest-gap breach
  chips, the derivation line, and an explicit all-clear state. 4 i18n
  keys × 13 locales (parity green).

### Added — enrolment conversion on the uptake table (WPM-T25 / WPM-R26, 2026-07-25)

- The `/wellbeing` uptake table shows "Enrolled after prompt" for
  plan-linked rules (rate with its terms; em dash when nobody has
  acknowledged). 1 i18n key × 13 locales (parity green).

### Added — benefits awareness (WPM-T24 / WPM-R26, 2026-07-25)

- The wellbeing engine now signposts benefits too: rule kind
  (`health | benefit`) select on the `/wellbeing` create form, kind
  chips on the rules table and the profile prompt card, and the prompt
  type carries the linked benefit plan. 2 i18n keys × 13 locales
  (parity green).

### Added — wellbeing area (WPM-T23 / WPM-R25, 2026-07-24)

- Employee profile: a **Health entitlements** card listing the
  employee's live prompts (with the one multi-dose reminder flagged)
  and the four acknowledgement actions
  (booked / done / declined / dismiss) — informational only.
- `/wellbeing` HR admin page: the configured entitlement rules
  (cohort shown as age band + departments + titles), a create form,
  soft-close, and the **aggregate-only** uptake table (counts by
  response + rate with its terms; no individual appears).
- Six client functions with path pins; nav + 11 keys in 13 locales
  (parity green); one stubbed Playwright spec (suite now 8).

### Added — learning + mentorship areas (WPM-T20, 2026-07-20)

- `/learning` (skills matrix + gap list, per-department training
  analytics, learning-path progress with a path selector) and
  `/mentorship` (mentor load, unmatched employees, stale mentorships).
  Six client functions with path pins; nav + keys in 13 locales; two
  stubbed Playwright specs.

### Added

- **The gap by role on `/qualifications` (WPM-T435, 2026-11-02).** A table of the roll-up with its own "Share met" column heading (after looking at a screenshot, the reused "In date" heading read wrongly); a small group reads "Too few people to show"; five strings in 13 locales (AI-written, unreviewed).
- **Role qualification requirements on `/qualifications` (WPM-T435, 2026-11-02).** Choose a role profile, read what it asks for, add a requirement; five strings in 13 locales (AI-written, unreviewed).
- **A `/qualifications` screen for HR (WPM-T435, 2026-11-02).** The queue of declared qualifications with a field for where the proof is held and a Verify button; a nav entry; five strings in 13 locales (AI-written, unreviewed).
- **My team's qualifications (WPM-T435, 2026-11-02).** A panel on `/me` for a manager lists reports whose role asks for a qualification not held verified and in date; two strings in 13 locales (AI-written, unreviewed).
- 2026-07-19 — SVAR strong fit: the **/requisitions** board upgrades from custom CSS columns to
  the SVAR Kanban: drag between status columns drives the pipeline
  transition endpoint (the service's state machine still refuses
  illegal moves; the reload puts the card back where the truth says
  it belongs).

- 2026-07-19 — SVAR component seams: **@svar-ui/svelte-calendar**,
  **@svar-ui/svelte-kanban**, **@svar-ui/svelte-gantt**, and
  **@svar-ui/svelte-filemanager** are installed (no routes yet —
  candidate features are catalogued per project; see the roadmap).

- 2026-07-19 — SVAR DataGrid + Filter: the **/employees** index upgrades from a plain table to the SVAR
  DataGrid with a FilterBar (number / name / title / department /
  status); masked salaries still render the translated Hidden token;
  row selection opens the profile.

- 2026-07-19 — Lily Design System: the Lily Design System lands in the chrome: the hand-rolled
  locale `<select>` is replaced by **LocaleSelect** (wired to the
  i18n store; `applyDir` off), a **ThemeSelect** offers the full
  45-theme catalogue (stylesheets via the `static/assets/themes`
  symlink; choice persisted to `mxi.wpm.theme`), and the **Lily
  headless** component library is a dependency.

- 2026-07-18 — WPM-T18/T19 implementation round: SvelteKit 2 +
  Svelte 5 runes SPA with same-origin BFF proxy (session → PASETO
  exchange seam; `Accepts-version: 1.0` stamped; no token in browser
  JS), 13-locale i18n (48 keys, parity-tested, RTL ar/ur), typed API
  client + honest `money()`, and the pillar views (dashboard,
  employees + profile, org chart, requisition board + pipeline,
  workforce approvals + rota, development, payroll runs + detail,
  benchmarks). svelte-check clean; 5 vitest + 4 Playwright
  (`page.route`-stubbed) tests green.

- 2026-07-18 — WPM-T0 specification round: cross-cutting spec
  (`../spec/`) and this edition's doc scaffold. No code yet; this
  edition is WPM-T18/T19 in the queue.

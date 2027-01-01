# Glossary

| Term                | Meaning                                                                                          |
| ------------------- | ------------------------------------------------------------------------------------------------ |
| **360° / multi-rater** | Feedback on one subject from manager, peers, reports, and self; reported as group aggregates only |
| **Individual goal** | One person's goal for a period, agreed by them and a manager, with optional measures and check-ins (WPM-R224); a record of intent and evidence, never a score |
| **Stated benefit** | A yearly benefit of a development plan that someone estimates and sources (WPM-R230); never worked out from a skill level, a completion or a score |
| **ATS**             | Applicant Tracking System — the requisition/application pipeline                                 |
| **Adjustment (reasonable)** | A barrier-based change request (barrier / impact / change); no diagnosis required or storable |
| **Content locale** | A language-and-region the UI is written for, named `<language>-<region>` (`en-001`, `cy-001`, `en-gb`); its strings are content in `content/locales/<locale>/ui.json` ([locales](locales-for-global-sharing-with-svelte/index.md)) |
| **`-001` locale**  | A language's general-purpose locale (UN M.49 "world"): holds every UI key; `cy-001` is Welsh, `en-001` English, the source |
| **Regional locale** | A locale such as `en-gb` or `de-de` that holds only **overrides** of its language's `-001` locale and falls back to it |
| **Locale address** | The one URL prefix a locale is served under, its full code (`/cy-001/…`); a bare language (`/cy/`) is not a route, only a tag that matches its `-001` locale |
| **Contractual overtime** | Time worked beyond the worker's contracted day, as WPM derives it; not the legal overtime premium ([statutory-pay-protections.md](statutory-pay-protections.md)) |
| **Exempt (overtime)** | A US term: a worker the overtime law does not cover, recorded by HR as a fact on the post; WPM never infers it from duties |
| **Minimum-wage floor check** | An advisory comparison of effective hourly pay with the legal floor for the worker's age band; indicative, never a statement of compliance |
| **Worker matcher**  | The pure crate that scores whether two worker records are the same person; says `match`, `review`, `no_match` or `insufficient`, and shows each field's score ([worker-matching](worker-matching.md)) |
| **Accrual**         | Leave entitlement earned over time; v1 grants annual entitlements, accrual schedules are roadmap |
| **Pay scale**       | A banded public-sector pay and grading scale, transcribed from the government's yearly pay circular ([pay-scales.md](pay-scales.md)) |
| **Expense claim** | A worker's request to be repaid for money spent for work: dated, categorised items in one currency, decided by someone other than the claimant ([expense-claims.md](expense-claims.md)) |
| **Job level** | A rung on a published career ladder (e.g. Google's L3–L11); not a salary ([job-levels.md](job-levels.md)) |
| **Pay band / step** | A grade on a pay scale and one pay point within it (entry, intermediate, top), each with the years before eligibility to progress |
| **Pay point** | One value on a pay band, in minor units; in WPM-R254 a configured, dated, sourced value (Agenda for Change calls the steps pay points) |
| **Grade (of a post)** | The scale, band and optional pay point a position or assignment is graded at; a reference, not an amount (WPM-R255, WPM-D208) |
| **Organizational unit** | A node in the organization's management tree (for example directorate, department, team), dated and never deleted (WPM-R257) |
| **Critical-service floor** | The FTE a critical service needs from a pool to run safely; going under it is `below_floor`, a warning, not a block (WPM-R258) |
| **Resource manager** | A role that plans who works on what: reads and writes people's allocations, not their own, and no other HR record (WPM-R276) |
| **Allocation** | A person's planned share of an assignment's FTE for a programme, product or service in a month (WPM-R275); a plan of work, never a measure of effort or performance |
| **Slack** | A pool-month whose committed demand is below a configured share of supply; no demand recorded is `unknown`, not slack (WPM-R259) |
| **PKCE** | Proof Key for Code Exchange (RFC 7636): a one-time secret a native app sends with its sign-in so a stolen authorization code is useless; the mobile apps use `S256` (WPM-R281) |
| **Native app (mobile)** | The iPhone or Android client of the API, a public OAuth client that signs in through the system browser and holds its token in the platform's secure store ([mobile-apps.md](mobile-apps.md)) |
| **Scenario version** | An immutable, numbered snapshot of a scenario's levers, lines and forecast, used for comparison and forecast accuracy (WPM-R261, WPM-D212) |
| **Complementary suppression** | Withholding further cells so that no cell withheld under the floor can be recovered from totals (WPM-D209) |
| **Deployment name** | `WORKFORCE_PLANNING_MANAGEMENT_DEPLOYMENT_ID`, bound into the database on the first start and checked at every start, so a service never starts against another buyer's database (WPM-R277) |
| **Support access grant** | A buyer administrator's time-limited, scoped, audited permission for a supplier's engineer to read records (WPM-R267) |
| **Audit anchor** | A signed copy of the audit chain's head kept outside the database, so a cut or rewritten chain is detected (WPM-R271) |
| **Destruction record** | The dated list of data, storage and keys destroyed at exit, with each backup's expiry (WPM-R274); signed by the supplier, not certified by the software |
| **Benchmark**       | Recorded market pay data (min/median/max) for a job title                                        |
| **Calibration**     | HR moderation pass over submitted reviews before ratings are shared                              |
| **Candidate pool**  | Retained applicant profiles, consent-bounded                                                     |
| **Cognitive index** | An IQ-style per-scale reading (working memory, processing speed, …); no composite score exists   |
| **DSE**             | Display Screen Equipment — the UK workstation-assessment shape; WPM records equipment, never symptoms |
| **FTE**             | Full-Time Equivalent; `fte_percent` scales contracted hours and pay pro-rating                   |
| **Group floor**     | 360 disclosure rule: peer/report cells need ≥ 3 responses; manager/self disclose at 1            |
| **k-anonymity floor** | Pulse disclosure rule: any cell under k = 5 responses is suppressed, count withheld            |
| **Backup (cover)**  | A colleague a person names to cover when they are out; ranked, optionally dated (WPM-R41)         |
| **CEO dashboard**   | `/ceo`: six tiles on one screen, sized for an iPad (9th gen); no new numbers (WPM-R48)             |
| **Directory**       | The searchable, deliberately narrow list of who works where (WPM-R39)                            |
| <a id="employed"></a>**Employed (on a date)** | Hired on or before it and not terminated on or before it; `rules::metrics::is_employed_on` — the one definition every headcount uses |
| **Handover**        | What a leaver still holds on their last day, reassigned or closed with an audit trail (WPM-R46)   |
| <a id="metrics"></a>**Metrics layer** | The shared, named workforce counts and rates (headcount, starters, leavers, turnover, span of control, time-to-fill) — WPM-T44 |
| **Movement**        | A joiner or leaver record with a dated checklist (WPM-R45)                                       |
| **On-call rota**    | A rotation of workers where the duty passes every N calendar days; swaps and leave-aware skipping (WPM-R42) |
| **Priority (skill gap)** | Importance weight (critical 3, important 2, useful 1) × levels short (WPM-R43)              |
| **Read receipt**    | That a person read an announcement; the reader sees theirs, editors see a count (WPM-D35)         |
| **Unknown (skill)** | An undeclared skill: no shortfall, no priority — assess, do not train (WPM-D32)                   |
| **Withheld**        | A value the reader may not see: shown as the word, sent as `null` with a flag, never as 0 (WPM-D260, WPM-D209) |
| **WPM**             | Workforce Planning Management — strategic workforce optimization on top of core HR               |
| **LMS**             | Learning Management System; here, enrollments over the family course registry                    |
| **Minor units**     | Money as integer cents/pence + ISO-4217 code (family posture)                                    |
| **Onboarding item** | One checklist obligation (contract, background check, …) gating activation                       |
| **Payslip**         | Per-employee output of a payroll run: gross, deduction lines, net                                |
| **Persona**         | An ABAC policy profile (employee / manager / HR / payroll), not a code role                      |
| **Pulse**           | A periodic anonymous 1–5 wellbeing survey; responses store no author (WPM-D20)                   |
| **Readiness estimate** | The author's dated judgement, 0 to 100 per cent, of how ready one item on the path to production is, with what it rests on (WPM-R246) |
| **Readiness**       | Succession rating: `ready_now` / `ready_1y` / `ready_2y`                                         |
| **Requisition**     | A funded job opening with headcount and a hiring pipeline                                        |
| **Retention horizon** | `WORKFORCE_PLANNING_MANAGEMENT_RETENTION_DAYS` (default 365, floor 30) — soft-deletes past it are swept                  |
| **Right to work**   | A check that a person may lawfully work where the work is done, recorded during onboarding where the jurisdiction requires one (for example the UK's right-to-work check); whether there is a check, and what it is, differs by country |
| **Subject access**  | The one-document export of everything WPM holds for an employee, exclusions named                |
| **Tombstone URN**   | `person:00000000-…` — the valid-but-resolves-to-no-one ref an erased employee's identity becomes |
| **Working-time guardrail** | Advisory 48 h-average / 11 h-rest flag (UK WTR shape); flags, never blocks                |
| **Category of workers** | A group of roles an employer treats as doing the same work or work of equal value, with the basis stated; the unit of the pay gap and of a pay information answer ([pay-transparency.md](pay-transparency.md)) |
| **Complementary or variable components** | The part of pay beyond the ordinary basic salary (a bonus, an allowance, a payment in kind); part of "pay" in the Pay Transparency Directive |
| **Joint pay assessment** | The review of an unexplained pay gap of at least 5% in a category, done with workers' representatives, that the Directive requires when it is not justified or remedied in six months; WPM reports it is due and a person records the outcome |
| **Human capital report** | The dated, read-only report of WPM's workforce measures set against ISO 30414 and ESRS S1 names; a mapping, not a disclosure ([human-capital-reporting.md](human-capital-reporting.md)) |
| **Deployer register** | The record of who oversees each scoring feature, when workers were informed and how long its logs are kept, for an employer that deploys a high-risk AI system; it records, it does not certify ([regulatory.md](regulatory.md)) |
| **Injury record** | WPM's row proving that a work injury, illness or dangerous occurrence was reported, and pointing to the statutory record. It is never that record and holds no description (WPM-D179). |
| **Position** | A budgeted seat with FTE, cost centre and funding that exists whether or not someone holds it ([positions.md](positions.md)) |
| **Establishment** | The approved number of positions; vacancy is budget minus FTE held, over-establishment is FTE held beyond budget |
| **Assignment** | One job a worker holds in their organization, with its categories, cost centre and FTE; a worker may hold several, one primary ([staff-records-and-pay.md](staff-records-and-pay.md)) |
| **Subjective code** | The ledger's expense category for an assignment's pay, derived by configured rules; none matching is uncoded, never a default |
| **Annual service** | The union of a person's employment periods across every role and organization, with continuous service by a configured break tolerance |
| **PADR** | Personal development review: the annual review of objectives, development needs and values, complete when both people have signed |
| **Course request** | A person's request to take a course whose recorded fee is not zero, decided by a manager above them. A recorded zero needs none |
| **Separation record** | What an authority asks of an employer when someone leaves, built from the leaver record: last day, reason, final pay date and a reference to the pay summary. WPM submits nothing |
| **Statutory and mandatory learning** | Training required by law or a regulator (statutory, the source named) or by the organization (mandatory), with a refresher period |
| **Review point** | A configured absence threshold over a rolling window that makes a supportive conversation due; it never acts ([absence-and-line-managers.md](absence-and-line-managers.md)) |
| **Stress risk assessment** | An assessment of the work (demands, control, support, relationships, role, change), not of the person |
| **Adjustments passport** | The person's own record of the adjustments that help them, which follows them and which they share ([disability-and-adjustments.md](disability-and-adjustments.md)) |
| **Deputy** | Someone named to hold a role's authority, within closed scopes, while its holder is away; a backup covers the work, a deputy the decisions ([succession-deputies-and-acting-up.md](succession-deputies-and-acting-up.md)) |
| **Acting up** | Temporarily taking on the duties of a higher-graded post while keeping one's own substantive post; temporary cover does not fill a vacancy (WPM-R291, WPM-D131) |
| **Secondment** | Temporarily lending a person to another unit or organization for a fixed period while their substantive post stays theirs; never merged with acting up or interim in reports (WPM-R291, WPM-D131) |
| **Interim** | A stopgap holding a post while the permanent holder is being found, with no substantive claim to it; temporary cover does not fill a vacancy (WPM-R291, WPM-D131) |
| **Concern route** | A directory entry saying where to raise a workplace concern, its confidentiality, who receives it, and the expected reply in business days; WPM holds no concerns (WPM-R298, WPM-D232) |
| **Emergency cover** | A successor who could step into a role tomorrow, even if not ready to take it on for good |

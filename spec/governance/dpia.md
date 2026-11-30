# Data protection impact assessment: template, completed for the demo (WPM-R92)

> ⚠️ **A template.** It is completed here for the **demo** software with **synthetic**
> data, to show the depth an assessment needs. A deployer must carry out their own
> assessment for their own processing, take their data protection officer's advice, consult
> the people affected, and sign it off. Parts only the deployer can answer are marked
> **deployer to complete**. Nothing here is legal advice.

## 1. Why an assessment is needed

The software systematically evaluates people who are employees (reviews, 360 feedback,
succession readiness, forecasts), processes financial data (pay, expenses) and
health-adjacent data (adjustments, ergonomic assessments, sick leave), and monitors work
(time and attendance). Each is a recognized trigger. **Screening outcome: an assessment is
required** before any real use.

| | |
| --- | --- |
| Controller, contact, data protection officer | deployer to complete |
| Assessor and date | deployer to complete |
| Version of the software assessed | deployer to complete (record the release tag) |

## 2. Description of the processing

- **Nature**: collection, storage, use, masking, audit, export, anonymization and deletion
  of employment records by a web application and API; identities are referenced by URN, not
  copied (WPM-D11).
- **Scope**: the eight kinds of record in the [retention schedule](retention-schedule.md);
  purposes are in the [record of processing](record-of-processing.md); flows are in the
  [data-flow diagram](data-flow.md). Volume, number of people and geography: deployer to
  complete.
- **Context**: employer and employee have an unequal relationship, so consent is rarely a
  valid basis for employment data (a candidate's consent to stay in a talent pool is the
  exception the software models, with an expiry date). Staff may not expect pulse and 360
  data to be handled as described; the software's anonymity claims are in section 5.
- **Purposes**: administer employment; pay people; plan and develop the workforce; keep
  people safe and well; meet legal duties; account for who did what.

## 3. Consultation

- Data subjects or their representatives: deployer to complete (works council or union
  consultation where applicable).
- Data protection officer's advice and the controller's response: deployer to complete.
- Processors and their assurances: deployer to complete (hosting, identity provider,
  backup storage).

## 4. Necessity and proportionality

| Question | Position in the software | Deployer to complete |
| --- | --- | --- |
| Is there a lawful basis for each purpose? | The record of processing lists purposes with the basis left blank | yes |
| Is the data adequate, relevant and limited? | Yes by design: no demographics, URNs not copies, no column for a diagnosis, a symptom, a health cohort or a pulse author (WPM-D17, D20, D24, D25) | whether the organization needs each field |
| Is data accurate and kept up to date? | Display names are refreshable caches of the upstream record; people edit their own details | process for corrections |
| How long is it kept? | A [retention schedule per record kind](retention-schedule.md) with defaults to replace; a floor of 30 calendar days | the basis for each horizon |
| How are people informed? | A [privacy notice](../../locales/en-001/privacy/index.md), in every locale and linked from every page, says what the website and the application keep in a browser; nothing tells the people in the records what the application holds about them | write and publish one for the records |
| How are rights supported? | Access (subject-access export), erasure (anonymization, refused while employment is open), restriction and objection by process; erasure survives a restore (WPM-D63) | request handling, identity checks, upstream copies |
| Are processors bound? | Not applicable to the code | contracts |
| Are transfers safeguarded? | The software makes none | where the hosting and providers are |

## 5. Risks to people, and what reduces them

Likelihood and severity are the assessor's judgement for the demo with real data, before
the deployer's own measures. **Residual** assumes the measures in the third column work as
described and the deployer completes the final column.

| # | Risk to people | L / S | Measures in the software (evidence) | Residual | Deployer action |
| --- | --- | --- | --- | --- | --- |
| R1 | Unauthorized access to pay, reviews or sick leave | Med / High | Sign-in enforced by default and refused-off in production (WPM-D52); attribute policy; masking; **need-to-know reads: every `GET` is classified, so a colleague, a stranger or a manager outside the chain cannot read a worker's leave, time, pay or applicants' details (WPM-R114; found and fixed 2026-10-11, see [readiness assessment](../readiness-assessment.md))**; tier-based audited reads (`spec/auth.md`, `spec/audit.md`); enforcement matrix tests | Low-medium | Configure the policy and keys; review access; penetration test |
| R2 | Staff identified from "anonymous" pulse or 360 results | Med / High | No author column on pulse responses; counts below a floor are withheld; rater-level 360 comments are not disclosed; but 360 anonymity is **procedural, not structural** and the design says so (WPM-D20, D21) | Medium for small teams | Set the floor; tell staff plainly what is and is not anonymous |
| R3 | Health information inferred from adjustments, ergonomics or leave | Med / High | Barrier and change recorded, never a diagnosis; no aggregate over adjustment requests; **a sick-leave request records that it is sick leave and its dates and cannot carry a reason (WPM-D73)**; leave kinds are high-tier; adjustment words scrubbed on erasure (WPM-D24, D25) | Low-medium | Article 9 condition; restrict who may see sick leave |
| R4 | Unfair automated treatment (forecasts, readiness, rankings) | Low / High | No automated decision; levers are suggestions a person decides; gap views are aggregate and name no one (WPM-D27, D28, D50) | Low | Equality-law review of any scoring added |
| R5 | Excessive monitoring (time, on-call, patterns of absence) | Med / Med | Working-time guardrails advise and never block (WPM-D19); capacity is planned by pool; **per-person allocation is built (WPM-R275, WPM-D211, WPM-T598)**: it plans work, it measures nothing done, tracking is switched on per scope, named reads are limited to the person, their managers, HR, and resource managers (WPM-R276) and are audited, the person is told of each confirmed change, and no utilization score, ranking or use in reviews or pay exists; being *away* is shown, never why (an allocation's leave clash never names the kind of leave) | Low-medium | Say what is monitored and why; tell staff that allocations are recorded and who reads them; do not add timesheets; do not use allocations in performance or pay decisions |
| R6 | Data kept longer than needed | Med / Med | Retention per record kind, swept; backups expire after 35 calendar days; erased data does not return from a restore | Low-medium | Replace the defaults; give the audit log a rule |
| R7 | A restore brings back an erased person | Med / High | Erasure ledger exported off-host and replayed before traffic; the restore drill proves it every push (WPM-D63) | Low | Keep the exported ledger as long as the longest-kept backup |
| R8 | Loss or corruption of data | Low / High | Backup scripts, checksums, the restore drill; targets stated honestly | Low-medium | WAL archiving; rehearse on real data |
| R9 | Disclosure through a breach of the software (injection, scripting, abuse) | Low / High | Content security policy, headers, rate limiting, parameterized queries, dependency checks in CI | Medium until independently tested | Penetration test; patch process |
| R10 | Third-party data (emergency contacts) held without their knowledge | Med / Med | Readable by the person and HR only; deleted on erasure (WPM-D30) | Low-medium | Tell staff to inform their contacts |
| R11 | A person cannot understand or exercise their rights | Med / Med | Subject access names its exclusions; the interface is in 25 locales, machine-written and unreviewed | Medium | Plain-language notice; reviewed translations; accessible formats |
| R13 | Equality monitoring answers (special-category data) used against a person, or a small group identified in an aggregate | Low / High | **Off unless a lawful basis is recorded; WPM ships no categories; voluntary with prefer-not-to-say; readable by the worker only; aggregate output with a floor of at least 5 and department breakdown only when every cell passes; never an input to a person-level decision (a test fails if other code reads it) (WPM-D74)** | Low-medium | The deployer's own assessment and lawful basis (Article 9 condition), the categories, the floor, and who may read aggregates |
| R14 | Workplace health requirement records (health data) disclosed to a manager or used to judge a person | Low / High | **Off unless a lawful basis is recorded; a status and two dates only (no diagnosis, product, batch or exemption reason); written only by an occupational-health role; a manager and HR see only cleared or not cleared; the detail is occupational health's and each read is audited; exported to the worker alone; never an input to a score (WPM-D75)** | Low-medium | The deployer's Article 9 condition and assessment, the occupational health provider and role, and what the deployer's own rule does with "not cleared" |
| R15 | Trade-union membership or representative status held, inferred or disclosed (special-category data; a history of blacklisting makes holding it dangerous) | Low / High | **WPM holds none (WPM-D68):** no table, column, field, export, audit entry, label, time kind or deduction names membership or representative status, and `tests/checks/no_union_membership.rs` fails the build if one does (mutation-checked). Recognised bodies and bargaining units, when built (WPM-R102 to R108), are bodies and rules, not people; coverage is a floored aggregate, never a list of who belongs. Check-off stays in the deployer's own payroll process | Low | The deployer's own check-off and any facility-time record sit in their systems; confirm they are not loaded into WPM free-text fields (notes, adjustment requests) |
| R16 | Licensed framework content (SFIA, SFIAplus) published or passed on, breaching the deployer's licence (not personal data, but a legal and contractual harm) | Med / Med | WPM ships none (WPM-D69): the deployer imports their own download; each framework records version, redistribution (`open`, `internal_only`, `unknown`), holder and check date; an import refuses a missing licence check; every read of the wording needs a signed-in caller, and `publishable` is true only for `open` with an attribution; the SFIAplus format is provisional until the holder agrees it | Low-medium | The deployer checks their licence terms (the project did not read the current text in full), and decides before adding any public surface that uses framework wording |
| R17 | A level stated on another scale, counted as WPM 1–5, is read as a measured score or used to judge a person | Med / Med | The framework's own level is kept and shown with the mapping used (`linear`, pinned) and the framework's wording; the 1–5 figure is advisory input to gap and plan views, not a rating; a skill with a SFIA code can only be stated at a level SFIA defines for it; an unknown stays unknown | Medium | Say in the deployer's own guidance that a stated level is a conversation starter; complete the equality impact assessment for the mapped level before it informs a decision about a person (WPM-T166, WPM-T186) |
| R18 | A table keyed to a person is added without being exported or erased, so a subject-access answer is incomplete or an erased person's data survives | Med / Med | `tests/checks/personal_data_inventory.rs` fails when a person-keyed table is in neither the export nor the erasure and retention handling, or has no stated reason; the generated [personal-data inventory](personal-data-inventory.md) lists all 81 tables. It found four gaps (weekly time totals, organization memberships, onboarding waiver reasons and succession entries), now handled | Low | The scan sees only columns it knows the names of; applicants have their own export (`GET /api/candidates/{pid}/subject-access`) but no erasure on request before consent expires |
| R19 | A link token is guessed, replayed, read from a copy of the database, or its refusal teaches an attacker why it failed | Low / High | 256 random bits, shown once; only the hash is stored; one atomic use; bound to a purpose; short life; every refusal looks the same to the caller and the reason goes to the audit trail, never the token | Low | No rate limit on attempts and no scheduled purge yet |
| R20 | A work injury or illness record (health data) read by a manager, used to judge a person, or grown into the medical record it points to | Low / High | **No text column at all**: no description, injury, body part or disease, and every reference field accepts only a reference's characters, so a narrative cannot be typed in (WPM-D158, WPM-D179); a class, a count of absence days and a pointer to the statutory record held elsewhere; read and written by HR, the service and an administrator only, never a line manager or payroll, and each read audited with no content; the yearly roll-up gives counts by class with small counts withheld (`equality_monitoring::DEFAULT_FLOOR`); erasure removes the worker reference and keeps the row, which then names no one (`tests/enforcement/injury_record.rs`) | Low-medium | Article 9 condition; decide who in HR may read it; keep the statutory record in the authority's portal or a restricted store, and set `keep_until` from the law that applies |
| R21 | A leaver's final pay or the reason they left disclosed beyond HR | Low / Med | The separation record holds only the final pay date and a reference to the pay summary, never an amount; the last day and the reason stay on the leaver record and are not copied; only a caller who may write the worker's record reads or records it or runs the CSV export, and each is audited (WPM-D178, `tests/enforcement/separation_record.rs`); deleted with the worker at erasure | Low | Decide who may export; keep the pay summary in payroll |
| R22 | A worker's age learned or kept from the minimum-wage check | Low / Med | The date of birth is read from the person service only where a profile has age bands, at most once per person per request, and stored nowhere; the answer gives a band and an outcome, never an age or a birth date; the audit entry holds counts and names no one; the check is advisory and changes no pay (WPM-D156) | Low | Decide whether pay purposes may read the date of birth (WPM-D114) |
| R12 | The assessment itself is out of date | Med / Med | Counts and answers are generated (`spec/implementation-status.md`); a requirement that adds personal data must update this document | Low | Review at each release and at least yearly |

## 6. Outcome and sign-off

| | |
| --- | --- |
| Measures approved by | deployer to complete |
| Residual risks accepted by | deployer to complete |
| Data protection officer's advice | deployer to complete |
| Does the outcome need the regulator's prior consultation (high residual risk)? | deployer to complete |
| Review date | deployer to complete |

**Maintainers' note.** For the demo, with synthetic data only, no residual risk needs
accepting. For real data, risks R2, R9 and R11 are the ones the software alone cannot bring
down: they need staff communication, independent testing and reviewed translations.

# Regulatory posture

> ⚠️ **Demo software, not yet ready for production use** ([the path to
> production](../locales/en-001/path-to-production/index.md)); no real
> personal data; statutory calculations are illustrative stubs.

The design rules below hold wherever WPM is deployed. The law it was read against is recorded **by region** at the end of this file
(WPM-R214, WPM-D143, WPM-T370): the UK is one region among several, and a region nobody has read says *not yet read* rather than being
absent. A region's section is a record of what was read, never a claim of compliance.

## Observed by design

- **Data minimisation** — identities are URNs; WPM stores employment
  facts, not demographics; display names are refreshable caches.
- **Purpose limitation & consent** — the candidate pool is
  consent-bounded (`consent_until`); expired candidates leave search
  and are flagged for purge.
- **Access control** — ABAC personas + salary/review masking; the
  activation gate must be on before any real exposure.
- **Auditability** — mutations and sensitive reads audited (the
  substrate for GDPR accountability and payroll audit).
- **Synthetic data only** in seeds and tests.

## Newer data classes (WPM-T74–T89)

- **The injury record** (WPM-R221, WPM-D158, WPM-D179) is health-related personal data, kept as thin as the duty allows: it holds a class and counts, never a description, an injury or a disease, and the statutory record stays outside WPM. In the subject-access export. Erasure takes the worker reference and keeps the row, because it proves a duty was met and names no one without it; that choice has had no legal review.
- **The holder history of a position** (WPM-R290, WPM-D236) is personal data: who held a post, from when, until when. In the subject-access export (`position_holder_history`). Erasure cuts the worker from each tenure and keeps its dates, so the number of holders and the time a post stood empty survive without naming anyone; an open tenure ends on the day of the erasure. Read one post at a time by HR and the other privileged callers only; no route counts the posts a person has left. Not yet on a retention schedule of its own (the staff-record rule is WPM-T649's remainder).
- **Course requests** (WPM-R236) are personal data: in the subject-access export, erased with the worker. A decision keeps no reason.
- **The separation record** (WPM-R222) is high-sensitivity personal data: in the subject-access export, erased with the worker. It holds a reference to the pay summary and no amount, and WPM submits nothing to any authority.
- **The PADR** (WPM-R172) is high-sensitivity personal data: in the subject-access export, erased with the worker, and read only by the person, the reviewer and managers in the chain. Whether a wellbeing conversation was offered is a yes or no; there is no column for what was said.
- **Individual goals** (WPM-R224 to WPM-R226) are high-sensitivity personal data: in the subject-access export, erased with the worker, on the `performance` schedule. No pay, progression or employment decision is made from a goal, and nothing scores one.
- **Stated benefits of a development plan** (WPM-R230) are personal data about the plan's worker: in the subject-access export, erased with the worker, kept on the `performance` schedule with the plan. The cost of a plan's hours and train or hire are worked from pay and not stored.
- **Emergency contacts** are other people's personal data: readable only by the
  person and HR, audited without detail, in the subject-access export, deleted
  on erasure (WPM-D30).
- **Expense claims** are financial and personal: seen by the claimant, their manager and HR only; never
  decided by the claimant; no amount or text in the audit or notifications; in the subject-access export;
  on erasure draft/submitted claims are cancelled, approved/reimbursed ones keep their amounts (statutory
  retention, WPM-D22) and every free-text field is scrubbed (WPM-D42).
- **Workplace health requirements** (WPM-D75) are health data. Off unless the deployer records a lawful basis. A record is a
  status (`up_to_date`, `exempt_recorded`, `declined`) and two dates: there is no column for a diagnosis, a product, a batch or
  the reason for an exemption. Written only by an occupational-health role (a token attribute), not by HR, a manager or the
  worker; the worker sees their own; a manager and HR see only cleared or not cleared; the detail is for occupational health and
  each read is audited; exported to the worker alone; erased with the worker; and never an input to a score (a test fails if
  other code names the table).
- **Equality monitoring answers** are special-category data (WPM-D74). Off unless the deployer records a lawful
  basis; WPM ships no classification (the deployer defines the categories); voluntary, with `prefer not to say`
  always available; readable by the worker only, never by a manager, HR, payroll or administrator; exported to the
  worker alone; output only as an aggregate with small groups withheld; audited without values; erased with the
  worker; and never an input to any score or decision (a test fails if other code names the table).
- A worker's **home address, telephone numbers and personal e-mail** are kept by the worker themself
  (WPM-R124): readable by the worker, HR and payroll only (a manager cannot), the previous value is not kept, the
  audit says they changed and never what they were, an HR or payroll read is audited, and they are in the
  subject-access export and deleted on erasure.
- A worker's **pay band and step** is a salary: the person and HR only, audited and
  notified without any figure, in the subject-access export, deleted on erasure
  (WPM-D41).
- A worker's **job level** is high-sensitivity career data (it tracks pay): the
  person and HR only, audited without the level, in the subject-access export,
  deleted on erasure (WPM-D40).
- **Directory** and **announcements** carry no sensitive field; being *away* is
  shown, never why (WPM-D29). **Read receipts** are the reader's data (exported,
  erased) and editors see only a count (WPM-D35).
- **Skill aspirations** are used only in the owner's own gap view and never in
  workforce roll-ups (WPM-D32).
- **Joiner/leaver records and handover actions** are in the subject-access
  export; erasure scrubs notes and unassigns tasks but **keeps the handover
  audit rows** (the trail of who gave what to whom is an accountability record,
  keyed to a pid that no longer identifies anyone).
- The retention sweep list (`rules::privacy::SOFT_DELETED_TABLES`, 55 tables)
  covers every soft-deleting table, new ones included.

## Proposed data classes (Phase 24, WPM-T309)

- **Date of birth** (WPM-D114) is held for pay and pension only: the person, HR and payroll; aggregate only as age bands with the floor;
  never an input to a score, a match or a ranking (a test fails if other code names the column); in the export; erased.
- **Bank details and the national insurance number** are not held (WPM-D115). Tax code, NI category and the other payroll details
  are highest sensitivity: payroll, HR and the person.
- **Sickness absence** stays reasonless (WPM-D73). A **fit note** is its dates and one yes/no; an **occupational health referral** is
  status and consent, and the advice stays with occupational health (WPM-D123). Work-related **stress** is assessed in the work, never
  recorded as a label (WPM-D121). These are health-adjacent: high sensitivity, in the export, erased or scrubbed with the worker.
- **Disability** is held nowhere except voluntary equality monitoring (WPM-D74, WPM-D125). The adjustments passport and "working with
  me" are the person's own, shared only by them (WPM-D126); candidate adjustments are kept from scoring and deleted with the
  application.

## On a phone (proposed 2026-11-23, WPM-D227, WPM-D228)

The mobile apps ([mobile-apps.md](mobile-apps.md)) add **no new data class** on the server. On the device they keep only the
deployment's address and the sign-in token (in the Keychain or under an Android Keystore key, excluded from backups); what the
service returns is held in memory for the screen showing it. No analytics, crash-reporting or other third-party SDK, so no new
processor. A deployer that offers the apps through a mobile device management system records that in its own record of processing.

## Production would additionally require

- A **lawful-basis mapping per record class for each jurisdiction the deployer works in** (for example the UK GDPR and the Data
  Protection Act 2018 in the UK, the GDPR in the EU; elsewhere *not yet read*, see the regions below).
- **Statutory retention schedules** per jurisdiction (in the UK, payroll and right-to-work records carry multi-year duties; candidate
  data the opposite; other jurisdictions *not yet read*).
- Subject-access and erasure flows coordinated with the identity services.
- Jurisdiction-correct payroll and tax engines (WPM holds parameters, not law: [worldwide.md](worldwide.md)).
- Equality-law review of any scoring (application screening, succession readiness) under each jurisdiction's own law.
- Works-council or union consultation where the jurisdiction requires it.

Tracked as production gates in [tasks.md](tasks.md).

## The register by region (WPM-T370)

The target is worldwide ([worldwide.md](worldwide.md), WPM-R214). Each region says what was read, by whom and when, and what was not.
**Not yet read** means nobody working on this specification has read that region's law for WPM; it does not mean the region has no
such law, and it does not mean WPM fits it. Jurisdiction rules are to be held as data in profiles (WPM-D144, confirmed 2026-10-31), not in this text.

### International standards

- **ISO 14971** (*Medical devices — Application of risk management to medical devices*), the international standard for a manufacturer's
  risk management of a medical device. Recorded from the author's recollection, **not read**: the standard is paid-for and its text was not
  available, and the edition in force (believed to be the 2019 third edition) is unchecked. WPM holds no device, hazard, risk-file or
  adverse-event data and claims no conformance. Whether it bears on workforce planning at all (for example competence of the people who
  carry out risk management) is **not established** ([mhra.md](mhra.md)).

### European Union

- **GDPR** (Regulation (EU) 2016/679): special-category data (health, trade-union membership) is the reason for WPM's
  unrepresentability rules (WPM-D17 to D25, D74; [worker-unions.md](worker-unions.md)). The impact-assessment duty (Article 35) is
  the frame of the DPIA ([plan.md](plan.md), WPM-R76). Its lawful-basis mapping per record class is a production gate (above).
- **Spain, France, Sweden, Denmark** (the product owner's list, 2026-11-01; first pass from search excerpts, [statutory-pay-protections.md](statutory-pay-protections.md) section 5): Spain's SMI for 2026 (Real Decreto 126/2026) and France's SMIC (two rates in 2026) were found; Sweden and Denmark were found to set **no statutory minimum wage**, leaving floors to collective agreements. The national laws were not read.
- **Adequate Minimum Wages Directive** (2022/2041): sets no wage; the Court of Justice annulled Article 5(2) and parts of Articles 5(1) and 5(3) on 11 November 2025 (Case C-19/23). Read from search excerpts of law firm notes, 2026-11-01: [statutory-pay-protections.md](statutory-pay-protections.md).
- **Pay Transparency Directive** (2023/970): [pay-transparency.md](pay-transparency.md); the threshold is configuration. Member
  states' transposing laws are *not yet read*.
- **AI Act** (Regulation (EU) 2024/1689), the duties of a deployer of a high-risk system in employment:

#### The AI Act: duties of an employer that deploys a high-risk system (WPM-R148, WPM-D103)

WPM scores people in a few places (the scoring register, [equality-impact/register.md](equality-impact/register.md), WPM-R99).
Where a deployer uses such a feature as an AI system in employment (Annex III point 4 of Regulation (EU) 2024/1689: recruitment,
decisions on work relationships, task allocation, monitoring and evaluation of workers; confirm the point's exact wording in the
Official Journal), Article 26 puts duties on the **deployer**. The register records them; it does not discharge them.

- **Human oversight** is assigned to natural persons with the competence, training and authority (Article 26(2)). The register
  holds the **overseer role** per feature; a feature with none recorded shows `unknown`, never "overseen" (WPM-D103).
- **Logs** the system generates are kept for a period fitting its purpose and **at least six months**, unless other law says
  otherwise, data protection law in particular (Article 26(6)). The register holds the **retention period**; WPM shows the
  period, and whether its own audit trail is the log is a statement the deployer makes, not one WPM infers.
- **Workers are told.** An employer, before putting a high-risk system into service or using it at the workplace, informs the workers'
  representatives and the affected workers that they will be subject to it (Article 26(7)): an **information** duty, not a
  consultation. The register holds the **date informed**, and to whom (the recognised body, [worker-unions.md](worker-unions.md),
  and the affected group), not a copy of the notice.
- **A person subject to a decision** is told they are subject to the system when it makes or helps make a decision about them
  (Article 26(11)), and may ask for an explanation (Article 86; *not read in this round*). WPM offers a **per-decision
  explanation the person concerned can read** (the factors and their weights, as the scoring rules state them), through the
  person's own record.
- **When it applies.** Annex III obligations were due from 2 August 2026 and were moved to **2 December 2027** (Annex I systems to
  2 August 2028) by the Digital Omnibus on AI, entered into force on 27 July 2026 (the amended Article 113 as the Commission's AI Act
  Service Desk shows it; the amending act's number was not read). The register therefore says **"applies from" with the date as
  configuration**, not a fixed date in code.
- **Not done.** WPM does not classify a system as high-risk (a deployer does, with legal advice), does not certify conformity (that
  is the provider's CE marking), and a filled-in register is not evidence of compliance (WPM-D103). Article 4 (AI literacy) and
  Article 27 (a fundamental-rights impact assessment, for some deployers) are outside this requirement.

##### What is built (WPM-T274)

- `GET /api/ai-register` (any signed-in caller: it is a notice of how people are scored) lists the eight features of the scoring
  register, S1 to S8 (`rules::ai_register::FEATURES`; S9, a risk-of-loss score, is deliberately not built), each with what is
  *made of* in a sentence a worker can read and what the deployer recorded. `PUT /api/ai-register/{feature}` (HR and
  administrators) replaces the record, audited in the same transaction (WPM-D107).
- Recorded per feature: the Annex III category (`recruitment_selection`, `work_relationship_decisions`, `task_allocation`,
  `monitoring_evaluation`, or `not_high_risk`, which is the deployer's statement and not WPM's), the **overseer role** (a role; an
  address is refused), the date representatives were informed, the date workers were informed (neither in the future), and the log
  retention in months. A retention under six months needs a note naming the other law, and is flagged. A field with nothing
  recorded is `unknown`. The date the duties apply is the organization's (`?organization=`: its home jurisdiction's
  `ai_act.applies_from`, then `WORKFORCE_PLANNING_MANAGEMENT_AI_ACT_APPLIES_FROM`, then the default, WPM-T409), and the register says which.
- **Not built:** the per-decision explanation a person can read (Article 86; each score's factors for the person concerned); the
  link to the recognised body (Phase 18 is not built, so informing representatives is a date, not a link); `rules::scoring::REGISTER`
  of WPM-T166 is still not in code, so the features are listed in `rules::ai_register` and no test yet fails when a new scoring
  function is not registered.

### United Kingdom

- **UK GDPR and the Data Protection Act 2018**: the same structure as the GDPR for this design (special-category data, Article 35
  impact assessment); the lawful-basis mapping is a production gate (above).
- **National Minimum Wage, Employers' Liability insurance and Statutory Sick Pay:** read in part from search excerpts, 2026-11-01 (the National Living Wage rates from 1 April 2026, unpaid hours counting, six-year records, the £5 million cover); see [statutory-pay-protections.md](statutory-pay-protections.md). The legislation and GOV.UK tables were not read.
- **Equality Act 2010**: the adjustments design follows its duty's shape (the duty attaches to the barrier, not to a diagnosis;
  [design.md](design.md)). Recorded from the design round; the Act's text was not re-read for this register.
- **Right to work**: an employment-eligibility check recorded during onboarding ([glossary.md](glossary.md)); its rules were not
  read here.
- **Worked examples** (UK data in a generic model; the pay-scales title does not yet say so, [worldwide.md](worldwide.md) row 1): NHS Agenda for Change pay scales ([pay-scales.md](pay-scales.md)), NHS England's Workforce
  Disability Equality Standard as a reporting map ([disability-and-adjustments.md](disability-and-adjustments.md)), and the England
  and Wales public holiday pack.
- **Regulators of sector employers:**

  - **MHRA** (Medicines and Healthcare products Regulatory Agency): regulates medicines, medical devices and blood components for
    transfusion in the UK; an executive agency of the Department of Health and Social Care. Source:
    <https://www.gov.uk/government/organisations/medicines-and-healthcare-products-regulatory-agency>, read 2026-10-28. WPM holds no
    licence, product, device or adverse-event data. What the MHRA requires of an employer's staff is **not yet read** ([mhra.md](mhra.md)).

### United States

*Read in part, 2026-11-01, from search excerpts only* ([statutory-pay-protections.md](statutory-pay-protections.md)): the federal overtime rule and its salary floors, some state daily overtime rules, Texas's elective workers' compensation, and the federal unemployment tax with the 2025 credit reduction. *Not yet read*: the rest of federal law and the states' (for example employment eligibility, pay transparency, leave, and privacy law, and minimum wage rates). A US
federal public-holiday pack exists as data and is labelled unverified ([requirements.md](requirements.md)).

### Canada

*Read in part, 2026-11-01, from search excerpts only*: the 2026 Employment Insurance premium rates ([statutory-pay-protections.md](statutory-pay-protections.md)). *Not yet read*: the rest of federal and provincial law (provincial minimum wages and workers' compensation boards among them).

### Latin America and the Caribbean

*Not yet read.*

### Africa

*Not yet read.*

### Middle East and the Gulf

*Not yet read.*

### South Asia

*Read in part, 2026-11-01, from search excerpts only:* minimum wages are the states' and the Code on Wages' national floor wage was not yet notified ([statutory-pay-protections.md](statutory-pay-protections.md)). *Not yet read:* the rest. India is the planned second example profile (WPM-D144, WPM-T369), labelled `example` and unverified; its values will
come with their sources when the profile is written, not from this register.

### East Asia

*Read in part, 2026-11-01, from search excerpts only:* Japan's prefectural minimum wage, South Korea's 2026 rate and China's provincial minimum wages and overtime multipliers ([statutory-pay-protections.md](statutory-pay-protections.md)). *Not yet read:* the rest. Japan is the planned third example profile (WPM-D144), labelled `example` and unverified.

### South-East Asia

*Not yet read.*

### Oceania

*Not yet read.*

## Pending payroll review (WPM-D277)

The worker's subject export includes their pending payroll exceptions under the pay mask. Erasure deletes them.
Approval or reopening removes all exceptions for that run. The read audit names only the run and actor.

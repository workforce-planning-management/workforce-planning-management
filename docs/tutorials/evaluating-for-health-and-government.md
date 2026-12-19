# Evaluating WPM for a health or government body

A guide for someone deciding whether Workforce Planning Management (WPM) is
worth a closer look for a hospital, a clinic, or a government body. It says
what the software does and does not do, where each assurance document is, which
decisions stay with you, and what to answer before a pilot.

> ⚠️ **Demo software, not yet ready for production use.** Synthetic data only.
> This guide **adds no claim of its own**: every statement points at the file
> it comes from, and that file is the authority. Nothing here is legal advice
> or a certification. It was written by an AI assistant on 2026-12-10 and has
> not been reviewed by an information governance, security, or clinical
> safety professional.

To see the software run first, follow [your first hour](first-hour.md).

## The short answer

- The project's own verdict for a large medical or governmental organization
  is **not ready** ([readiness assessment](../../spec/readiness-assessment.md)).
- What stands between WPM and production use is listed, with an estimate for
  each item, in
  [the path to production](../../locales/en-001/path-to-production/index.md).
  The estimates are the author's judgement, not measurements, and no item is
  at 100 per cent.
- That page counts records of real people as production use. A pilot that
  loads real staff records meets that description. A trial on synthetic data
  does not.

## What it does

- WPM is an HR platform for an organization's own staff, hire to retire:
  recruitment, employee records, time and leave, rotas, learning, reviews,
  workforce planning, and payroll ([README.md](../../README.md),
  [spec/scope.md](../../spec/scope.md)).
- It refers to people and employers by reference and does not register
  identities itself ([README.md](../../README.md),
  [spec/scope.md](../../spec/scope.md)).
- Its design rules: what must not be stored gets no column, what must not be
  disclosed gets no endpoint, an unknown is never a zero, and roll-ups name no
  one ([AGENTS/privacy-and-data-rules.md](../../AGENTS/privacy-and-data-rules.md)).
- It is open-source software that the buyer deploys and operates. The
  maintainer does not host it, has no access to any deployment, and receives
  no telemetry
  ([DTAC notes](../united-kingdom/national-health-service/digital-technology-assessment-criteria/2.0/index.md)).

## What it does not do

- **It holds no patient data, takes no clinical input, and gives no clinical
  output**
  ([DTAC notes](../united-kingdom/national-health-service/digital-technology-assessment-criteria/2.0/index.md)).
  A deployer that connects it to a clinical system decides whether a clinical
  safety review is needed
  ([readiness assessment](../../spec/readiness-assessment.md), section 4).
- **It does not calculate statutory pay or tax correctly for any place.** The
  statutory calculations are illustrative and payroll tax is a stub. The path
  to production says: do not pay anyone from WPM
  ([path to production](../../locales/en-001/path-to-production/index.md),
  [spec/regulatory.md](../../spec/regulatory.md)).
- **It does not claim compliance with any law.** The regulatory register
  records what was read, region by region. A region nobody has read says *not
  yet read* ([spec/regulatory.md](../../spec/regulatory.md)).
- **It has not been independently tested.** No penetration test and no
  accessibility audit has been done
  ([path to production](../../locales/en-001/path-to-production/index.md)).
- **Its translations are unreviewed.** Every language except English was
  written by an AI assistant
  ([official-language statement](../../spec/governance/official-language-statement.md)).
- **It comes with no support contract.** One person maintains it, with no paid
  support and no service-level agreement ([SECURITY.md](../../SECURITY.md)).
- External job-board posting, e-signature, background-check vendors, and
  hardware time clocks are out of scope ([spec/scope.md](../../spec/scope.md)).

## Where each assurance document is

Each is a starting point for a deployer to adapt. Read the warning at the top
of each one: most say who wrote it and that nobody independent has reviewed it.

| You are looking for | File | What its own header says it is |
| --- | --- | --- |
| The verdict and the gaps | [spec/readiness-assessment.md](../../spec/readiness-assessment.md) | An assessment of 2026-10-11; verdict not ready |
| What production would need | [the path to production](../../locales/en-001/path-to-production/index.md) | The author's estimates, item by item |
| Data protection impact assessment | [spec/governance/dpia.md](../../spec/governance/dpia.md) | A template, completed for the demo with synthetic data |
| Record of processing | [spec/governance/record-of-processing.md](../../spec/governance/record-of-processing.md) | A template; the lawful basis column is empty on purpose |
| Retention schedule | [spec/governance/retention-schedule.md](../../spec/governance/retention-schedule.md) | Cautious starting points, in calendar days; not legal advice |
| Data flow | [spec/governance/data-flow.md](../../spec/governance/data-flow.md) | A diagram and a table of what the deployer decides |
| Personal-data inventory | [spec/governance/personal-data-inventory.md](../../spec/governance/personal-data-inventory.md) | Generated by a test from the migrations |
| Threat model | [spec/governance/threat-model.md](../../spec/governance/threat-model.md) | A starting model to adapt, not a security review |
| Cryptography inventory | [spec/governance/cryptography-inventory.md](../../spec/governance/cryptography-inventory.md) | Written by an AI agent; no cryptographer has reviewed it |
| Accessibility | [spec/governance/accessibility-statement.md](../../spec/governance/accessibility-statement.md) | Not audited; what is known and not known |
| Languages | [spec/governance/official-language-statement.md](../../spec/governance/official-language-statement.md) | Machine-written translations, not reviewed |
| A buyer's assessment checklist | [spec/governance/assessment-checklist.md](../../spec/governance/assessment-checklist.md) | DTAC-style, not an official form; some answers are stale |
| Equality impact | [spec/equality-impact/register.md](../../spec/equality-impact/register.md), [template](../../spec/equality-impact/template.md) | First drafts by an AI assistant; not reviewed |
| Regulatory position | [spec/regulatory.md](../../spec/regulatory.md) | A record of what was read, never a claim of compliance |
| Medicines regulator (UK) | [spec/mhra.md](../../spec/mhra.md) | What the source supports, and what it does not |
| Supplier assurance | [spec/supplier-assurance.md](../../spec/supplier-assurance.md) | Proposed; nothing in it is built; NHS Wales is the worked example |
| UK NHS DTAC notes | [DTAC v2.0 self-assessment](../united-kingdom/national-health-service/digital-technology-assessment-criteria/2.0/index.md), [the questions](../united-kingdom/national-health-service/digital-technology-assessment-criteria/2.0/checklist.md) | A self-assessment, not a submitted form; written for version 0.1.0 as it stood on 2026-10-11 |
| Security policy | [SECURITY.md](../../SECURITY.md) | How to report, supported versions, what deployers must know |
| Production readiness | [spec/production-readiness.md](../../spec/production-readiness.md) | The requirements for sign-in, headers, rate limits, releases, and more |
| Sign-in and access policy | [spec/auth.md](../../spec/auth.md), [Entra sign-in](../../spec/operations/entra-sign-in.md) | How to turn sign-in on and mount a policy |
| The audit trail | [spec/audit.md](../../spec/audit.md) | What is recorded |
| Operating it | [deployment](../../spec/operations/deployment.md), [runbook](../../spec/operations/runbook.md), [backup and restore](../../spec/operations/backup-and-restore.md), [upgrade and migration](../../spec/operations/upgrade-and-migration.md) | Guides for an operator |
| How AI was used to build it | [AI_STATEMENT.md](../../AI_STATEMENT.md) | A self-declaration by the maintainer |
| Licence | [LICENSE.md](../../LICENSE.md) | The licence expressions and their texts |
| Who maintains it | [MAINTAINERS.md](../../MAINTAINERS.md), [GOVERNANCE.md](../../GOVERNANCE.md) | The people and how decisions are made |

Three things in the DTAC notes are worth reading before anything else
([the summary table](../united-kingdom/national-health-service/digital-technology-assessment-criteria/2.0/index.md)):

- technical security "would not pass as it stands";
- clinical safety is answered "not in scope", an answer the notes say can be
  challenged, and no DCB0129 documentation exists;
- most company information is "manufacturer to complete", because there is no
  company.

## What stays with the deployer

Software cannot supply these. Each is named as the deployer's in the file
cited.

- **The decision to go live.** It is made outside WPM
  ([path to production](../../locales/en-001/path-to-production/index.md)).
- **Your own impact assessment**, signed off by your data protection officer,
  with your lawful basis, your retention schedule, and your processor
  agreements ([dpia.md](../../spec/governance/dpia.md),
  [readiness assessment](../../spec/readiness-assessment.md), section 4).
- **The lawful basis for each purpose.** The column is empty in
  [the record of processing](../../spec/governance/record-of-processing.md).
- **Each retention horizon**, from your own legal basis, sector rules, and
  contracts ([retention schedule](../../spec/governance/retention-schedule.md)).
- **Consultation** with staff or their representatives
  ([dpia.md](../../spec/governance/dpia.md), section 3).
- **Equality impact assessments** for your own use
  ([equality-impact register](../../spec/equality-impact/register.md)).
- **Hosting choices:** TLS termination and network exposure, the identity
  provider and its multi-factor policy, database hosting and encryption at
  rest, and where backups are stored and who can read them
  ([data flow](../../spec/governance/data-flow.md)).
- **Sign-in and the access policy.** A deployment exposed to untrusted callers
  must configure a token key source and mount a real policy before it is
  reachable ([SECURITY.md](../../SECURITY.md), section 8).
- **Your own threat model**, and a test by people who did not write the
  software ([threat model](../../spec/governance/threat-model.md)).
- **Backups:** your own targets, your own storage, and a rehearsed restore
  with a copy of your own data
  ([backup and restore](../../spec/operations/backup-and-restore.md)).
- **Monitoring:** dashboards and alerts
  ([path to production](../../locales/en-001/path-to-production/index.md)).
- **Your own accessibility statement**, published after you test your
  deployment
  ([accessibility statement](../../spec/governance/accessibility-statement.md)).
- **A translator's review** of any language you have a duty to offer
  ([official-language statement](../../spec/governance/official-language-statement.md)).
- **Clinical or domain safety review**, where your use needs one
  ([readiness assessment](../../spec/readiness-assessment.md), section 4).
- **The supplier's side.** If an organization hosts and supports WPM for you,
  you assess that organization, not the open-source project: its
  certifications, staff, contracts, and operations
  ([supplier assurance](../../spec/supplier-assurance.md)).

## Questions to answer before a pilot

Tick a question only when you can name the document or the person that
answers it. The link after each one is where the repository's side of the
answer starts.

### Scope and fit

- [ ] Will the pilot use synthetic data only? If not, have we read what
  production use means?
  ([path to production](../../locales/en-001/path-to-production/index.md))
- [ ] Is a workforce and HR record what we need, given what is out of scope?
  ([spec/scope.md](../../spec/scope.md))
- [ ] Do we accept that nobody may be paid from it?
  ([path to production](../../locales/en-001/path-to-production/index.md))
- [ ] Will it be connected to a clinical system? If so, who decides on a
  clinical safety review?
  ([readiness assessment](../../spec/readiness-assessment.md), section 4)
- [ ] Which jurisdictions will we work in, and what does the register say was
  read for each? ([spec/regulatory.md](../../spec/regulatory.md),
  [spec/worldwide.md](../../spec/worldwide.md))

### Data protection

- [ ] Who is the controller, and who is the data protection officer?
  ([dpia.md](../../spec/governance/dpia.md), section 1)
- [ ] Who writes and signs our own impact assessment, and by when?
  ([dpia.md](../../spec/governance/dpia.md))
- [ ] What is our lawful basis for each of the purposes listed?
  ([record of processing](../../spec/governance/record-of-processing.md))
- [ ] What horizon do we set for each kind of record, and on what basis?
  ([retention schedule](../../spec/governance/retention-schedule.md))
- [ ] Who are our processors (hosting, identity provider, backup storage), and
  what do their agreements say?
  ([dpia.md](../../spec/governance/dpia.md), section 3)
- [ ] Whom must we consult: staff, a union, a works council?
  ([dpia.md](../../spec/governance/dpia.md), section 3;
  [spec/regulatory.md](../../spec/regulatory.md))
- [ ] Which scores about people will we use, and who approves the equality
  impact assessment for each?
  ([equality-impact register](../../spec/equality-impact/register.md))

### Security

- [ ] Which identity provider signs people in, and what is its multi-factor
  policy? ([data flow](../../spec/governance/data-flow.md),
  [spec/auth.md](../../spec/auth.md))
- [ ] Who writes our access policy, and who checks it before anyone can reach
  the service? ([SECURITY.md](../../SECURITY.md), section 8)
- [ ] Who runs a penetration test of our deployment, and who fixes what it
  finds? ([path to production](../../locales/en-001/path-to-production/index.md))
- [ ] Who adapts the threat model to our environment?
  ([threat model](../../spec/governance/threat-model.md))
- [ ] Where do token keys, database credentials, and backup keys live?
  ([threat model](../../spec/governance/threat-model.md), section 1;
  [backup and restore](../../spec/operations/backup-and-restore.md))
- [ ] Who receives the project's security advisories, and which versions get
  fixes? ([SECURITY.md](../../SECURITY.md), sections 3 and 8)
- [ ] Have we read the gaps that remain in the audit trail and in token
  revocation?
  ([path to production](../../locales/en-001/path-to-production/index.md))

### Operation

- [ ] Who hosts it, who operates it, and who is on call? There is no support
  organization behind WPM.
  ([path to production](../../locales/en-001/path-to-production/index.md))
- [ ] What are our recovery targets, and when did we last restore a copy of our
  own data? The project's gate is a drill within the last 90 calendar days.
  ([backup and restore](../../spec/operations/backup-and-restore.md),
  [readiness assessment](../../spec/readiness-assessment.md), section 4)
- [ ] Who builds the dashboards and alerts?
  ([path to production](../../locales/en-001/path-to-production/index.md))
- [ ] How large is our workforce, against what was measured?
  ([path to production](../../locales/en-001/path-to-production/index.md),
  [BENCHMARKS.md](../../BENCHMARKS.md))
- [ ] Which scheduled tasks must run, and what runs them?
  ([INSTALL.md](../../INSTALL.md),
  [deployment](../../spec/operations/deployment.md))
- [ ] How will we upgrade?
  ([upgrade and migration](../../spec/operations/upgrade-and-migration.md))

### Accessibility and language

- [ ] Who audits our deployment against our accessibility standard, with
  people who use assistive technology?
  ([accessibility statement](../../spec/governance/accessibility-statement.md))
- [ ] Which languages must we offer, and who reviews each translation?
  ([official-language statement](../../spec/governance/official-language-statement.md))

### Supplier and procurement

- [ ] Who is the supplier in our contract: ourselves, or an organization that
  hosts and supports it for us?
  ([supplier assurance](../../spec/supplier-assurance.md),
  [assessment checklist](../../spec/governance/assessment-checklist.md))
- [ ] Which certifications and contract terms do we require of that supplier?
  Several of the terms noted there are marked unverified.
  ([supplier assurance](../../spec/supplier-assurance.md))
- [ ] If we need a DTAC form, who is the manufacturer that completes it?
  ([DTAC notes](../united-kingdom/national-health-service/digital-technology-assessment-criteria/2.0/index.md))
- [ ] Does the licence suit our use? ([LICENSE.md](../../LICENSE.md))
- [ ] Have we read how AI tools were used to build the software?
  ([AI_STATEMENT.md](../../AI_STATEMENT.md))

## What this guide did not check

- It does not check that any cited document is correct or current. Several
  say they are older than the code: the DTAC notes describe version 0.1.0, and
  the assessment checklist says some of its answers are stale.
- It does not cover the mobile apps, the bridges to the sibling
  project-portfolio-management and contact-relationship-management apps, or
  any one country's law.
- It is a reading list and a list of questions. It is not an assessment of
  WPM, and completing it certifies nothing.

## Where next

- [Your first hour](first-hour.md): run the demo with fictitious data.
- [The FAQ](../faq/index.md).
- [The specification](../../spec/index.md).
- To ask a question or report a problem: [README.md](../../README.md#getting-help).

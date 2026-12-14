# Workforce Planning Management FAQ

Workforce Planning Management (WPM) is a demo for exploring staffing decisions
and the work around them, from opening a vacancy to checking a payslip. Use
fictitious people and organizations throughout.

[Getting started](#getting-started) · [Planning and hiring](#planning-and-hiring) ·
[Employee and manager tasks](#employee-and-manager-tasks) ·
[Privacy and deployment](#privacy-and-deployment)

## Getting started

### Where do I sign in to try WPM?

The public website hosts the guides. To try the application, use a local demo
with an empty PostgreSQL database set as `DATABASE_URL`. From the repository
root, run `make run-demo-service`. Once the API is listening, use a second
terminal to run `python3 scripts/demo-data.py http://localhost:1241` and then
`make run-demo-ui`. Open the address the UI prints and sign in as
`example@example.com` to start the guided tour. This demo sign-in takes you
straight into the app without an email link. [Prerequisites](../../INSTALL.md)
and [demo commands](../../Makefile). To use containers for the database and the
API instead, follow [your first hour](../tutorials/first-hour.md).

### Which walkthrough should I use?

Open **Help** in the app header and choose the employee, manager, or HR
walkthrough. Choose employee to find your own training or payslips, manager to
review your team's qualifications or agree a goal, and HR to verify a
qualification or open a vacancy. You can read the walkthroughs before signing
in. [Help and learning](../../spec/help-and-learning.md).

### Can I try it with a spreadsheet of our employees?

Use the supplied demo data or invent a small team. For example, two fictitious
part-time workers in the same department are enough to explore why headcount
and full-time equivalents differ. Keep actual staff records in your
organization's approved systems. The project documents the work still needed
before a live deployment. [Path to production](../../locales/en-001/path-to-production/index.md).

## Planning and hiring

### Why do we have two people but only one full-time equivalent?

Headcount counts people. Full-time equivalents (FTE) add their contracted
shares of full-time work. Two people who each work half time count as two
people and together supply one contracted FTE. When estimating what they can
take on next month, also check approved leave and time reserved for running
existing services. [Headcount snapshots](../../spec/strategic-workforce-planning.md)
and [available capacity](../../spec/delivery-capacity.md).

### Can I try a hiring freeze without changing anyone's job?

Yes. In the planning screen, create a draft for the same department and target
date as your baseline. Enter the headcount you would need even if recruitment
stopped. The forecast assumes no new hires, so its gap shows what would be left
to cover. You can keep several plans and have one active plan per organization.
Editing a demand line leaves employment records alone. Publishing immutable
scenario versions is still on the task list. [Workforce plans](../../spec/strategic-workforce-planning.md)
and [scenario versions](../../spec/workforce-planning-and-scenarios.md).

### A forecast shows a gap of +2. Are we short or overstaffed?

Short by two people. WPM subtracts projected supply from planned demand. If
the target is ten and eight people are projected to be there, the gap is +2.
A negative gap means a projected surplus. Check the convention when comparing
reports. The US Health Resources and Services Administration dashboard subtracts
in the opposite order, so the same shortage appears as −2 there.
[WPM gap calculation](../../spec/strategic-workforce-planning.md) and
[US dashboard definitions, page 1 (PDF)](https://data.hrsa.gov/Content/Documents/topics/About%20the%20Workforce%20Projections%20Dashboard.pdf).

### Why does the forecast say “insufficient history”?

To project permanent staff, WPM needs an annual leaving rate. It uses the
assumption on the plan or derives a rate from the organization's dated
headcount and leaver records. A newly seeded team can have a headcount today
without enough history to estimate departures. Enter an explicit assumption
for a what-if plan, or have the operator schedule headcount snapshots so an
observed rate can build up. Fixed-term engagements use their recorded end
dates, and the forecast identifies those it assumes will continue.
[Forecast rules](../../spec/strategic-workforce-planning.md),
[engagements](../../spec/engagements.md), and [scheduled tasks](../../spec/operations/deployment.md).

### We meet our headcount target. Why does a skills gap remain?

Headcount alone says nothing about which skills the team can cover. For a
demand line with a role profile, WPM counts workers in that department whose
recorded proficiency meets each required skill level. A team of eight might
need three people with a particular skill and have only one recorded at that
level. Check the role requirement and the skills records before deciding
whether to train, redeploy, or recruit. [Role profiles and competency gaps](../../spec/strategic-workforce-planning.md).

### Can WPM tell me how many people a service needs from its workload?

The planner supplies the staffing target. If a workload study estimates that a
service needs twelve people, enter twelve as the demand for the department and
date, then examine projected supply and skill coverage. WPM's forecast answers
how far the team is from that target. For an example of how to *derive* a
target, Namibia used the World Health Organization's Workload Indicators of
Staffing Need (WISN) method, applying activity times to facility workloads.
[WPM demand lines](../../spec/strategic-workforce-planning.md) and
[WHO country studies, section 12.1](https://www.who.int/publications/i/item/9789241510059).

### Can I add up skill pools to see whether a programme can start?

The same person can qualify for several pools, so adding their capacities can
count that person twice. Use the start check for the programme's claims in each
pool and month. It accounts for active demand and committed partner capacity.
If a pool is short and a partner has yet to provide a commitment, the answer
can be *unknown*. The person deciding whether to proceed or defer records a
reason. [Delivery capacity and the start check](../../spec/delivery-capacity.md).

### Does activating a plan open vacancies for HR?

HR opens a requisition separately. In **Vacancies**, use **Open a requisition**,
enter the department, job title, and headcount, and choose **Create**. A target
in a plan expresses demand, a position is a budgeted seat, and a requisition
is the record used to recruit. A vacant seat can therefore exist before a
recruiter starts looking for applicants. [Positions](../../spec/positions.md)
and [hiring workflow](../../spec/talent-acquisition.md).

## Employee and manager tasks

### How do I book leave, check my balance, or cancel a request?

Open **My details**, then **My time off**. Choose the kind of leave and the
start and end dates. The balance separates requests awaiting a decision from
approved time already taken or booked ahead. An unknown balance means there
is no recorded allowance for that kind. You can cancel a pending request or
approved leave that has yet to start. [My time off](../../spec/self-service-and-worker-requests.md).

### Why can't I assign someone to a shift when the team is short?

Check the person's other shifts and approved leave for that date. WPM refuses
overlapping assignments and assignments during approved leave, even for an
understaffed shift. Check the team calendar, then look for another available
colleague or change the proposed shift. [Shift and leave rules](../../spec/workforce-management.md).

### I finished a course elsewhere. Why does my training still show as due?

On **My profile**, open **My mandatory training and certifications** to see
which requirement is due. Ask HR to record the external completion against
that requirement, with the date and where you completed it. If the item is a
qualification, declare it on your profile so HR can verify the evidence. A
manager can find outstanding items for their reports in the team panels on
**My profile**. [Training and qualifications walkthroughs](../../spec/help-and-learning.md).

### Where is my payslip, and who can correct a mistake?

Open **My payslips** from **My profile**. A slip appears once the payroll run
is approved or paid. If a period is missing, ask payroll whether the run has
reached approval and whether you are included. Contractors are paid through
their supplier. For a slip you can see, open a query on that slip so payroll
can investigate. [My payslips](../../spec/staff-records-and-pay.md) and
[payroll runs](../../spec/payroll-compensation.md).

### If I give feedback in a 360° appraisal, who sees my score?

The person running the appraisal can see who has responded for follow-up.
In the shared report, peer and direct-report scores appear by group and
competency. A group needs at least three responses for that competency before
the report shows its result. A manager's score and a self-assessment can each
appear with a single response. Keep that distinction in mind when answering.
[360° feedback and reporting](../../spec/talent-development.md).

## Privacy and deployment

### Can my manager see my home address when I update it?

Your home address, personal email, and telephone numbers are in **My details**.
Under the reference access policy, you, HR, and payroll can read those contact
details. Your manager's role alone does not grant access. When you save an
edit, the audit records that your details changed and leaves the address
itself out of the log. [Self-service contact details](../../spec/self-service-and-worker-requests.md).

### Why is my department's wellbeing survey result hidden?

WPM withholds both the score and the count when a department has fewer than
five responses, so a colleague cannot work backwards to someone's answer in a
small team. A hidden result tells you nothing about morale. Even in a larger
group, the count is of responses. WPM stores no author on a response, so it
cannot tell how many distinct people replied.
[Anonymous wellbeing pulse](../../spec/requirements.md#wpm-r28--wellbeing-pulse-anonymous).

### Does an empty allocation mean someone is free to take more work?

First check whether the pool tracks allocations for that month. In a tracked
pool, zero means no allocation is recorded there. In an untracked pool, the
person's allocation is unknown. Before promising their time, check their other
commitments, contracted hours, and approved leave. Allocations describe
planned work. They do not measure individual productivity.
[Per-person allocation](../../spec/workforce-planning-and-scenarios.md).

### If I change language, will payroll use my country's rules?

The language picker changes the interface and the language in the page address.
Payroll uses the organization's configuration. Its demo deductions are
illustrative, and marking a run paid records a status without sending money.
Anyone evaluating WPM for a country or region should check which rules have
been implemented and which translations have had human review.
[Worldwide coverage](../../spec/worldwide.md), [payroll](../../spec/payroll-compensation.md),
and [translation review record](../../workforce-planning-management-ui-with-svelte/content/locales/REVIEW.md).

### Do I need the contact or project management applications to try WPM?

No. You can run the WPM demo on its own. If you enable a bridge to
contact-relationship-management or project-portfolio-management, the bridge
exchanges references and counts. For example, a planner can see demand on a
linked pool while the partner keeps its own staff records. The tutorial walks
through a pool link and shows what each side can read.
[Family bridges tutorial](../tutorials/family-bridges.md).

### A page refuses access or a figure looks wrong. Where do I go?

For a missing record or a refused action, check the selected organization
where the page offers a choice, then ask your manager or HR about access.
For a suspected bug, open **Help** and follow the issue-tracker link. Include
the page, your steps, the expected result, and what appeared, using fictitious
data. Report a security problem privately using the project's security policy.
[Getting help](../../README.md#getting-help) and [security reporting](../../SECURITY.md).

## How the questions were chosen

These are anticipated questions, informed by WPM's workflows and by primary
sources reviewed on 2026-11-26. Australia's scenario planner lets users vary
inputs against a baseline, which prompted the hiring-freeze example. The WHO
country studies and US dashboard guide linked above informed the questions
about setting a staffing target and interpreting the sign of a gap.
[Australian Government HeaDS UPP Scenario Planner](https://hwd.health.gov.au/headsupp/).

HR product documentation suggested questions users encounter in daily work.
Frappe HR connects a staffing plan to vacancies and documents why an employee
might be missing a payslip. Odoo's scheduling guide considers overlapping
shifts and time off. The answers above describe the corresponding WPM
workflows. [Frappe HR staffing plan](https://docs.frappe.io/hr/staffing-plan),
[Frappe HR payslip help](https://docs.frappe.io/hr/frappe-hr-mobile/help-articles/why-are-salary-slips-not-showing-in-the-frappe-hr-mobile-app),
and [Odoo Planning](https://www.odoo.com/documentation/saas-18.3/applications/services/planning.html).

# Translation review record (WPM-R94, WPM-D64)

English (`en-001`) is the source. Every other locale was **written by an AI assistant** and
**has not been reviewed by a person**. A locale is "reviewed" only when its row below names a
reviewer, a date and a scope, and says the outcome. Until then, treat it as a draft: do not
present it to users as a professional translation, and do not rely on it to meet a legal duty
to offer a service in that language.

| Locale | Language | Written by | Reviewer | Reviewed on | Scope | Outcome |
| --- | --- | --- | --- | --- | --- | --- |
| `ar-001` | Arabic | AI assistant, 2026-10-10 | none | not reviewed | not reviewed | not reviewed |
| `bn-001` | Bengali | AI assistant, 2026-10-10 | none | not reviewed | not reviewed | not reviewed |
| `cy-001` | Welsh | AI assistant, 2026-10-10 | none | not reviewed | not reviewed | not reviewed |
| `da-001` | Danish | AI assistant, 2026-11-21 | none | not reviewed | not reviewed | not reviewed |
| `de-001` | German | AI assistant, 2026-10-10 | none | not reviewed | not reviewed | not reviewed |
| `es-001` | Spanish | AI assistant, 2026-10-10 | none | not reviewed | not reviewed | not reviewed |
| `fr-001` | French | AI assistant, 2026-10-10 | none | not reviewed | not reviewed | not reviewed |
| `hi-001` | Hindi | AI assistant, 2026-10-10 | none | not reviewed | not reviewed | not reviewed |
| `id-001` | Indonesian | AI assistant, 2026-10-10 | none | not reviewed | not reviewed | not reviewed |
| `it-001` | Italian | AI assistant, 2026-11-21 | none | not reviewed | not reviewed | not reviewed |
| `ja-001` | Japanese | AI assistant, 2026-11-21 | none | not reviewed | not reviewed | not reviewed |
| `ko-001` | Korean | AI assistant, 2026-11-21 | none | not reviewed | not reviewed | not reviewed |
| `nl-001` | Dutch | AI assistant, 2026-11-21 | none | not reviewed | not reviewed | not reviewed |
| `pt-001` | Portuguese | AI assistant, 2026-10-10 | none | not reviewed | not reviewed | not reviewed |
| `ru-001` | Russian | AI assistant, 2026-10-10 | none | not reviewed | not reviewed | not reviewed |
| `sv-001` | Swedish | AI assistant, 2026-11-21 | none | not reviewed | not reviewed | not reviewed |
| `sw-001` | Swahili | AI assistant, 2026-11-21 | none | not reviewed | not reviewed | not reviewed |
| `ur-001` | Urdu | AI assistant, 2026-10-10 | none | not reviewed | not reviewed | not reviewed |
| `vi-001` | Vietnamese | AI assistant, 2026-11-21 | none | not reviewed | not reviewed | not reviewed |
| `zh-001` | Chinese | AI assistant, 2026-10-10 | none | not reviewed | not reviewed | not reviewed |

The 2026-10-13 additions (88 keys for the capacity, resilience, oversight, cutover and early-warning pages, including the long
"how this is worked out" texts and the twelve cutover reason sentences) were written by the same assistant in one pass, also unreviewed.
Read the long texts first: they carry meaning (an unknown is never a pass; the go/no-go is a human decision).

The 2026-10-21 additions (86 keys for the My details page and eight status words) were written by the same assistant, also unreviewed. The equality and health notices on that page are the service's English text.

The 2026-11-19 additions for injury record time entry (WPM-T551) add six
strings for time zone validation and offset choice. All 12 translations were
written by an AI assistant and await review.

The 2026-10-23 additions (the `errors.*` keys: eight sentences saying what a failed call means) were written by the same assistant, also unreviewed.

The 2026-10-28 additions (nine value words in all 12 translated locales: the leave kind `public_holiday`, and `site`, `area_of_work`, `job_role`, `staff_group`, `occupation_code`, `mandatory`, `performance`, `padr`) were written by the same assistant, also unreviewed. `padr` ("personal development review") and the three staff-record words (`job_role`, `staff_group`, `occupation_code`) are terms of art that differ between health, government and commercial employers; a reviewer should check them against the employer's own vocabulary. Two French words equal the English and are allow-listed (`site`, `performance`) in `tests/unit/untranslated.allow.json`.

The 2026-10-24 additions (the `labels.*` keys: eight accessible names for form controls; three `values.*` words for the outcome of a joint pay assessment; five `values.*` words for the Annex III categories of the AI register; two `values.*` words for position states, 2026-10-24) were written by the same assistant, also unreviewed.

The 2026-10-25 additions (`values.*` words for the kinds of equipment and how an issue ends, the three audiences of a policy, the four confidences and two bases of a skill mapping, written by the same assistant, also unreviewed): laptop, phone, pass, key, returned, written_off, all, department, job_title, exact, close, broader, narrower, authority, judgement. The German "Notebook", the Indonesian "komputer jinjing" and the French "précis" were chosen so as not to repeat the English word.

The 2026-10-30 additions (four keys for money input, WPM-T373 and WPM-T376: `expenses.badAmount`, `expenses.currencyNeeded`,
`pages.planning.budget_needs_currency` and `pages.planning.bad_budget`) were machine-translated by the same assistant, also unreviewed.
The currency codes in them (EUR, JPY, INR) are ISO 4217 codes and stay in Latin letters in every locale.

The 2026-10-30 additions for typed numbers (WPM-T375: `common.badNumber` and `common.badNumberAtLeast`) were machine-translated by the
same assistant, also unreviewed.

The 2026-10-30 plural forms (WPM-T374: nine strings that fill a count, each now a plural group with the CLDR categories its
language uses: six in Arabic and Welsh, four in Russian, three in Spanish, French and Portuguese, two in Bengali, German, Hindi and Urdu,
one in Indonesian and Chinese) were written by the same assistant, also unreviewed. Read the Arabic dual and the Russian and Welsh forms
first; the Welsh mutations after a number (`ofyniad`, `flwyddyn`) follow the spoken number and may not read well after digits.

The 2026-10-30 workstation checklist items (WPM-T386: the eight `erg.items.*` strings, the default ergonomic checklist, which was
stored as English text until then) were machine-drafted by the same assistant in all 12 languages, unreviewed. Read them for the
equipment terms (lumbar support, glare, footrest) and for whether each reads as a checklist line, not a sentence about the person.
The 2026-10-30 address labels in `en-001` ("City or locality", "State, province or region", "Postal code", WPM-T382) changed the English
the translations were made from; the translated labels were not re-read against it.
The 2026-10-31 statutory defaults page (WPM-T403: `nav.statutoryDefaults`, its title, and the 27 `statutoryDefaults.*` strings) was
machine-drafted by the same assistant in all 12 languages, unreviewed. Read the hint first: a default is a starting point to confirm,
never a statement that the deployment is under that regime. The four source statuses (read against the text, not checked, an
example, a starting point) carry meaning; "regime" was rendered as a legal system or regime, which a reviewer may want to change.
The 2026-10-31 additions to that page (WPM-T384: 13 `statutoryDefaults.*` strings for the organization picker, the home
jurisdiction, where a value came from and the three readers) were machine-drafted by the same assistant in all 12 languages,
unreviewed. "Home jurisdiction" means the legal entity's registered jurisdiction (WPM-D153), not where anyone lives; several
languages render it as the jurisdiction of registration or of the seat, which a reviewer should confirm.

The regional locales (`de-de`, `en-gb`, `en-us`, `es-es`) hold only overrides of their language
and have the same status as their language.

The text from 2026-10-10 (710 keys: every page and component, the page titles, and the closed
vocabularies under `values.*`) was written in one pass, without a glossary; earlier keys were
written earlier, also by the assistant. Expect inconsistent terminology between the two.

## How to review a locale

1. Open the locale's `ui.json` beside `en-001/ui.json` (or use the content manager at `/admin`).
2. Read it as a user would, in the app, not only as a file: the same word can need different
   forms in a heading, a button, a table column and a sentence.
3. Check that placeholders such as `{name}` are untouched, that plurals read correctly for the
   numbers that fill them (a plural group, `{"one": …, "other": …}`, holds one form per CLDR
   category the language uses; strings that are not yet plural groups still have one form), and that right-to-left languages read correctly with Latin names and numbers.
4. Check the terms the pack depends on: the HR terms (headcount, attrition, succession),
   the framework names (ESCO, ISCO, UK GDAD PCF) and the statuses under `values.*`.
5. Review the entries on the allow-list (`tests/unit/untranslated.allow.json`): a word the
   assistant left the same as English. Translate any a native speaker would not accept, and
   delete it from the list.
6. Fill in the row above (reviewer, date, scope, outcome) in the same change.

A review that finds problems is a success. Record what was fixed in the outcome column.

The 2026-10-30 addition `columns.period` (the payroll list's period column, which had no header and so a sort button with no name, found
by the right-to-left axe test of WPM-T377) copies each locale's existing `ceo.period` word; nothing new was translated.

The 2026-11-17 addition (`footer.privacyNotice`, the footer's link to the privacy notice, WPM-T523) was written by the same assistant,
also unreviewed.

On 2026-11-17 the two `zh-001` strings that used the informal 你 (`home`'s "像你自己的" and the consultation intro's 你们的) were changed
to the formal 您 and 贵组织, at the owner's request, so the Chinese catalogue is formal throughout. Still unreviewed.

The 2026-12-10 additions (WPM-T723, WPM-T724: thirteen keys in all 20 translated locales) were written by an AI assistant, also
unreviewed: `chrome.skipToContent`, `chrome.theme`, `titles.admin`, `emp.eraseConfirm`, `gantt.expand`, `gantt.collapse`,
`gantt.dependsOn`, `pages.planning.plan_timeline_caption`, `wf.gapHours` and `wf.gapHoursMinutes` are new translations;
`pay.withheld`, `pay.approve` and `pay.reopen` repeat each locale's existing words (`payrollCompliance.withheld`, `wf.approve`,
`movements.reopen`). Read the skip link first: it is the first thing a keyboard or screen-reader user meets on every page. The
"demand line" in the timeline caption may not match the word each locale uses elsewhere on the planning page, and the hour and minute
abbreviations of the rest gap follow `pages.workforce.h_wk` in each locale.

The 2026-12-10 addition for professional registrations (WPM-T713: `pages.cpd.registrations_basis`, one sentence pair in all 20
translated locales) was written by an AI assistant, also unreviewed. It carries meaning: the status is worked out from two recorded dates
and is not a check against the regulator's register. A reviewer should check the word each locale uses for "regulator" and "register"
against the health and professional regulators of the place it serves.

The 2026-12-10 addition for the shift board (WPM-T710: `wf.rotaWindow`, "Shifts from today onward", in all 20 translated locales) was
written by an AI assistant, also unreviewed. The word for a shift should match the one each locale already uses on the workforce page
(`columns.shift`, `calendar.shifts`); a reviewer should check that it does.

The 2026-12-10 additions for lists that are cut (WPM-T721: `paging.firstCounted`, `paging.peopleCut`, `paging.morePeople`, and
`paging.countPlus`, which is the figure and a plus sign in every locale) and for the skills page's dialogs and notices
(`pages.skills.merge_confirm`, `pages.skills.merged_notice`, `pages.skills.delete_confirm`, `pages.skills.deleted_notice`,
`pages.skills.merge_into_label`), in all 20 translated locales, were written by an AI assistant, also unreviewed. The first group
carries meaning: a figure or a picker rests on the first page of a list and more exist; no locale may read as a total. The skills
confirmations come before an act that cannot be undone, so a reviewer should read those first. The count in `paging.peopleCut` and
`paging.firstCounted` is not pluralized per locale (one sentence for every number), and the word for a skill is left out of the
skills sentences (the name stands alone), which avoids gender agreement in some locales but not all: check ar, ru, fr, es, it and pt.

The 2026-12-10 addition for shift cover (WPM-T711: `wf.notAvailable`, "{count} assigned person is not available", with each
locale's CLDR plural forms, in all 20 translated locales) was written by an AI assistant, also unreviewed. It carries meaning and a
privacy rule: it may say only that a person is not available, never why, so no locale may use a word for leave, sickness, holiday or
absence. A reviewer should check that first, then the plural forms (ar, cy and ru above all; the cy mutations after numbers are a
guess), and that the word for "assigned" matches the one each locale's rota uses.

The 2026-12-10 additions for a per-item read that failed (WPM-T722: `cut.notRead`, `cut.notReadHint`, `wb.pulseFailed`,
`wb.pulseAllFailed` and `pages.planning.plans_unread`, in all 20 translated locales) were written by an AI assistant, also
unreviewed. They carry meaning: a figure that could not be read is not known, and for a cutover "not known is not ready"; no locale
may soften that. `cut.notRead` follows the "Overall:" label, so its grammar should be checked against `cut.overall` in each
locale. The word for a cutover follows what each locale's `cut.*` strings already use only loosely; a reviewer should align it.
The count in `plans_unread` sits in brackets so that one sentence serves every number.

The 2026-12-18 additions for editing an emergency contact (WPM-T756: `contacts.edit`, `contacts.editNamed`, `contacts.editTitle`,
`contacts.nameNeeded`, `contacts.relationshipNeeded`, `contacts.phoneNeeded`, `contacts.emailNeeded`, in all 20 translated
locales) were written by an AI assistant, also unreviewed. The last four tell a person how to correct a field, so a reviewer should
read those first; `phoneNeeded` must keep the figures 5 and 15.

The 2026-12-22 additions (WPM-T766, WPM-T775: `common.retry`, `pay.leftOff` and the five `pay.leftOffReason` sentences, in all 20 translated
locales) were written by an AI assistant, also unreviewed. A reviewer should check that the word for a payroll run matches the one each locale
uses on the payroll page.

The 2026-12-24 addition on the payroll run's page (WPM-T772: `pay.benefitsNotDeducted`, in all 20 translated locales) was written by an AI assistant, also
unreviewed. It must say that the cost was *not* taken from the pay.

The 2026-12-24 addition for a request refused because too many were sent (WPM-T811: `errors.tooMany`, in all 20 translated locales) was
written by an AI assistant, also unreviewed. It must keep both halves: wait a minute, then try again.

The 2026-12-24 additions for text that was built in components (WPM-T781: 21 keys, such as `pages.skills.rename_named`, `ap.defaultCompetencies` and
`pages.planning.line_serves`, in all 20 translated locales) were written by an AI assistant, also unreviewed. Read the names of buttons and fields in a
sentence: a name is put into them, and some languages need another word order or ending.

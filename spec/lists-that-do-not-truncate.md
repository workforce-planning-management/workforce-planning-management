# Lists that do not cut off or fan out (2026-12-02)

> **Status: built for the approver's leave list, the workers page, a worker's timesheet (WPM-T709) and the shift board (WPM-T710,
> both 2026-12-10); the other screens that show only a first page are not done (WPM-T721).**
> Requirement **WPM-R306**, decision **WPM-D245** and tasks **WPM-T685**, **WPM-T709**, **WPM-T710** and **WPM-T785** ([tasks.md](tasks.md)).

## Requirements

### WPM-R306 — A list for people to work through is paged, and is one call

A page that lists what waits for a person (leave to decide, workers to read) reads it in pages of a stated size with a way to ask
for the next, and in one call, not one call per row. A list that holds more than one page says so and offers the rest; it is never
cut off without a word, and an unknown is never drawn as an empty list. `GET /api/leave-requests?status=requested` returns leave
requests across workers (default 100 a page, `requested` by default, or `approved`, `rejected`, `cancelled`), each with the name of who
asked; it is for privileged callers (the route's audience), and a caller whose scope is organizations sees only those. The workforce
page reads it instead of fetching every worker and then each worker's requests; the workers page is paged with a "show more".

A change of filter immediately retires the old rows, errors and next-page cursor, including during a search pause.
Only the new list can supply a next page. A refresh of the same list keeps the pages already requested (WPM-T849).

*Acceptance:* `tests/requests/workforce.rs` (`pending_leave_is_one_paged_call_with_the_name`: a page of one follows the link until both
requests are seen, each row carries the name, a decision moves a request between lists, a bad status is `422`);
`tests/enforcement_gates.rs` (an operator and an HR admin by membership read it, a plain member does not); the UI type check, lint and unit tests.

### A worker's timesheet is paged, and a day's overtime is from the whole day (WPM-T709, 2026-12-10)

`GET /api/workers/{pid}/time-entries` used to take the first 1,000 entries of the window and derive each day's overtime from the rows
it kept, with no sign that it had stopped: a day cut by the limit showed too little overtime, or none. It now answers a page
(`?limit=`, default and most 500, ordered by date then entry) with `Link: rel="next"` while more follow, and a limit over 500 is
`422`, not silently lowered. The `overtime` list covers the dates on the page, and each date's minutes are totalled by the database
over **every** live entry of that date, so a date the page boundary splits shows the same figure on both pages as when it is asked for
alone. A client that adds the pages together must take a date's overtime once, not once per page.

*Acceptance:* `tests/requests/workforce.rs` (`a_timesheet_page_shows_a_split_dates_whole_overtime`: a page of two cuts a day of three
entries; both pages and the day asked alone say 110 minutes; every entry is seen once; a limit of 1,000 is `422`).

### The shift board asks for a window of days (WPM-T710, 2026-12-10)

`GET /api/shifts` used to return the first 1,000 shifts by start, and the board asked for no date, so once 1,000 older shifts existed
the later ones vanished without a word. It now takes `?from=&to=`: every shift any part of which falls in those days, so a night
shift that began the evening before `from` is there and one that ended as `from` opened is not. Either end may be left out; `to`
before `from` is `422`. The answer is a page (default 500, `Link: rel="next"`), ordered by start and then the row's id so two shifts
that start together keep their places. The board asks from today with no end, says so, and offers the rest. **The days are UTC days**
until a duty site has a time zone (WPM-T712): the board sends the UTC date of now, so a shift under way is never left off.

*Acceptance:* `tests/requests/workforce.rs` (`the_rota_window_holds_every_shift_in_it_a_page_at_a_time`); `tests/e2e/workforce.spec.ts`.

### A list is filtered before it is cut (WPM-T785, 2026-12-24)

Candidates, expiring training and succession plans used to read the first 500 or 1,000 rows and then drop those the caller may not
see, or whose consent had run out, so a page could be short or empty while rows that belonged on it were left out. The rule is now in
the query, and each answers a page (default and most 500) with `Link: rel="next"` while more follow. The development page offers the rest
of the plans and of the certificates. A list row carries neither the internal `id` nor `deleted_at`.

The org chart leaves out people who have left, in the drawing and in its size. A person whose manager is not drawn (none, a leaver, a
deleted record, or someone in another organization) is a root, so nobody disappears because their manager did.

*Acceptance:* `tests/requests/lists.rs` (`a_list_is_filtered_before_it_is_cut_and_carries_no_internal_id`); `tests/enforcement_org_scope.rs`
(`a_page_of_expiring_training_is_full_for_a_caller_who_sees_one_organization`); `tests/requests/hr.rs` (the org chart after a manager
leaves); `tests/e2e/development.spec.ts`.

## Design decisions

### WPM-D245 — One list call that joins the name, not a fan-out

The workforce page used to fetch up to 500 workers and then one leave list for each, so a load or a decision cost hundreds of calls
and one failure stopped the page. The service now answers with the request and the worker's display name in one query, for the
privileged audience that can already read every worker's leave. **Rejected:** a per-manager variant (a manager's reports come from
the worker list and its need-to-know rules, a larger change); raising the cap (it moves the cut-off, not removes it).

The shared paged loader invalidates outstanding reads on reset. A directory search delays only its network request.
A filter change can therefore clear the list even when the next read has yet to start (WPM-T849).

## Tasks

WPM-T685 is in [tasks.md](tasks.md).

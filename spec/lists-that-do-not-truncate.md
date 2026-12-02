# Lists that do not cut off or fan out (2026-12-02)

> **Status: built for the approver's leave list and the workers page; the rest of the 2026-11-25 shift-board list is not done.**
> Requirement **WPM-R306**, decision **WPM-D245** and task **WPM-T685** ([tasks.md](tasks.md)).

## Requirements

### WPM-R306 — A list for people to work through is paged, and is one call

A page that lists what waits for a person (leave to decide, workers to read) reads it in pages of a stated size with a way to ask
for the next, and in one call, not one call per row. A list that holds more than one page says so and offers the rest; it is never
cut off without a word, and an unknown is never drawn as an empty list. `GET /api/leave-requests?status=requested` returns leave
requests across workers (default 100 a page, `requested` by default, or `approved`, `rejected`, `cancelled`), each with the name of who
asked; it is for privileged callers (the route's audience), and a caller whose scope is organizations sees only those. The workforce
page reads it instead of fetching every worker and then each worker's requests; the workers page is paged with a "show more".

*Acceptance:* `tests/requests/workforce.rs` (`pending_leave_is_one_paged_call_with_the_name`: a page of one follows the link until both
requests are seen, each row carries the name, a decision moves a request between lists, a bad status is `422`);
`tests/enforcement_gates.rs` (an operator and an HR admin by membership read it, a plain member does not); the UI type check, lint and unit tests.

## Design decisions

### WPM-D245 — One list call that joins the name, not a fan-out

The workforce page used to fetch up to 500 workers and then one leave list for each, so a load or a decision cost hundreds of calls
and one failure stopped the page. The service now answers with the request and the worker's display name in one query, for the
privileged audience that can already read every worker's leave. **Rejected:** a per-manager variant (a manager's reports come from
the worker list and its need-to-know rules, a larger change); raising the cap (it moves the cut-off, not removes it).

## Tasks

WPM-T685 is in [tasks.md](tasks.md).

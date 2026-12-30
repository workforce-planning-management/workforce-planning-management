# Benchmarks

Two kinds of measurement live here: the load test (`scripts/load-test.sh`, from WPM-T196, 2026-10-20), which drives the
service and its database, and the Criterion benchmarks of the pure rules (`benches/`, from WPM-T495, 2026-11-15), which show how
a rule grows with the organization without a database in the number (WPM-D195). The latest of each is first; the history follows.

## Planning memory and weighted group projection (WPM-T672, 2026-12-30)

Before WPM-T672 (commit `643c930c`), `controllers/planning/staff.rs` read SQL-grouped worker counts and expanded every group
with `std::iter::repeat_n` into one `Person` per worker (up to 200,000 entries per request). After WPM-T672 (commit `23d327c8`),
the planning forecast and cost views pass `WeightedPerson` counts straight into `planning::project_by_basis_groups` and
`planning::contract_fte_groups` without expansion.

**End-to-end HTTP measurement (same seed and hardware):** Apple M-series laptop (`Darwin arm64`, 16 CPUs), Rust 1.100.1,
release binaries of `643c930c` ("before") and `23d327c8` ("after"), local PostgreSQL (`shared_buffers=256MB`, `max_connections=100`),
20 service database connections, `APP_ENV=demo`, sign-in enforcement and rate limits off. Seed: 200,000 active permanent workers
in one organization across 20 departments (`dept-0`..`dept-19`, 10,000 workers each, the `scripts/load-test.sh` shape) and one
workforce plan with a demand line in all 20 departments. Driven by `oha` for 10 seconds per stream while sampling the service
process's resident memory (`ps -o rss=`) every 50 ms. Idle resident memory was 23.1 MiB (before) and 23.4 MiB (after); response
JSON bodies for both `/forecast` and `/cost` were byte-for-byte identical between versions.

| Version | Endpoint | Concurrency | requests/s | p50 ms | p95 ms | p99 ms | Peak RSS MiB | Errors |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| before (`643c930c`) | `/api/workforce-plans/{pid}/forecast` | 8 | 24.5 | 350.9 | 542.8 | 610.2 | 62.5 | 0 |
| after (`23d327c8`) | `/api/workforce-plans/{pid}/forecast` | 8 | 33.3 | 215.3 | 506.4 | 816.6 | 30.0 | 0 |
| before (`643c930c`) | `/api/workforce-plans/{pid}/cost` | 8 | 16.4 | 453.2 | 736.5 | 779.6 | 70.8 | 0 |
| after (`23d327c8`) | `/api/workforce-plans/{pid}/cost` | 8 | 31.3 | 268.3 | 338.2 | 380.0 | 30.6 | 0 |
| before (`643c930c`) | `/api/workforce-plans/{pid}/forecast` | 32 | 26.5 | 1,217.9 | 1,848.4 | 2,633.1 | 108.5 | 0 |
| after (`23d327c8`) | `/api/workforce-plans/{pid}/forecast` | 32 | 41.6 | 784.1 | 1,021.2 | 1,180.1 | 34.6 | 0 |

**Pure-core Criterion benchmarks** (`cargo bench --locked -p workforce-planning-management-domain --bench rules -- planning/ --warm-up-time 1 --measurement-time 2`,
same laptop, Rust 1.100.1, bench profile, 100 samples, middle of Criterion's estimate):

| Benchmark | 1,000 | 10,000 | 50,000 | 200,000 | Grows |
|---|---:|---:|---:|---:|---|
| `planning/project_by_basis` (expanded `Person` slice) | 3.92 µs | 31.5 µs | 169 µs | 668 µs | linearly in worker count |
| `planning/project_by_basis_groups` (weighted `WeightedPerson` slice) | 1.47 µs | 1.51 µs | 1.92 µs | 1.73 µs | with distinct groups, not headcount |
| `planning/contract_fte` (expanded `Person` slice) | 1.97 µs | 22.0 µs | 90.6 µs | 360 µs | linearly in worker count |
| `planning/contract_fte_groups` (weighted `WeightedPerson` slice) | 0.56 µs | 0.60 µs | 0.60 µs | 0.64 µs | with distinct groups, not headcount |

What it shows: removing the `repeat_n` expansion cuts peak resident memory above idle by 83%–87% at 200,000 workers
(108.5 MiB down to 34.6 MiB at 32 concurrent forecast requests), raises cost throughput by 91% and forecast throughput at 32
connections by 57%, and keeps pure projection time flat as headcount grows. What it does **not** show: sign-in enforcement,
rate limits, a remote or managed database, workforces with hundreds of thousands of distinct `(employment_type, fte_percent,
engagement_end)` combinations (where the SQL group count approaches headcount), or run-to-run variance across repeated trials.

## Full Criterion run through 200,000 workers (WPM-T546, 2026-12-30)

`cargo bench --locked -p workforce-planning-management-domain --bench rules -- --warm-up-time 1 --measurement-time 2` and
`cargo bench --locked --bench requests -- --warm-up-time 1 --measurement-time 2`, Criterion 0.8.2, Rust 1.100.1, bench profile,
Apple M-series laptop (16 cores). **Not a quiet machine:** host load averages were 30.35 / 17.07 / 27.02 at start and
35.03 / 42.71 / 38.23 at end, so treat these as upper-bound orders of magnitude until rerun on an idle host (WPM-T546 stays
part-done). Middle of Criterion's estimate; synthetic deterministic inputs.

**Pure rules (`--bench rules`):**

| Benchmark | 1,000 | 10,000 | 50,000 | 200,000 |
|---|---:|---:|---:|---:|
| `capacity/pool_supply_centi` | 21.7 µs | 223 µs | 1.04 ms | 4.09 ms |
| `pay_gap/report` | 43.0 µs | 446 µs | 3.15 ms | 15.7 ms |
| `planning/project_by_basis` (expanded) | 4.08 µs | 31.2 µs | 232 µs | 857 µs |
| `planning/project_by_basis_groups` (weighted) | 2.22 µs | 2.48 µs | 3.08 µs | 1.86 µs |
| `planning/contract_fte` (expanded) | 1.88 µs | 18.7 µs | 98.9 µs | 408 µs |
| `planning/contract_fte_groups` (weighted) | 0.62 µs | 0.95 µs | 0.71 µs | 0.59 µs |
| `working_time/breaches_by_worker` (20 shifts/worker) | 669 µs | 7.99 ms | 43.5 ms | 251 ms |
| `duplicates/possible_duplicates` | 1.74 ms | 17.5 ms | 93.5 ms | 358 ms |

**Request-layer rules (`--bench requests`):**

| Benchmark | 1,000 | 10,000 | 50,000 | 200,000 |
|---|---:|---:|---:|---:|
| `directory/search/two_terms_one_department` | 132 µs | 1.43 ms | 6.85 ms | 29.0 ms |
| `directory/search/empty_query` | 243 µs | 2.42 ms | 11.7 ms | 47.5 ms |
| `directory/json` | 178 µs | 1.79 ms | 9.92 ms | 60.3 ms |
| `csv/parse` | 518 µs | 4.26 ms | 22.7 ms | 91.8 ms |
| `csv/write` | 53.8 µs | 522 µs | 2.78 ms | 11.7 ms |

Single-item request operations: `access/classify_read/first` **13.6 ns**, `access/classify_read/near_the_end` **5.05 µs**,
`access/classify_read/no_match` **4.38 µs**, `link_token/hash` **336 ns**.

What it shows: at the supported 200,000-worker size every pure rule and request helper completes in under 360 ms even on a
busy laptop (`duplicates/possible_duplicates` is 358 ms, `working_time/breaches_by_worker` over 4,000,000 shifts is 251 ms,
and `csv/parse` holds ~208 MiB/s across 200,000 rows). What it does **not** show: figures from an idle machine, database I/O,
or network/TLS overhead.

## What a request pays apart from the database (WPM-T527, 2026-11-17)

`cargo bench --bench requests` (the service), Criterion 0.8.2 with its defaults, Rust 1.100.0, the bench profile, one Apple
M-series laptop (16 cores). **Not a quiet machine:** other work held its load average between about 16 and 36 during the run,
so read these as orders of magnitude, not as figures to compare with WPM-T495's. The middle of Criterion's estimate.

| Benchmark | 1,000 | 10,000 | 50,000 |
|---|---:|---:|---:|
| directory search, two terms in one department | 134 µs | 1.36 ms | 7.1 ms |
| directory search, empty query (every entry, sorted) | 237 µs | 2.33 ms | 11.9 ms |
| the directory's JSON | 176 µs | 1.77 ms | 21 ms |
| CSV import (`parse_csv`, five fields, some quoted) | 0.95 ms | 4.2 ms | 48 ms |
| CSV export (`row`, each row) | 115 µs | 0.53 ms | 5.4 ms |

The read classification every `GET` runs before its handler: 15 ns for the first pattern in `READS`, 4.6 µs for one near the
end, and 4.3 µs for a path no pattern matches (the whole list, about 300 patterns, scanned in order). A link token's SHA-256:
0.66 µs.

What it shows: none of these is what a request waits for, which is the database. The read classification is a linear scan,
so its cost grows with the route table, but at about 5 µs it is far below a query. **An empty directory query costs more than
a narrow one** because every entry is kept and sorted, and the sort lowercases both names for each comparison; at 50,000 that
is 12 ms. The directory's JSON at 50,000 (21 ms) is a whole-organization answer, which a paged list avoids. What it does
**not** show: figures on a quiet machine; 200,000; the database, network or the rest of serialisation, which the load test
measures.

### Comparing two runs

Criterion reports a change against a saved baseline but never fails on one. `scripts/bench-compare.py` does: after
`cargo bench --bench requests -- --save-baseline before` on one commit and `cargo bench --bench requests -- --baseline before`
on the next, it prints each benchmark's change with its 95% interval and exits 1 when the whole interval is above the
threshold (`--threshold`, 10% by default). It is for one quiet machine, and the first trial shows why: the same code, run
again minutes later while the load rose from about 17 to 35, came out 42% to 116% slower on the three read-classification
benchmarks, and the script failed, rightly, on what was only the machine. CI does not run it.

## Criterion benchmarks (WPM-T495, 2026-11-15)

`cargo bench --bench rules` (the service) and `cargo bench --bench matching` (the matcher), Criterion 0.8.2, its defaults
(3 s warm-up, 100 samples), Rust 1.100.0, the bench profile, one Apple M-series laptop (16 cores), nothing else running. The middle
of Criterion's estimate; inputs are synthetic and made from each worker's index.

| Benchmark | 1,000 | 10,000 | 50,000 | Grows |
|---|---:|---:|---:|---|
| capacity pool supply (`pool_supply_centi`: a role and a skill member, a third on leave) | 15 µs | 151 µs | 780 µs | linearly (66 M workers/s throughout) |
| pay gap report (four declared groups, five categories, variable pay) | 40 µs | 484 µs | 5.6 ms | faster than the size (25 down to 9 M workers/s) |
| plan projection by basis | 3.2 µs | 23 µs | 120 µs | linearly |
| contract FTE | 0.78 µs | 8.8 µs | 44 µs | linearly |
| rest breaches by worker (20 shifts each, 11 h rest) | 0.76 ms | 15 ms | 90 ms | faster than the size (26 down to 11 M shifts/s) |
| possible duplicates (one new worker against everyone held) | 1.9 ms | 22 ms | 220 ms | faster than the size, with a wide spread (±12%) |
| matcher, one record against everyone held (`rank_one_to_many`) | 2.9 ms | 19 ms | 81 ms | linearly or better |

One matcher comparison (`match_workers`, a pair) is 1.2 µs; the string scorers are 44 to 180 ns a pair.

What it shows: every rule a view runs per worker costs less than a millisecond at 50,000 except three. **Possible duplicates** is the
one to watch: 220 ms at 50,000 is on every worker created or imported, and it grows faster than the organization, so at 200,000 it
would approach a second before any database work. **The pay gap report** and **rest breaches** also grow faster than the size (sorting
and a map keyed by worker), but stay small at 50,000. What it does **not** show: any database, network or serialisation cost, which the
load test measures; 200,000 (not run, to keep a full run to minutes); a second machine; and run-to-run spread beyond Criterion's own
interval. CI runs each benchmark once (`cargo test --bench`), so a benchmark that panics or stops building fails; it times none.

## Load scenarios (WPM-T496, 2026-11-15)

`scripts/load-test.sh` with its scenarios (WPM-D195), Postgres 18 in Podman on the same laptop, the release build, 20 database
connections, sign-in enforcement and rate limits off. The bar is WPM-D95's: p95 at most 2 seconds and no failed request
(`LOAD_CHECK=1`). oha's own cancellation of the requests in flight when a timed stream ends is not counted as a failure.

**Concurrency ramp** (`LOAD_RAMP="8 16 32 64"`, 10,000 workers, 5 s per route; p95 ms, no request failed at any step):

| Route | 8 | 16 | 32 | 64 |
|---|---:|---:|---:|---:|
| worker list (50) | 3 | 4 | 9 | 18 |
| directory | 19 | 38 | 165 | 155 |
| capacity | 152 | 412 | 1,001 | **1,779** |
| plan forecast / cost | 28 / 21 | 55 / 25 | 225 / 130 | 209 / 140 |
| CPD overview | 20 | 22 | 168 | 118 |
| workforce overview / metrics / insights | 27 / 7 / 5 | 39 / 10 / 13 | 201 / 30 / 24 | 245 / 47 / 114 |
| key-person register | 59 | 176 | 293 | 542 |
| working time | 179 | 379 | 1,095 | **1,341** |
| `/_health/live` (requests/s) | 25,080 | 33,698 | 35,881 | 36,679 |

All 48 streams meet the bar. Throughput stops rising at about 16 connections for most routes (the worker list holds about 5,000
requests/s from 16 to 64), so past that point more connections only queue: **capacity** (p95 1.78 s at 64, 61 requests/s) and **working
time** (1.34 s) are the two closest to the bar, and would be the first to miss it at more connections or a larger organization.

**Reads and writes at once** (`LOAD_MIX=1`, 10 s): four reads at 8 connections each while 2 connections create workforce plans.

| Workers | Stream | requests/s | p50 ms | p95 ms | p99 ms | Failed |
|---:|---|---:|---:|---:|---:|---:|
| 50,000 | worker list | 712 | 10 | 20 | 29 | 0 |
| 50,000 | directory | 56 | 139 | 207 | 241 | 0 |
| 50,000 | workforce metrics | 140 | 53 | 94 | 122 | 0 |
| 50,000 | plan forecast | 28 | 280 | 413 | 474 | 0 |
| 50,000 | `POST /api/workforce-plans` | 129 | 14 | 27 | 39 | 0 |

Writes (validation, an insert, an audit row in the hash chain and an outbox event) keep a p95 of 27 ms while the reads run; no request
failed.

**Soak** (`LOAD_SOAK=300`, 10,000 workers, the mixed traffic for five minutes, a sample every 5 s): no request failed and every stream
met the bar (writes p95 16 ms, forecast 106 ms). The service's resident memory went from 23 MiB to 39 MiB, its highest at the last sample,
so five minutes does not tell a plateau from a slow climb. The
database's client connections went from 3 to 21 (the pool's 20 and the sampler's own) and stayed there: the pool fills and holds, and
nothing returns a connection late enough to exhaust it.

**An hour's soak** (`LOAD_SOAK=3600`, 10,000 workers, the same traffic, a sample every 30 s, 119 samples; WPM-T502, on `axa` 0.14):

| endpoint | connections | requests/s | p50 ms | p95 ms | p99 ms | non-2xx |
|---|---:|---:|---:|---:|---:|---:|
| worker list | 8 | 1,799 | 4.1 | 6.7 | 9.3 | 0 |
| directory | 8 | 245 | 31 | 40 | 65 | 0 |
| workforce metrics | 8 | 608 | 12 | 17 | 26 | 0 |
| plan forecast | 8 | 167 | 46 | 59 | 96 | 0 |
| `POST /api/workforce-plans` | 2 | 289 | 6.3 | 11 | 16 | 0 |

No request failed and every stream met the bar. Resident memory went from 23 MiB to a peak of 40 MiB and ended at 35 MiB: it rose,
then fell back, rather than climbing to the end, so an hour shows no leak at this load. The script keeps only the first, last and
peak samples, so when the peak came is not recorded. Connections again went to 21 and held. The forecast's p95 is 59 ms here and was 106 ms
in the five-minute soak; why was not looked into, and with one run of each the difference is not a trend.

**CI's smoke** (`load-smoke`: `LOAD_MIX` at 1,000 workers, 4 connections, 10 s, the **debug** build, `LOAD_BAR_MS=0`): five streams, no
failed request. It gates failures, never timings.

What it does **not** show: sign-in enforcement (a token check on every request); rate limits; more than one service instance; a
database on another host or a managed one; 200,000 workers for the ramp, the mix or the soak (the per-route survey at 200,000 is below);
a soak longer than an hour, or at 50,000; and a spread, since each figure is one run.

## Load test (WPM-R120, WPM-T196)

`scripts/load-test.sh [sizes...]` starts a throwaway Postgres 19 in Podman, applies the migrations, seeds
**one organization** at each size (workers, one skill each, approved leave for a third), starts the release
binary on it and drives the selected routes (the plan views on a plan with a demand line in every department) with [`oha`](https://github.com/hatoo/oha) for 10 seconds each at 8 connections.
It refuses to run if a service already answers the health check on port 5199. It removes only the container
it started (WPM-R335). `LOAD_SECONDS` and `LOAD_CONCURRENCY` tune the traffic. A supplied `LOAD_LOG` is relative
to the caller's directory unless absolute. The script replaces that log at the first service start.

Two passes, 2026-10-20, Apple M-series laptop (16 cores), Postgres in a container on the same machine,
`cargo build --release`, sign-in enforcement **off** and rate limits **off** (so this measures the service and the
database, not the token check or the 429s). Median latency in ms; **failed** is any request that did not get a `2xx`.

**First pass** (before WPM-T230): every view loaded the whole organization into memory.

| workers | `/api/workers?limit=50` | directory | capacity | failed |
|---:|---:|---:|---:|---:|
| 1,000 | 10 | 44 | 88 | 0 |
| 10,000 | 16 | 266 | 518 | 0 |
| 50,000 | 38 | 1,229 | 2,202 | **5, 19, 19** |

**Second pass** (after WPM-T230: the directory searches, orders and pages in SQL; the capacity view reads workers in
batches of 2,000 and adds up the supply; the plan views read only the planned departments' workers).
Requests/s, p50 ms, p99 ms, 10 s at 8 connections:

| workers | route | requests/s | p50 ms | p99 ms | failed |
|---:|---|---:|---:|---:|---:|
| 1,000 | `/api/workers?limit=50` | 477 | 11.7 | 94.9 | 0 |
| 1,000 | directory | 146 | 40.4 | 219.9 | 0 |
| 1,000 | capacity | 78 | 89.6 | 248.9 | 0 |
| 1,000 | plan forecast / cost | 127 / 172 | 61 / 46 | 106 / 62 | 0 |
| 10,000 | `/api/workers?limit=50` | 488 | 15.9 | 24.8 | 0 |
| 10,000 | directory | 115 | 68.5 | 117 | 0 |
| 10,000 | capacity | 19 | 437 | 480 | 0 |
| 10,000 | plan forecast / cost | 27 / 34 | 282 / 235 | 482 / 317 | 0 |
| 50,000 | `/api/workers?limit=50` | 201 | 39.3 | 60.2 | 0 |
| 50,000 | directory | 50 | 158.5 | 171 | 0 |
| 50,000 | capacity | 4 | 2,245 | 2,251 | 0 |
| 10,000 | CPD overview (one requirement) | 158 | 50.5 | 60.7 | 0 |
| 50,000 | CPD overview (one requirement) | 25 | 323 | 369 | 0 |
| 10,000 | workforce overview / metrics / insights (before) | 40 / 38 / 40 | 208 / 203 / 203 | 229 / 303 / 217 | 0 |
| 10,000 | workforce overview / metrics / insights (after) | 91 / 409 / 417 | 87 / 19 / 19 | 118 / 28 / 23 | 0 |
| 50,000 | workforce overview / metrics / insights (before) | 16 / 12 / 13 | 561 / 655 / 587 | 629 / 945 / 968 | **30 / 16 / 19** |
| 50,000 | workforce overview / metrics / insights (after) | 30 / 155 / 155 | 272 / 51 / 51 | 295 / 67 / 64 | 0 |
| 10,000 | key-person register / working time | 29 / 38 | 286 / 211 | 354 / 228 | 0 |
| 50,000 | key-person register / working time (before; no critical skill seeded, no time entries) | 7 / 10 | 1,292 / 965 | 1,396 / 1,098 | **6 / 5** |
| 10,000 | key-person register / working time (after; 2,000 holders, 200,000 time entries) | 67 / 31 | 119 / 259 | 139 / 304 | 0 |
| 50,000 | key-person register / working time (after; 10,000 holders, 1,000,000 time entries) | 16 / 9 | 516 / 916 | 561 / 1,021 | 0 / **3** |
| 50,000 | the same, one connection at a time | 15 / 8 | 65 / 117 | 77 / 152 | 0 |
| 50,000 | plan forecast / cost | refused (`422`, over 10,000) | | | |
| 50,000 | plan forecast / cost, ceiling raised to 100,000 | 7 / 8 | 1,227 / 1,057 | 1,277 / 1,071 | **7 of 64, 7 of 77** |

(The 1,000-worker rows are the first of each run and are noisy: an earlier run measured the directory at 285 requests/s,
27 ms.)

What it shows:

- **The workforce overview, metrics and insights** (the dashboard's numbers) counted by reading every worker into memory and failed requests at 50,000. They are now counted by the database (opening, closing, starters and leavers in one query; groups and spans as grouped queries): metrics and insights 655 ms to 51 ms, the overview 561 to 272 ms, no failures. Two new request tests pin the answers and pass against the old code as well as the new.
- **The key-person register and working time** read every worker and failed under load. The register now reads only the holders of a critical skill and working time sums the window's minutes in the database and reads only the flagged workers. The load test now seeds a critical skill (bar 5, a fifth of the workers hold it) and 20 time entries per worker, so the "after" rows do real work that the "before" row did not; on that heavier data one connection sees 65 and 117 ms. At 8 concurrent connections, sharing the laptop with the database, the register takes 516 ms and working time 916 ms and loses 3 requests to a connection-pool timeout: its aggregate scans every entry in the window.

- **The CPD overview** (added to the load test after the second pass, with the workers seeded but no CPD entries, so the entry side is not exercised at scale) counts in the database: 50,000 workers, one requirement, 323 ms and no failure. Before, it read every worker and every entry into memory.

- **The directory now costs the page, not the organization**: 1,229 ms and failures at 50,000 became 159 ms and none. The
  paged worker list also slows with size (11 → 16 → 39 ms) because it counts the scope on every page.
- **The capacity view no longer fails** at 50,000 (it reads in batches and holds only sums), but it is **still linear**: 2.2 s at 50,000
  (the same as before, 2.2 s, once the extra queries per batch were paid back). A later pass selected only the six columns it needs and counted
  available days by interval arithmetic (a test says it equals walking the days) and took it from 3.0 s. A single request spends about 25 ms per
  batch of 2,000 workers, mostly decoding rows and four round trips; the next step is SQL aggregates, which has not been done.
- **The plan views still read every worker of the planned departments**, and above 10,000 of them requests fail
  (`500 … Connection pool timed out`: each request holds the async runtime for about a second). That is why
  `WORKFORCE_PLANNING_MANAGEMENT_MAX_ORG_WORKERS` (default **10,000** when this was written; **200,000** since WPM-D95) still guards them and only them.
- The service does about 50,000 requests/s on a route that touches nothing (`/_ping` then, `/_health/live` since axa 0.11); the rest is database and work per request.

What it does **not** show: any other route; mixed traffic or writes; more than 8 connections; a database on another
host or a managed one; sign-in enforcement (a token check adds work to every request); a cold cache; a long run (10 seconds
per route, once, no repeat to give a spread). One run on one laptop is a sketch of the shape, not a capacity plan: repeat it on your hardware before
relying on any figure, and raise `WORKFORCE_PLANNING_MANAGEMENT_MAX_ORG_WORKERS` only after doing so. It is **not** a CI job, because shared runners are too noisy to compare.
Other whole-table reads exist (about fifty queries load a `workers` or related table with `.all()`); of those, the directory, the capacity view and the
plan forecast and cost views are bounded or paged, and the rest are not measured.

## What exists today

- Service (2026-10-11): 561 DB-free unit tests, 95 database-backed request tests
  (serial), the auth enforcement persona matrix and a Keycloak suite
  against a real Keycloak 26, run with `cargo test` and `cargo test -- --ignored`.
  See [workforce-planning-management-service-with-rust/README.md](workforce-planning-management-service-with-rust/README.md)
  and [spec/testing.md](spec/testing.md).
- Front-end: 145 vitest + 130 Playwright specs (+ 11 live), run with `pnpm test` /
  `pnpm exec playwright test`. The CEO dashboard is **fit-tested** (page scroll
  and per-tile clipping) at 1080 × 810 @2× and 2160 × 1620 @1× — a layout
  budget, not a speed benchmark.
- Rough timings seen while developing (not measurements): the full
  database-backed request suite runs in about 15–20 seconds serially; the
  Playwright suite in about 8 seconds.

These are correctness suites, not benchmarks — they prove behaviour,
not throughput or latency.

## If you add a benchmark

Add a rule's to the domain crate's `benches/rules.rs`, a request's to the service's `benches/requests.rs`, a match's to the
matcher's `benches/matching.rs`, at the same three sizes, with inputs made from an index; `cargo test -p workforce-planning-management-domain --bench rules`
(or `--bench requests`) must pass, as CI runs it. Assert the property you care about in a test where possible — a number nobody
compares is not a gate. Record the method and the measured results here, with the task id from [spec/tasks.md](spec/tasks.md) that
motivated it.

## Baseline at 200,000 workers (WPM-R142, WPM-D95)

The first run at the new supported size, before any change for it (8 connections, 8 s per route, one laptop; the bar is 2 s p95 with no failure):

| Route | p50 ms | p99 ms | Failed | Meets the bar |
|---|---:|---:|---:|---|
| worker list (50) | 84 | 122 | 0 | yes |
| directory | 377 | 418 | 0 | yes |
| capacity | no answer in 8 s | | all | **no** |
| plan forecast / cost | refused (`422`, over 10,000) | | 557 / 581 | **no** |
| CPD overview | 756 | 821 | 5 | **no** |
| workforce overview | 587 | 635 | 0 | yes |
| metrics / insights | 103 / 105 | 152 / 258 | 0 | yes |
| key-person register | 2,145 | 2,244 | 1 | **no** |
| working time | 925 | 1,993 | 61 | **no** |

Five routes fail the bar: capacity, plan forecast and cost, the CPD overview, the key-person register and working time. Several failures are connection-pool timeouts under 8 connections, not slow single requests.

### Correction, and capacity in the database (WPM-T239, first step)

**The load test ran the demo profile, which holds one database connection and waits 500 ms for it.** Any query over half a second made the
other seven connections fail with a pool timeout, so most "failed requests" above (working time, the CPD overview, the key-person register,
the worker list at 200,000) were that setting, not the code. A production deployment holds 20 (`config/production.yaml`); the script now
sets `DB_MAX_CONNECTIONS` (default 20) and `DB_CONNECT_TIMEOUT` (5 s). Slow routes are still slow; the failures were not real.

Capacity now sums supply in the database (one query per pool; the rule's definitions, in SQL). With 20 connections, at 200,000 workers:

| Route | p50 ms | p99 ms | Failed | Meets the bar (2 s p95, none failed) |
|---|---:|---:|---:|---|
| worker list / directory | 24 / 127 | 53 / 271 | 0 | yes |
| capacity | 1,279 | 1,494 | 0 | yes (was no answer in 8 s) |
| CPD overview | 170 | 261 | 0 | yes |
| workforce overview / metrics / insights | 198 / 33 / 32 | 281 / 74 / 61 | 0 | yes |
| key-person register | 535 | 859 | 0 | yes |
| working time | 1,433 | 3,041 | 0 | **no** (p99 over 3 s) |
| plan forecast / cost | refused (`422`) | | all | **no** |

Two routes remain: working time, and the plan forecast and cost (still refused over 10,000 workers).

### The plan forecast and cost in the database (WPM-T239, second step)

The two views counted every employed worker of the planned departments in memory. They now read groups: employed people grouped by
department, type, FTE and engagement end (a few hundred rows), the declared skill levels as counts, the few people named by an open plan to
convert, and the salaries of one currency; the answers are the same (`plan_views_count_every_kind_of_person_once`, **mutation-checked**).
The ceiling `WORKFORCE_PLANNING_MANAGEMENT_MAX_ORG_WORKERS` defaults to 200,000. The load test's Postgres now gets 512 MB of shared memory: with the container's
default 64 MB, parallel queries failed with "could not resize shared memory segment", which a deployer's database should also have room for.

At 200,000 workers, 8 connections, 20 database connections:

| Route | p50 ms | p99 ms | Failed | Meets the bar |
|---|---:|---:|---:|---|
| plan forecast / cost | 243 / 134 | 458 / 279 | 0 | yes (were refused) |
| capacity | 1,352 | 1,751 | 0 | yes |
| key-person register | 576 | 901 | 0 | yes |
| working time | 1,917 | 3,904 | 0 | **no**; one request at a time takes 515 ms |

One route is left: working time. Its sum reads every time entry of the 17-week window (4,000,000 rows here, at 20 per worker; a
worker who records daily has about 85), so it is bound by the database's CPU, and a seven-times-heavier ledger would be worse. It needs a
rollup (a weekly total per worker kept as entries change), not a faster query.

### Working time from a weekly rollup (WPM-T240, last step)

`time_entry_weeks` holds the recorded minutes per worker per calendar week, kept by a trigger; the view finds who can be over from a partial
index on heavy weeks (2,720 minutes or more, the least a total over the ceiling must contain), sums those workers' weeks, and confirms over the exact
window. The load test now records weekdays only (a 40-hour week is 2,400 minutes, 20 entries per worker, 1% of workers heavy) and prints p95.

At 200,000 workers, 8 connections, 20 database connections, 4,000,000 time entries:

| Route | p50 ms | p95 ms | p99 ms | Failed | Meets the bar |
|---|---:|---:|---:|---:|---|
| worker list / directory | 21 / 108 | 32 / 193 | 47 / 216 | 0 | yes |
| capacity | 1,116 | 1,248 | 1,277 | 0 | yes |
| plan forecast / cost | 200 / 108 | 281 / 151 | 329 / 182 | 0 | yes |
| CPD overview | 160 | 199 | 225 | 0 | yes |
| workforce overview / metrics / insights | 185 / 32 / 33 | 235 / 50 / 55 | 275 / 67 / 70 | 0 | yes |
| key-person register | 522 | 679 | 720 | 0 | yes |
| working time | 458 | 802 | 862 | 0 | yes (was 1,917 / 3,904 p99) |

**Every measured route meets the bar.** The worst case for working time is a ledger where every worker has a week of 45 hours or more, so the
index prunes nothing: the same run with a record of 8 hours on seven calendar days a week for everyone gave p50 2,094 ms and p99 2,706 ms (a miss), and without the index
1,032 and 2,071 ms. That is not a normal workforce, but it is the limit of the claim.

### Every other view (WPM-T243)

A survey of the 107 `GET` routes without an id at 200,000 workers (`LOAD_SURVEY`) found four routes that **failed**: they passed every worker id
to one `IN (…)` list, over the database's limit of 65,535 parameters (skill gaps, training demand, contingent, programmes). Two returned 22 MB
(mentorship overview) and 36 MB (org chart). Before the fix, at 8 connections: p95 between 2.0 and 5.0 s for eleven routes.

After (8 connections, 20 database connections, 8 seconds each):

| Route | p50 ms | p95 ms | p99 ms | Failed |
|---|---:|---:|---:|---:|
| org chart (5,000 people drawn) | 32 | 52 | 63 | 0 |
| mentorship overview | 27 | 45 | 61 | 0 |
| skills matrix | 105 | 163 | 189 | 0 |
| training analytics | 1 | 1 | 2 | 0 |
| capability / capability analysis | 117 / 192 | 165 / 240 | 201 / 275 | 0 |
| skill gaps / training demand | 57 / 51 | 73 / 68 | 108 / 91 | 0 |
| contingent / programmes | 68 / 3 | 107 / 3 | 147 / 5 | 0 |
| ergonomic issues | 1 | 1 | 2 | 0 |
| retention report (before: p50 487 and 1,728 ms in two runs) | 53 | 60 | 78 | 0 |

The standard set, run again: worker list 22 ms, directory 108, capacity 1,204 (p95 1,389, the slowest), plan forecast 204, cost 111, CPD overview 164,
workforce overview 188, metrics 34, insights 43, key-person register 612 (p95 722), working time 740 (p95 964). **All 24 measured routes meet the
bar.**

### Routes that take an id (WPM-T244)

60 `GET` routes under `/api/workers/{pid}` and `/api/workforce-plans/{pid}` were timed once at 200,000 workers. Four read every worker to answer for a few: upline, downline, reports and dotted-line (0.54 to 0.60 s each). They now read only the chain they need; under 8 connections: upline p95 1.4 ms, downline 2.5, reports 2.5, dotted-line 2.5, no failed request. The seed has no reporting hierarchy, so the chain walks were short; the downline and reports lists are capped (`limit`, default 5,000) with the totals of everyone.


### The paged lists (WPM-T254, 2026-11-17)

`LOAD_LISTS=1 LOAD_PATHS=<file> scripts/load-test.sh 200000` seeds, beside the 200,000 workers, a requisition and an open leaver
movement for one worker in ten (20,000 of each), and times the lists, 8 seconds each at 8 connections, 20 database connections,
the release build, one Apple M-series laptop (16 cores) with Postgres 18 in a container on it:

| Route (first page of 500) | requests/s | p50 ms | p95 ms | p99 ms | Failed |
|---|---:|---:|---:|---:|---:|
| requisitions (counted and cut in SQL) | 1,948 | 3.8 | 6.3 | 8.6 | 0 |
| movements (cut after the scope filter) | 43 | 172 | 348 | 564 | 0 |
| worker list (for comparison) | 1,145 | 5.8 | 13.7 | 26.8 | 0 |

Both meet the bar. Movements is 45 times slower than requisitions because it reads all 20,000 open movements and their progress
before it cuts the page; it is the one to watch as the open movements grow. **Not measured:** the same lists before the paging
(WPM-T254 part 2 landed on 2026-10-23, and the old code was not rebuilt to time it), so there is no before-and-after. The response
bodies were not inspected; only the status (every one a `2xx`). One run, no spread.

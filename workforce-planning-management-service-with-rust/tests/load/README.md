# Load scenarios for a disposable WPM service

Use synthetic data only. The default scenario changes records. All workers run
locally in one process. The generator sends no credentials.

## Run the CI smoke test

From the repository root, with Rust 1.99 or later, Podman, curl, Python 3, and
`oha` installed, run the following commands.

```sh
svc="$PWD/workforce-planning-management-service-with-rust"
cargo build --locked --manifest-path "$svc/Cargo.toml" --bin workforce-planning-management
cargo build --locked --manifest-path "$svc/tests/load/Cargo.toml"
LOAD_BIN="$svc/target/debug/workforce-planning-management" \
LOAD_SCENARIOS_BIN="$svc/tests/load/target/debug/wpm-load-tests" \
LOAD_MIX=1 LOAD_CHECK=1 LOAD_BAR_MS=0 LOAD_SECONDS=10 LOAD_CONCURRENCY=4 \
scripts/load-test.sh 1000
```

[The shell script](../../../scripts/load-test.sh) starts a temporary PostgreSQL
19 container and a demo service on loopback (ports 55460 and 5199). It seeds
1,000 workers and turns off sign-in enforcement and rate limits. It first runs
the timed `oha` streams. Then [the scenario check](../../../scripts/check-load-scenarios.sh)
runs one write-heavy cycle and one mixed cycle on the final seed. It checks the
request counts and the database after each cycle. A failed request, unfinished
cycle, or missing change fails this check. The script removes the temporary
container on exit.

Only the shell script's timed streams inform [the recorded load
measurements](../../../BENCHMARKS.md). CI checks correctness without a latency
threshold. See [WPM-D195](../../../spec/production-readiness.md).

## Choose a scenario

Run `target/debug/wpm-load-tests run --help` from this directory after building.
For a separate disposable demo already listening on port 1241, a short read
check is available without setting up a write fixture.

```sh
target/debug/wpm-load-tests --json run --base-url http://127.0.0.1:1241 \
  --scenario read-heavy --rate 2 --workers 1 --duration 5 \
  --warmup 0 --rampup 0 --rampdown 0
```

| Value of `run --scenario` | Requests in one cycle |
| --- | --- |
| `mixed` (default) | Four reads before each write, totalling 20 reads and five writes |
| `write-heavy` | Record one minute of work, request unpaid leave, update the worker's location, create a shift, and post an announcement |
| `read-heavy` | Read workers, skills, shifts, leave requests, and liveness |
| `api-heavy` | Read workforce intelligence metrics, overview, insights, and working time |
| `stress` | Read a larger worker page and the seeded organization's chart |
| `auth-heavy` | Read workers anonymously on a **separate service with sign-in required** and expect exactly 401 |
| `custom` | Legacy alias for `mixed` |

Before timing writes, the generator reads the active synthetic worker W1 from
the shell seed and fetches that worker's existing leave. It uses the returned
worker ID and starts booking on 1 January 2030 or after the latest leave,
whichever comes later. Workers share one sequence across phases. Use one
generator per seed. A setup error ends the run.

## Read the results

- `run` defaults to four workers sharing 100 request starts per second. The
  number of workers limits requests in flight. A busy service can fall behind
  the schedule. Compare planned starts, actual starts, and achieved rate.
- Warm-up runs at half rate for 10 seconds. Over the next 20 seconds
  (`--rampup`), the rate increases linearly from half to full. The main phase
  lasts 60 seconds at full rate. Ramp-down runs at half rate for 10 seconds.
  Zero skips a preparatory or final phase.
- Each phase ends at its deadline or when every worker reaches its
  `--max-requests` cap (10,000 per worker per phase by default). Requests
  still in flight at the deadline count as unfinished and have no latency.
- Except for `auth-heavy`, success requires a 2xx response. Redirects are
  counted as failures. A timeout or connection failure has no response status.
  Inspect the summary even when the command exits successfully.
- Latency measures time to response headers. Percentiles use nearest rank over
  the completed samples, including failures. A missing measurement is shown
  as `Not measured` or JSON `null`. Samples stay in memory until the summary.
- Place `--json` before the command for one JSON object per run or step on
  standard output. Logs go to standard error. Check `total_success`,
  `total_errors`, and `total_unfinished` together.

The other commands all use the mixed scenario. `distributed` is the legacy name
for a steady run with local workers. `endurance` and `soak` run at a steady rate.
`spike` alternates base, spike, and recovery periods. The `stress` command
increases the rate in steps and continues after warning when more than 10% of
completed requests in a step fail. It differs from `run --scenario stress`,
which selects larger reads.

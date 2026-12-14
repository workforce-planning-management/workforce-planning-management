# WPM Load Testing Suite

This directory contains the **distributed load testing** infrastructure for Workforce Planning Management.

## Overview

The load testing suite provides comprehensive testing capabilities:

1. **Distributed Load Testing** - Run tests across multiple machines/workers
2. **Long-Running Tests** - Endurance and soak tests that run for hours/days
3. **Multiple Test Types**:
   - **Load Tests** - Steady load at target RPS
   - **Stress Tests** - Increasing load until failure
   - **Spike Tests** - Sudden load spikes
   - **Soak Tests** - Sustained load over extended periods
   - **Endurance Tests** - Long-running steady load

## Quick Start

### Prerequisites

- Rust 1.98+ (stable)
- PostgreSQL 19 (for test database)
- WPM service running

### Run a Basic Load Test

```bash
cd workforce-planning-management-service-with-rust
cargo run --release --manifest-path tests/load/Cargo.toml -- --help
```

### Examples

```bash
# Quick load test (60 seconds, 100 RPS, 4 workers)
cargo run --release --manifest-path tests/load/Cargo.toml -- run -d 60 -r 100

# Distributed test (4 workers, 300 seconds, 500 RPS)
cargo run --release --manifest-path tests/load/Cargo.toml -- distributed -w 4 -d 300 -r 500

# Endurance test (8 hours at 50 RPS)
cargo run --release --manifest-path tests/load/Cargo.toml -- endurance -d 28800 -r 50

# Stress test (100 to 5000 RPS in increments of 100)
cargo run --release --manifest-path tests/load/Cargo.toml -- stress -s 100 -m 5000 -i 100

# Spike test (base 100 RPS, spike to 2000 RPS, 5 spikes)
cargo run --release --manifest-path tests/load/Cargo.toml -- spike -b 100 -s 2000 -k 5

# Soak test (24 hours at 100 RPS)
cargo run --release --manifest-path tests/load/Cargo.toml -- soak -d 86400 -r 100
```

## Test Scenarios

The suite supports multiple test scenarios:

| Scenario | Description | Use Case |
|----------|-------------|----------|
| `mixed` | Mixed read/write/auth requests | General performance testing |
| `read-heavy` | Mostly GET requests | Read performance testing |
| `write-heavy` | Mostly POST/PUT requests | Write performance testing |
| `auth-heavy` | Authentication-focused | Auth performance testing |
| `api-heavy` | API endpoint focused | API performance testing |
| `stress` | Heavy requests | Stress testing |

### Specify Scenario

```bash
# Use read-heavy scenario
cargo run --release --manifest-path tests/load/Cargo.toml -- run -s read-heavy

# Use write-heavy scenario
cargo run --release --manifest-path tests/load/Cargo.toml -- run -s write-heavy
```

## Configuration

Every setting is a command-line flag; `--help` on each subcommand lists them. This version reads no environment
variables. A rate of 0, a worker count of 0 and an unknown scenario name are refused, not replaced by a default.

## What the figures mean

- **Rate** (`-r`) is request starts per second for the whole test, shared by all workers. Request number *k* of a
  phase is due at *k* ÷ rate seconds after the phase starts. Warm-up and ramp-down run at exactly half the rate (1
  per second becomes 1 every 2 seconds). `--rampup` is a period at the full rate before the main phase, reported
  apart from it; it is not a gradual ramp.
- **Workers** (`-w`) is the most requests in flight at once. When all workers are busy the schedule falls behind,
  and the next free worker starts at once until it has caught up. Each phase reports the starts planned, the starts
  made and the achieved rate, so a service too slow for the rate shows.
- **A phase lasts its whole window** and ends at its deadline. A request still in flight then is dropped and counted
  as *unfinished*; it is in no other count and has no latency. A phase ends early only when every worker reached
  `--max-requests`.
- **Success** means the response had a status the request expects: any 2xx, except for requests that carry the
  false bearer token (`api/auth/…`), which expect exactly 401. Any other status is an error (*unexpected status*);
  a refused, reset or timed-out request is an error with no status (*no response*).
- **Latency** is the time to the response's status and headers, for every completed request, failed ones included.
  Percentiles are **nearest-rank**: with the samples sorted, the p-th percentile is the sample at position
  ⌈p ÷ 100 × n⌉. It is always a recorded sample, so min ≤ P50 ≤ P95 ≤ P99 ≤ max. One 16-byte sample is kept for
  each completed request until the summary is printed (about 138 MB for 24 hours at 100 per second).
- **Not measured** (text) or `null` (JSON) means there is nothing to report, for example a percentile of a phase in
  which no request completed. It is never shown as 0.
- **Stress** runs one step for each rate and warns at a step where more than 10% of completed requests failed. It
  does not stop at the first such step.

The scenarios send no valid credentials and some send placeholder bodies and paths (`api/workers/{pid}`), so
against a service that requires sign-in most requests will be reported as errors. That is the true result of those
requests; the scenarios need real credentials and payloads before their figures say anything about capacity.

## Output

### Console Output

The figures below show the layout only; they are not measurements.

```
================================================================================
LOAD TEST SUMMARY
================================================================================

Total Duration: 14.00s
Total Requests: 950
Total Success: 941
Total Errors: 9
Total Unfinished: 1
Success Rate: 99.05%

--------------------------------------------------------------------------------
PHASE METRICS
--------------------------------------------------------------------------------

Phase: warmup
  Duration: 4.00s
  Starts: 200 of 200 planned (50.00 requests per second achieved)
  Requests: 200
  Success: 198 (99.00%)
  Errors: 2 (2 unexpected status, 0 no response)
  Unfinished at the deadline: 0
  Avg Latency: 15.23ms
  Min Latency: 3.10ms
  P50 Latency: 14.56ms
  P95 Latency: 25.89ms
  P99 Latency: 45.12ms
  Max Latency: 61.40ms
  Status Codes:
    200: 198
    500: 2
  Endpoints with errors:
    api/shifts: 2 of 31

Phase: main
  ...
```

### JSON Output

With `--json` (before the subcommand) the summary is printed as one JSON object on standard output, in place of the
text summary. Logs go to standard error, so standard output can be redirected to a file. `stress` and `spike` print
one object for each step.

```bash
cargo run --release --manifest-path tests/load/Cargo.toml -- --json run > load-test-results.json
```

```json
{
  "total_duration_secs": 14.0,
  "total_requests": 950,
  "total_success": 941,
  "total_errors": 9,
  "total_unfinished": 1,
  "success_rate": 99.05,
  "phase_order": ["warmup", "main"],
  "phases": {
    "warmup": {
      "total_requests": 200,
      "success_count": 198,
      "error_count": 2,
      "unexpected_status_count": 2,
      "no_response_count": 0,
      "unfinished_count": 0,
      "success_rate": 99.0,
      "planned_starts": 200,
      "started": 200,
      "duration_secs": 4.0,
      "achieved_rps": 50.0,
      "min_latency_ms": 3.1,
      "max_latency_ms": 61.4,
      "avg_latency_ms": 15.23,
      "p50_latency_ms": 14.56,
      "p95_latency_ms": 25.89,
      "p99_latency_ms": 45.12,
      "status_codes": { "200": 198, "500": 2 },
      "endpoints": { "api/shifts": { "count": 31, "success": 29, "errors": 2 } }
    }
  }
}
```

## Distributed Testing

For true distributed testing across multiple machines:

### Option 1: Using k6 (Recommended for Production)

Install k6:
```bash
# macOS
brew install k6

# Linux
sudo apt install k6

# Windows (chocolatey)
choco install k6
```

Write a k6 script (this repository does not ship one) and run it:
```bash
k6 run -e BASE_URL=http://localhost:1241 your-load-test.js
```

### Option 2: Local workers

The `distributed` subcommand runs its workers in this one process. It does not coordinate workers on other
machines; there is no worker mode in this version.

## Long-Running Tests

### Endurance Tests

Test the system's ability to sustain load over extended periods:

```bash
# 8 hour endurance test at 50 RPS
cargo run --release --manifest-path tests/load/Cargo.toml -- endurance -d 28800 -r 50

# 24 hour endurance test at 100 RPS
cargo run --release --manifest-path tests/load/Cargo.toml -- endurance -d 86400 -r 100
```

### Soak Tests

Test for memory leaks and resource exhaustion:

```bash
# 24 hour soak test with memory checking
cargo run --release --manifest-path tests/load/Cargo.toml -- soak -d 86400 -r 100 --check-memory
```

## Test Results Interpretation

### Key Metrics

| Metric | Target | Interpretation |
|--------|--------|----------------|
| Success Rate | > 99.9% | Percentage of successful requests |
| P50 Latency | < 100ms | Median response time |
| P95 Latency | < 500ms | 95th percentile response time |
| P99 Latency | < 1000ms | 99th percentile response time |
| Error Rate | < 0.1% | Percentage of failed requests |

### Common Issues

1. **High P99 Latency** - Some requests are taking too long
2. **Low Success Rate** - System is returning errors
3. **Increasing Latency** - System is degrading under load
4. **Memory Growth** - Potential memory leak
5. **Connection Errors** - Database/connection pool issues

## Integration with CI/CD

Add load tests to your CI pipeline:

```yaml
# .github/workflows/load-test.yml
name: Load Test

on:
  push:
    branches: [main]
  pull_request:
    branches: [main]

jobs:
  load-test:
    runs-on: ubuntu-latest
    services:
      postgres:
        image: postgres:19
        env:
          POSTGRES_PASSWORD: postgres
        ports:
          - 5432:5432
    steps:
      - uses: actions/checkout@v4
      - uses: actions-rs/toolchain@v1
        with:
          profile: minimal
          toolchain: stable
      - run: cargo build --release --manifest-path tests/load/Cargo.toml
      - run: |
          cargo run --release --manifest-path tests/load/Cargo.toml -- \
            --json run -d 60 -r 100 -w 4 > load-test-results.json
      - uses: actions/upload-artifact@v4
        with:
          name: load-test-results
          path: load-test-results.json
```

## Best Practices

1. **Start Small** - Begin with low RPS and increase gradually
2. **Monitor Resources** - Watch CPU, memory, disk, and network usage
3. **Test in Staging** - Don't run load tests against production
4. **Use Realistic Data** - Test with realistic dataset sizes
5. **Test Regularly** - Run load tests after major changes
6. **Document Results** - Track performance over time
7. **Set Baselines** - Know your expected performance

## Troubleshooting

### Common Problems

1. **Connection Refused** - Service not running or wrong URL
   - Check the `--base-url` flag
   - Verify service is running: `curl http://localhost:1241/_health/live`

2. **High Error Rate** - Service returning errors
   - Check service logs
   - Verify database is running
   - Check connection pool settings

3. **Timeout Errors** - Requests timing out
   - The request timeout is fixed at 30 seconds in this version
   - Check for slow queries
   - Verify database performance

4. **Low RPS** - Starts made are below starts planned
   - Raise the worker count (`-w`): it caps the requests in flight
   - Verify system resources
   - Check for bottlenecks

### Debug Mode

```bash
# Enable verbose logging
cargo run --release --manifest-path tests/load/Cargo.toml -- --verbose run
```

## Performance Targets

Based on WPM's design goals:

| Scenario | Target RPS | Target P95 | Target P99 |
|----------|-----------|------------|------------|
| Small (1k workers) | 100+ | < 100ms | < 500ms |
| Medium (10k workers) | 500+ | < 200ms | < 1000ms |
| Large (50k workers) | 1000+ | < 500ms | < 2000ms |

## Contributing

1. Add new test scenarios in `src/scenarios.rs`
2. Add new metrics in `src/metrics.rs`
3. Update documentation in `README.md`
4. Test with different configurations

## License

BSD 3-Clause License (same as WPM project)

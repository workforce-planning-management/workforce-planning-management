#!/usr/bin/env bash
# WPM-R120, WPM-T749. Sourced by load-test.sh, which supplies psql for its
# own throwaway database. Only run after the timed streams on a fresh seed.
check_load_scenarios() {
  local tool=$1 base=$2 scenario count summary stored round=0
  for scenario in write-heavy mixed; do
    round=$((round + 1))
    count=5
    if [ "$scenario" = mixed ]; then count=25; fi
    # One worker, one complete cycle. Allow time to finish even on a busy runner.
    summary=$("$tool" --json run --base-url "$base" --scenario "$scenario" \
      --warmup 0 --rampup 0 --rampdown 0 --duration 30 --workers 1 --rate 5 --max-requests "$count") || return 1
    printf '%s\n' "$summary" | python3 -I -c '
import json, sys
report = json.load(sys.stdin)
expected = int(sys.argv[1])
phase = report["phases"]["main"]
if (report["total_success"], report["total_errors"], report["total_unfinished"]) != (expected, 0, 0):
    sys.exit(f"load scenario failed or incomplete: {phase}")
for label in ("POST time-entries", "POST leave-requests", "PUT worker", "POST shifts", "POST announcements"):
    if phase["endpoints"].get(label, {}).get("success") != 1:
        sys.exit(f"missing or repeated write: {label}")
if expected == 25:
    for path in ("api/workers?limit=10", "api/skills", "api/shifts", "api/leave-requests", "_health/live"):
        if phase["endpoints"].get(path, {}).get("success") != 4:
            sys.exit(f"mixed scenario did not read {path} four times")
' "$count" || return 1
    # Check the rows independently of the response and the generator. The second
    # cycle must update W1 again and book a different day of leave.
    stored=$(psql -Atq -v round="$round" <<'SQL'
WITH fixture AS (
  SELECT pid, location FROM workers WHERE worker_number='W1'
    AND organization_ref='organization:00000000-0000-4000-8000-0000000000aa'
), expected AS (SELECT DATE '2029-12-31' + :round AS day)
SELECT
  (SELECT count(*) FROM time_entries t JOIN fixture f ON t.worker_pid=f.pid
     WHERE t.notes='load fixture' AND t.kind='regular' AND t.minutes=1 AND t.status='recorded'),
  (SELECT count(*) FROM leave_requests l JOIN fixture f ON l.worker_pid=f.pid
     WHERE l.kind='unpaid' AND l.start_on=day AND l.end_on=day AND l.status='requested'),
  (SELECT count(*) FROM fixture WHERE location='Load ' || to_char(day,'YYYY-MM-DD')),
  (SELECT count(*) FROM shifts WHERE department='load-fixture'
     AND starts_at=(day + TIME '08:00') AT TIME ZONE 'UTC' AND ends_at=(day + TIME '16:00') AT TIME ZONE 'UTC'),
  (SELECT count(*) FROM announcements WHERE title='Load fixture'
     AND organization_ref='organization:00000000-0000-4000-8000-0000000000aa'
     AND body='Synthetic update ' || to_char(day,'YYYY-MM-DD'))
FROM expected;
SQL
    ) || return 1
    if [ "$stored" != "$round|1|1|1|1" ]; then
      echo "$scenario: unexpected stored time, leave, worker, shift and announcement counts: $stored" >&2
      return 1
    fi
    echo "$scenario: $count requests completed and all five writes verified" >&2
  done
}

-- WPM-T702: leave approved before its entitlement was granted was never counted, and cancelling it could then take `used_days` below
-- nothing. Raise each balance to the approved days it holds. Never lowered: a figure brought in from elsewhere may have no requests.
UPDATE leave_entitlements AS e
   SET used_days = a.days
  FROM (SELECT worker_pid, kind, EXTRACT(YEAR FROM start_on)::int AS year, SUM(days)::int AS days
          FROM leave_requests
         WHERE status = 'approved' AND deleted_at IS NULL
         GROUP BY 1, 2, 3) AS a
 WHERE a.worker_pid = e.worker_pid AND a.kind = e.kind AND a.year = e.year
   AND e.deleted_at IS NULL AND e.used_days < a.days;

UPDATE leave_entitlements SET used_days = 0 WHERE used_days < 0;

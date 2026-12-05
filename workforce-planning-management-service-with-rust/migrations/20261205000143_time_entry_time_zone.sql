-- Migration: the **time zone of a time entry** (WPM-R315, WPM-D255, WPM-T729): the IANA name `worked_on` is a date in, as the
-- recorder gave it. One organization may be in several zones, so it belongs to the entry, not the organization. `NULL` is
-- unknown (every row stored before this), never a guess of UTC.

ALTER TABLE time_entries ADD COLUMN IF NOT EXISTS time_zone VARCHAR(64);

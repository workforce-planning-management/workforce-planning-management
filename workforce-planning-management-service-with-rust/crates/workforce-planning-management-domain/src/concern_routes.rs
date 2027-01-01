//! **Where to raise a concern: directory of routes and floored quarterly counts** (WPM-R298, WPM-D232, WPM-T658),
//! DB-free and clock-free.
//!
//! **WPM holds no concerns** (WPM-D232). No concern record, no worker link, no retaliation detection,
//! and no psychological safety score exists anywhere in this module or schema. WPM holds only:
//! 1. a directory of routes (what each is for, confidentiality, who receives it, expected reply in business days);
//! 2. quarterly counts entered by the route's owner (`received`, `answered_in_time`, `led_to_change`),
//!    subject to the small-group floor ([`crate::suppression::visible`]) and `unknown` where nothing was entered.

use serde::Serialize;

use crate::suppression;

/// Closed list of confidentiality guarantees for a concern route (WPM-R298).
pub const CONFIDENTIALITY_KINDS: &[&str] = &["confidential", "anonymous", "named"];

/// Maximum length for short labels (`name`, `received_by`).
pub const MAX_LABEL: usize = 120;
/// Maximum length for `contact_channel`.
pub const MAX_CHANNEL: usize = 300;
/// Maximum length for `purpose`.
pub const MAX_PURPOSE: usize = 500;
/// Maximum expected reply window in business days.
pub const MAX_REPLY_BUSINESS_DAYS: i32 = 365;

/// Validation inputs for a concern route directory entry (WPM-R298).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteInput<'a> {
    /// Route name (e.g. "Freedom to Speak Up Guardian").
    pub name: &'a str,
    /// What this route is for.
    pub purpose: &'a str,
    /// One of [`CONFIDENTIALITY_KINDS`]: `confidential`, `anonymous`, or `named`.
    pub confidentiality: &'a str,
    /// Role or independent body that receives the concern (never a concern record).
    pub received_by: &'a str,
    /// Expected reply time in business days (`1..=365`).
    pub expected_reply_business_days: i32,
    /// How to reach the route (URL, phone, or instructions).
    pub contact_channel: &'a str,
}

/// Validate a concern route directory entry (WPM-R298).
///
/// # Errors
///
/// Every validation problem found.
pub fn check_route(input: &RouteInput<'_>) -> Result<(), Vec<String>> {
    let mut out = Vec::new();
    if !(1..=MAX_LABEL).contains(&input.name.trim().chars().count()) {
        out.push(format!("name must be 1 to {MAX_LABEL} characters"));
    }
    if !(1..=MAX_PURPOSE).contains(&input.purpose.trim().chars().count()) {
        out.push(format!("purpose must be 1 to {MAX_PURPOSE} characters"));
    }
    if !CONFIDENTIALITY_KINDS.contains(&input.confidentiality) {
        out.push(format!(
            "confidentiality must be one of {}",
            CONFIDENTIALITY_KINDS.join(", ")
        ));
    }
    if !(1..=MAX_LABEL).contains(&input.received_by.trim().chars().count()) {
        out.push(format!("received_by must be 1 to {MAX_LABEL} characters"));
    }
    if !(1_i32..=MAX_REPLY_BUSINESS_DAYS).contains(&input.expected_reply_business_days) {
        out.push(format!(
            "expected_reply_business_days must be 1 to {MAX_REPLY_BUSINESS_DAYS}"
        ));
    }
    if !(1..=MAX_CHANNEL).contains(&input.contact_channel.trim().chars().count()) {
        out.push(format!(
            "contact_channel must be 1 to {MAX_CHANNEL} characters"
        ));
    }
    if out.is_empty() { Ok(()) } else { Err(out) }
}

/// Validate a calendar quarter label of the form `YYYY-Q1` to `YYYY-Q4` (WPM-R298).
///
/// # Errors
///
/// A message when the format is invalid.
pub fn check_quarter(quarter: &str) -> Result<(), String> {
    let bytes = quarter.as_bytes();
    let valid = bytes.len() == 7
        && bytes.first().is_some_and(u8::is_ascii_digit)
        && bytes.get(1).is_some_and(u8::is_ascii_digit)
        && bytes.get(2).is_some_and(u8::is_ascii_digit)
        && bytes.get(3).is_some_and(u8::is_ascii_digit)
        && bytes.get(4) == Some(&b'-')
        && bytes.get(5) == Some(&b'Q')
        && matches!(bytes.get(6), Some(b'1'..=b'4'));
    if valid {
        Ok(())
    } else {
        Err("quarter must have the form YYYY-Q1 to YYYY-Q4".to_string())
    }
}

/// Quarterly counts entered by a route's owner (WPM-R298).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuarterlyCounts {
    /// Concerns received in the quarter.
    pub received: i32,
    /// Concerns answered within the expected reply window.
    pub answered_in_time: i32,
    /// Concerns that led to a recorded change.
    pub led_to_change: i32,
}

/// Validate quarterly counts entered by a route's owner (WPM-R298).
///
/// # Errors
///
/// Every validation problem found.
pub fn check_counts(quarter: &str, counts: QuarterlyCounts) -> Result<(), Vec<String>> {
    let mut out = Vec::new();
    if let Err(e) = check_quarter(quarter) {
        out.push(e);
    }
    if counts.received < 0_i32 {
        out.push("received cannot be negative".to_string());
    }
    if counts.answered_in_time < 0_i32 || counts.answered_in_time > counts.received {
        out.push("answered_in_time must be between 0 and received".to_string());
    }
    if counts.led_to_change < 0_i32 || counts.led_to_change > counts.received {
        out.push("led_to_change must be between 0 and received".to_string());
    }
    if out.is_empty() { Ok(()) } else { Err(out) }
}

/// Published quarterly counts for a route, after small-group suppression and unknown handling (WPM-R298).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum PublishedCounts {
    /// Nothing was entered by the route's owner for this quarter (never zero).
    Unknown,
    /// Received count is non-zero and below the small-group floor, so all counts are withheld.
    Withheld {
        /// The suppression floor applied.
        floor: usize,
    },
    /// Received count is zero or at least `floor`; a sub-count is `None` (withheld) when it, or the rest of the received count, is a
    /// non-zero group below `floor`.
    Shown {
        /// Total received.
        received: i32,
        /// Answered in time (`None` when withheld).
        answered_in_time: Option<i32>,
        /// Led to a change (`None` when withheld).
        led_to_change: Option<i32>,
    },
}

/// A part of the received count is shown only when both it and what it leaves over may be shown: the total is published, so the
/// rest follows from the part.
fn filter_cell(value: i32, received: i32, floor: usize) -> Option<i32> {
    let n = usize::try_from(value).ok()?;
    let rest = usize::try_from(received.checked_sub(value)?).ok()?;
    (suppression::visible(n, floor) && suppression::visible(rest, floor)).then_some(value)
}

/// Apply the small-group floor and unknown rule to a route's quarterly counts (WPM-R298, WPM-D232).
#[must_use]
pub fn publish_counts(entered: Option<QuarterlyCounts>, floor: usize) -> PublishedCounts {
    let Some(counts) = entered else {
        return PublishedCounts::Unknown;
    };
    let Ok(received_u) = usize::try_from(counts.received) else {
        return PublishedCounts::Unknown;
    };
    if !suppression::visible(received_u, floor) {
        return PublishedCounts::Withheld { floor };
    }
    PublishedCounts::Shown {
        received: counts.received,
        answered_in_time: filter_cell(counts.answered_in_time, counts.received, floor),
        led_to_change: filter_cell(counts.led_to_change, counts.received, floor),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_route_fields_and_quarters() {
        // WPM-R298: directory entry fields and quarterly label format.
        let valid = RouteInput {
            name: "Freedom to Speak Up Guardian",
            purpose: "Independent, confidential route for raising workplace or safety concerns",
            confidentiality: "confidential",
            received_by: "Freedom to Speak Up Guardian",
            expected_reply_business_days: 5,
            contact_channel: "https://speakup.example.org/raise",
        };
        assert!(check_route(&valid).is_ok());

        let mut bad = valid.clone();
        bad.confidentiality = "secret";
        bad.expected_reply_business_days = 0;
        assert_eq!(check_route(&bad).unwrap_err().len(), 2);

        assert!(check_quarter("2026-Q1").is_ok());
        assert!(check_quarter("2026-Q4").is_ok());
        for q in ["2026-Q0", "2026-Q5", "26-Q1", "2026Q1", ""] {
            assert!(check_quarter(q).is_err(), "{q}");
        }
    }

    #[test]
    fn counts_enforce_bounds_floor_and_unknown_never_zero() {
        // WPM-R298, WPM-D232: unentered quarter is Unknown (never zero); small non-zero counts are withheld.
        assert!(
            check_counts(
                "2026-Q4",
                QuarterlyCounts {
                    received: 12,
                    answered_in_time: 10,
                    led_to_change: 4,
                }
            )
            .is_ok()
        );
        assert!(
            check_counts(
                "2026-Q4",
                QuarterlyCounts {
                    received: 5,
                    answered_in_time: 6,
                    led_to_change: 0,
                }
            )
            .is_err()
        );

        assert_eq!(publish_counts(None, 10), PublishedCounts::Unknown);
        assert_eq!(
            publish_counts(
                Some(QuarterlyCounts {
                    received: 4,
                    answered_in_time: 4,
                    led_to_change: 2,
                }),
                10
            ),
            PublishedCounts::Withheld { floor: 10 }
        );
        assert_eq!(
            publish_counts(
                Some(QuarterlyCounts {
                    received: 0,
                    answered_in_time: 0,
                    led_to_change: 0,
                }),
                10
            ),
            PublishedCounts::Shown {
                received: 0,
                answered_in_time: Some(0),
                led_to_change: Some(0),
            }
        );
        assert_eq!(
            publish_counts(
                Some(QuarterlyCounts {
                    received: 22,
                    answered_in_time: 12,
                    led_to_change: 3,
                }),
                10
            ),
            PublishedCounts::Shown {
                received: 22,
                answered_in_time: Some(12),
                led_to_change: None, // 3 < floor 10 is withheld
            }
        );
    }

    #[test]
    fn covers_blank_route_fields_negative_counts_and_floor_zero() {
        let blank = RouteInput {
            name: " ",
            purpose: "",
            confidentiality: "named",
            received_by: " ",
            expected_reply_business_days: 5,
            contact_channel: "",
        };
        assert_eq!(check_route(&blank).unwrap_err().len(), 4);

        let neg = QuarterlyCounts {
            received: -1,
            answered_in_time: -1,
            led_to_change: -1,
        };
        assert_eq!(check_counts("bad", neg).unwrap_err().len(), 4);
        assert_eq!(publish_counts(Some(neg), 10), PublishedCounts::Unknown);
        assert_eq!(
            publish_counts(
                Some(QuarterlyCounts {
                    received: 1,
                    answered_in_time: 1,
                    led_to_change: 1,
                }),
                0
            ),
            PublishedCounts::Shown {
                received: 1,
                answered_in_time: Some(1),
                led_to_change: Some(1),
            }
        );
    }

    #[test]
    fn a_count_is_not_shown_when_what_it_leaves_over_is_a_small_group() {
        // WPM-R298, WPM-T875: the floor holds for both halves of a split of the received count.
        assert_eq!(
            publish_counts(
                Some(QuarterlyCounts {
                    received: 20,
                    answered_in_time: 12,
                    led_to_change: 10,
                }),
                10
            ),
            PublishedCounts::Shown {
                received: 20,
                answered_in_time: None,
                led_to_change: Some(10),
            }
        );
    }

    #[test]
    fn counts_run_from_nothing_to_all_that_was_received() {
        let check = |received, answered_in_time, led_to_change| {
            check_counts(
                "2026-Q4",
                QuarterlyCounts {
                    received,
                    answered_in_time,
                    led_to_change,
                },
            )
            .is_ok()
        };
        assert!(check(0, 0, 0));
        assert!(check(3, 3, 3));
        assert!(check(3, 0, 0));
        assert!(!check(-1, -1, -1));
        assert!(!check(3, 4, 0));
        assert!(!check(3, 0, 4));
        assert!(!check(3, -1, 0));
        assert!(!check(3, 0, -1));
    }
}

//! **Temporary cover with a whole length** (WPM-R291, WPM-D131, WPM-T651), DB-free and clock-free.
//!
//! Three distinct categories — `acting_up`, `secondment`, and `interim` — share one record shape
//! because all three are dated cover of a post somebody else holds or nobody does, but they are
//! **never merged into one**: every report shows each category separately beside the total.
//!
//! WPM-D131 applies to all three: temporary cover does **not** fill a vacancy in the establishment.
//! Time covered is summed across renewals and across the people covering the post, beside the
//! current end date and the plan that ends the arrangement (`return`, `recruit`, `abolish`,
//! `not_decided`). No person is ranked or shown as a poor performer.

use std::collections::BTreeMap;

use jiff::civil::Date;
use serde::Serialize;

/// The three distinct temporary cover categories (WPM-R291, owner decision 2026-11-24).
pub const CATEGORIES: &[&str] = &["acting_up", "secondment", "interim"];

/// The closed list of plans that end a temporary cover arrangement (WPM-R291).
pub const END_PLANS: &[&str] = &["return", "recruit", "abolish", "not_decided"];

/// Validation inputs for creating or extending a temporary cover arrangement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverInput<'a> {
    /// One of [`CATEGORIES`]: `acting_up`, `secondment`, or `interim`.
    pub category: &'a str,
    /// First calendar day of cover.
    pub starts_on: Date,
    /// Planned end calendar day, when known.
    pub ends_on: Option<Date>,
    /// Actual end calendar day, if already ended.
    pub actual_ended_on: Option<Date>,
    /// One of [`END_PLANS`]: `return`, `recruit`, `abolish`, or `not_decided`.
    pub end_plan: &'a str,
}

/// Validate a temporary cover arrangement (WPM-R291).
///
/// # Errors
///
/// All validation problems found.
pub fn check_cover(input: &CoverInput<'_>) -> Result<(), Vec<String>> {
    let mut out = Vec::new();
    if !CATEGORIES.contains(&input.category) {
        out.push(format!("category must be one of {}", CATEGORIES.join(", ")));
    }
    if !END_PLANS.contains(&input.end_plan) {
        out.push(format!("end_plan must be one of {}", END_PLANS.join(", ")));
    }
    if let Some(ends_on) = input.ends_on
        && ends_on < input.starts_on
    {
        out.push("ends_on cannot be before starts_on".to_string());
    }
    if let Some(actual) = input.actual_ended_on
        && actual < input.starts_on
    {
        out.push("actual_ended_on cannot be before starts_on".to_string());
    }
    if out.is_empty() { Ok(()) } else { Err(out) }
}

/// Validate the recording of when an arrangement ended and by which plan (WPM-R291). `ended_on` is the first day without the cover.
///
/// # Errors
///
/// All validation problems found.
pub fn check_end(
    starts_on: Date,
    ended_on: Date,
    end_plan: &str,
    today: Date,
) -> Result<(), Vec<String>> {
    let mut out = Vec::new();
    if !END_PLANS.contains(&end_plan) {
        out.push(format!("end_plan must be one of {}", END_PLANS.join(", ")));
    }
    if ended_on < starts_on {
        out.push("actual_ended_on cannot be before starts_on".to_string());
    }
    if ended_on > today {
        out.push("actual_ended_on cannot be in the future".to_string());
    }
    if out.is_empty() { Ok(()) } else { Err(out) }
}

/// One recorded temporary cover span on a post (no person names or rankings).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverSpan {
    /// Category: `acting_up`, `secondment`, or `interim`.
    pub category: String,
    /// Start calendar date.
    pub starts_on: Date,
    /// Planned end calendar date, if any.
    pub ends_on: Option<Date>,
    /// Actual end calendar date, if ended.
    pub actual_ended_on: Option<Date>,
    /// Plan that ends this cover (`return`, `recruit`, `abolish`, `not_decided`).
    pub end_plan: String,
}

impl CoverSpan {
    /// Whether this span is active on `today`.
    #[must_use]
    pub fn is_active_on(&self, today: Date) -> bool {
        if self.starts_on > today {
            return false;
        }
        if let Some(ended) = self.actual_ended_on
            && ended <= today
        {
            return false;
        }
        if let Some(ends_on) = self.ends_on
            && ends_on < today
        {
            return false;
        }
        true
    }

    /// The days covered up to `today`, as the first and the day after the last, which are the same day when there are none. A
    /// planned end is the last day of cover, an actual end is the first day without it, and today is not yet counted (as
    /// [`Self::is_active_on`] reads both ends).
    fn days_covered(&self, today: Date) -> (Date, Date) {
        let until = match (self.actual_ended_on, self.ends_on) {
            (Some(actual), _) => actual.min(today),
            (None, Some(planned)) => planned.tomorrow().map_or(today, |next| next.min(today)),
            (None, None) => today,
        };
        (self.starts_on.min(until), until)
    }

    /// Calendar days covered up to `today` (0 if not yet started).
    #[must_use]
    pub fn calendar_days_as_of(&self, today: Date) -> i64 {
        let (from, until) = self.days_covered(today);
        crate::dates::days_between(from, until)
    }
}

/// Calendar days on which at least one of `spans` covered the post: a day covered twice counts once.
fn days_of_any<'a>(spans: impl IntoIterator<Item = &'a CoverSpan>, today: Date) -> i64 {
    let mut ranges: Vec<(Date, Date)> = spans.into_iter().map(|s| s.days_covered(today)).collect();
    ranges.sort_unstable();
    let mut total = 0_i64;
    let mut counted_to: Option<Date> = None;
    for (from, until) in ranges {
        let from = counted_to.map_or(from, |seen| from.max(seen));
        // Nothing to add where an earlier range already reached past this one.
        add_i64(
            &mut total,
            crate::dates::days_between(from.min(until), until),
        );
        counted_to = counted_to.max(Some(until));
    }
    total
}

/// Per-category cover totals (never merged across `acting_up`, `secondment`, `interim`).
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct CategoryCover {
    /// Number of cover arrangements (including renewals) in this category.
    pub arrangements: usize,
    /// Number currently active on `today`.
    pub active: usize,
    /// Elapsed calendar days on which a post was covered in this category (a day covered twice counts once).
    pub calendar_days: i64,
}

/// Whole-length temporary cover summary for one post (WPM-R291, WPM-D131).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PostCoverSummary {
    /// Unit of all day figures (`"calendar_days"`).
    pub unit: &'static str,
    /// WPM-D131: temporary cover never fills a vacancy in the establishment.
    pub fills_vacancy: bool,
    /// Breakdown by each of the three distinct categories (`acting_up`, `secondment`, `interim`).
    pub by_category: BTreeMap<String, CategoryCover>,
    /// Total arrangements (including renewals) across all categories and people covering this post.
    pub total_arrangements: usize,
    /// Elapsed calendar days on which this post was covered, across all renewals, people and categories. A day covered twice
    /// counts once, so this can be less than the categories added up.
    pub total_calendar_days: i64,
    /// Planned end date of the current active arrangement, if any.
    pub current_ends_on: Option<Date>,
    /// End plan of the current active arrangement, if any.
    pub current_end_plan: Option<String>,
}

fn bump_usize(slot: &mut usize) {
    if let Some(next) = slot.checked_add(1) {
        *slot = next;
    }
}

fn add_i64(slot: &mut i64, delta: i64) {
    if let Some(next) = slot.checked_add(delta) {
        *slot = next;
    }
}

fn empty_categories() -> BTreeMap<String, CategoryCover> {
    CATEGORIES
        .iter()
        .map(|cat| ((*cat).to_string(), CategoryCover::default()))
        .collect()
}

/// Summarize all temporary cover spans for a single post (WPM-R291, WPM-D131).
///
/// Three renewals of 90 calendar days read as 270 calendar days in total for the post,
/// with each category (`acting_up`, `secondment`, `interim`) shown separately beside the total.
#[must_use]
pub fn summarize_post(spans: &[CoverSpan], today: Date) -> PostCoverSummary {
    let mut by_category = empty_categories();
    let mut total_arrangements = 0_usize;
    let mut current_ends_on: Option<Date> = None;
    let mut current_end_plan: Option<String> = None;

    for span in spans {
        let active = span.is_active_on(today);
        let entry = by_category.entry(span.category.clone()).or_default();
        bump_usize(&mut entry.arrangements);
        if active {
            bump_usize(&mut entry.active);
            current_ends_on = span.ends_on;
            current_end_plan = Some(span.end_plan.clone());
        }
        bump_usize(&mut total_arrangements);
    }
    for (category, entry) in &mut by_category {
        entry.calendar_days = days_of_any(spans.iter().filter(|s| &s.category == category), today);
    }
    let total_calendar_days = days_of_any(spans, today);

    PostCoverSummary {
        unit: "calendar_days",
        fills_vacancy: false,
        by_category,
        total_arrangements,
        total_calendar_days,
        current_ends_on,
        current_end_plan,
    }
}

/// Organization-wide temporary cover report: each category separately beside the total (WPM-R291).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OrganizationCoverReport {
    /// Unit of all day figures (`"calendar_days"`).
    pub unit: &'static str,
    /// WPM-D131: temporary cover never fills a vacancy in the establishment.
    pub fills_vacancy: bool,
    /// Distinct categories (`acting_up`, `secondment`, `interim`), never merged.
    pub by_category: BTreeMap<String, CategoryCover>,
    /// Counts of active arrangements by end plan (`return`, `recruit`, `abolish`, `not_decided`).
    pub active_by_end_plan: BTreeMap<String, usize>,
    /// Number of distinct posts with at least one cover arrangement.
    pub posts_with_cover: usize,
    /// Total arrangements across all categories.
    pub total_arrangements: usize,
    /// Total active arrangements on `today`.
    pub total_active: usize,
    /// Total elapsed calendar days across all posts and categories.
    pub total_calendar_days: i64,
}

/// Summarize temporary cover across posts in an organization (each entry is one post's spans).
#[must_use]
pub fn summarize_organization(posts: &[Vec<CoverSpan>], today: Date) -> OrganizationCoverReport {
    let mut by_category = empty_categories();
    let mut active_by_end_plan: BTreeMap<String, usize> = END_PLANS
        .iter()
        .map(|p| ((*p).to_string(), 0_usize))
        .collect();
    let mut posts_with_cover = 0_usize;
    let mut total_arrangements = 0_usize;
    let mut total_active = 0_usize;
    let mut total_calendar_days = 0_i64;

    for spans in posts {
        if !spans.is_empty() {
            bump_usize(&mut posts_with_cover);
        }
        add_i64(&mut total_calendar_days, days_of_any(spans, today));
        for (category, entry) in &mut by_category {
            add_i64(
                &mut entry.calendar_days,
                days_of_any(spans.iter().filter(|s| &s.category == category), today),
            );
        }
        for span in spans {
            let active = span.is_active_on(today);
            let entry = by_category.entry(span.category.clone()).or_default();
            bump_usize(&mut entry.arrangements);
            bump_usize(&mut total_arrangements);
            if active {
                bump_usize(&mut entry.active);
                bump_usize(&mut total_active);
                let plan_slot = active_by_end_plan.entry(span.end_plan.clone()).or_insert(0);
                bump_usize(plan_slot);
            }
        }
    }

    OrganizationCoverReport {
        unit: "calendar_days",
        fills_vacancy: false,
        by_category,
        active_by_end_plan,
        posts_with_cover,
        total_arrangements,
        total_active,
        total_calendar_days,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> Date {
        crate::dates::ymd(y, m, day).unwrap()
    }

    #[test]
    fn validates_closed_categories_end_plans_and_date_order() {
        // WPM-R291: three distinct categories and closed end plans.
        for cat in CATEGORIES {
            for plan in END_PLANS {
                assert!(
                    check_cover(&CoverInput {
                        category: cat,
                        starts_on: d(2026, 1, 1),
                        ends_on: Some(d(2026, 4, 1)),
                        actual_ended_on: None,
                        end_plan: plan,
                    })
                    .is_ok()
                );
            }
        }
        assert!(
            check_cover(&CoverInput {
                category: "temporary",
                starts_on: d(2026, 1, 1),
                ends_on: None,
                actual_ended_on: None,
                end_plan: "recruit",
            })
            .is_err()
        );
        assert!(
            check_cover(&CoverInput {
                category: "acting_up",
                starts_on: d(2026, 5, 1),
                ends_on: Some(d(2026, 4, 1)),
                actual_ended_on: None,
                end_plan: "return",
            })
            .is_err()
        );
        assert!(
            check_cover(&CoverInput {
                category: "interim",
                starts_on: d(2026, 5, 1),
                ends_on: None,
                actual_ended_on: Some(d(2026, 4, 1)),
                end_plan: "unknown",
            })
            .is_err()
        );
    }

    #[test]
    fn three_renewals_of_three_months_sum_to_whole_length_and_keep_categories_separate() {
        // WPM-R291, WPM-D131: three renewals of ~3 months read as ~9 months for the post;
        // categories stay separate beside the total; cover never fills a vacancy.
        let spans = vec![
            CoverSpan {
                category: "acting_up".into(),
                starts_on: d(2026, 1, 1),
                ends_on: Some(d(2026, 4, 1)),
                actual_ended_on: Some(d(2026, 4, 1)),
                end_plan: "recruit".into(),
            },
            CoverSpan {
                category: "acting_up".into(),
                starts_on: d(2026, 4, 1),
                ends_on: Some(d(2026, 7, 1)),
                actual_ended_on: Some(d(2026, 7, 1)),
                end_plan: "recruit".into(),
            },
            CoverSpan {
                category: "acting_up".into(),
                starts_on: d(2026, 7, 1),
                ends_on: Some(d(2026, 10, 1)),
                actual_ended_on: None,
                end_plan: "recruit".into(),
            },
        ];
        let summary = summarize_post(&spans, d(2026, 10, 1));
        assert!(!summary.fills_vacancy);
        assert_eq!(summary.unit, "calendar_days");
        assert_eq!(summary.total_arrangements, 3);
        assert_eq!(summary.total_calendar_days, 273);
        assert_eq!(summary.by_category["acting_up"].calendar_days, 273);
        assert_eq!(summary.by_category["acting_up"].arrangements, 3);
        assert_eq!(summary.by_category["acting_up"].active, 1);
        assert_eq!(summary.by_category["secondment"].arrangements, 0);
        assert_eq!(summary.by_category["interim"].arrangements, 0);
        assert_eq!(summary.current_ends_on, Some(d(2026, 10, 1)));
        assert_eq!(summary.current_end_plan.as_deref(), Some("recruit"));
    }

    #[test]
    fn organization_report_keeps_all_three_categories_separate_beside_total() {
        // WPM-R291, WPM-D131.
        let posts = vec![
            vec![CoverSpan {
                category: "secondment".into(),
                starts_on: d(2026, 11, 1),
                ends_on: Some(d(2027, 2, 1)),
                actual_ended_on: None,
                end_plan: "return".into(),
            }],
            vec![CoverSpan {
                category: "interim".into(),
                starts_on: d(2026, 11, 11),
                ends_on: Some(d(2027, 3, 1)),
                actual_ended_on: None,
                end_plan: "recruit".into(),
            }],
        ];
        let report = summarize_organization(&posts, d(2026, 12, 1));
        assert!(!report.fills_vacancy);
        assert_eq!(report.posts_with_cover, 2);
        assert_eq!(report.total_arrangements, 2);
        assert_eq!(report.total_active, 2);
        assert_eq!(report.by_category["secondment"].calendar_days, 30);
        assert_eq!(report.by_category["interim"].calendar_days, 20);
        assert_eq!(report.by_category["acting_up"].calendar_days, 0);
        assert_eq!(report.total_calendar_days, 50);
        assert_eq!(report.active_by_end_plan["return"], 1);
        assert_eq!(report.active_by_end_plan["recruit"], 1);
    }

    #[test]
    fn covers_future_ended_open_ended_and_empty_post_branches() {
        let future = CoverSpan {
            category: "acting_up".into(),
            starts_on: d(2027, 1, 1),
            ends_on: Some(d(2027, 4, 1)),
            actual_ended_on: None,
            end_plan: "not_decided".into(),
        };
        assert!(!future.is_active_on(d(2026, 12, 1)));
        assert_eq!(future.calendar_days_as_of(d(2026, 12, 1)), 0);

        let expired = CoverSpan {
            category: "interim".into(),
            starts_on: d(2026, 1, 1),
            ends_on: Some(d(2026, 6, 1)),
            actual_ended_on: None,
            end_plan: "abolish".into(),
        };
        assert!(!expired.is_active_on(d(2026, 12, 1)));
        assert_eq!(expired.calendar_days_as_of(d(2026, 12, 1)), 152);

        let open_ended = CoverSpan {
            category: "secondment".into(),
            starts_on: d(2026, 11, 21),
            ends_on: None,
            actual_ended_on: None,
            end_plan: "return".into(),
        };
        assert!(open_ended.is_active_on(d(2026, 12, 1)));
        assert_eq!(open_ended.calendar_days_as_of(d(2026, 12, 1)), 10);

        let report =
            summarize_organization(&[vec![], vec![future, expired, open_ended]], d(2026, 12, 1));
        assert_eq!(report.posts_with_cover, 1);
        assert_eq!(report.total_active, 1);
        assert_eq!(report.total_calendar_days, 162);
    }

    fn span(starts_on: Date, ends_on: Option<Date>, ended: Option<Date>) -> CoverSpan {
        CoverSpan {
            category: "acting_up".into(),
            starts_on,
            ends_on,
            actual_ended_on: ended,
            end_plan: "recruit".into(),
        }
    }

    #[test]
    fn the_planned_end_day_is_covered_and_a_day_covered_twice_counts_once() {
        // WPM-R291, WPM-T876: `ends_on` is the last day of cover, and the figure is time the post was covered.
        let quarters = [
            span(d(2026, 1, 1), Some(d(2026, 3, 31)), None),
            span(d(2026, 4, 1), Some(d(2026, 6, 30)), None),
            span(d(2026, 7, 1), Some(d(2026, 9, 30)), None),
        ];
        let summary = summarize_post(&quarters, d(2026, 12, 31));
        assert_eq!(summary.total_calendar_days, 273);
        assert_eq!(summary.by_category["acting_up"].calendar_days, 273);

        let twice = [quarters[0].clone(), quarters[0].clone()];
        let summary = summarize_post(&twice, d(2026, 12, 31));
        assert_eq!(summary.total_calendar_days, 90);
        assert_eq!(summary.by_category["acting_up"].calendar_days, 90);
        assert_eq!(summary.total_arrangements, 2);

        // Two categories over the same days: each shows its own, the post was covered once.
        let mut secondment = quarters[0].clone();
        secondment.category = "secondment".into();
        let report =
            summarize_organization(&[vec![quarters[0].clone(), secondment]], d(2026, 12, 31));
        assert_eq!(report.by_category["acting_up"].calendar_days, 90);
        assert_eq!(report.by_category["secondment"].calendar_days, 90);
        assert_eq!(report.total_calendar_days, 90);
    }

    #[test]
    fn an_end_is_recorded_from_the_start_up_to_today_with_a_known_plan() {
        // WPM-R291, WPM-T876.
        let (start, today) = (d(2026, 1, 1), d(2026, 12, 1));
        assert_eq!(check_end(start, start, "return", today), Ok(()));
        assert_eq!(check_end(start, today, "abolish", today), Ok(()));
        assert!(check_end(start, d(2025, 12, 31), "return", today).is_err());
        assert!(check_end(start, d(2026, 12, 2), "return", today).is_err());
        assert!(check_end(start, today, "someday", today).is_err());
    }

    #[test]
    fn cover_may_end_the_day_it_starts_but_not_before() {
        let check = |ends: u32, actual: u32| {
            check_cover(&CoverInput {
                category: "interim",
                starts_on: d(2026, 5, 10),
                ends_on: Some(d(2026, 5, ends)),
                actual_ended_on: Some(d(2026, 5, actual)),
                end_plan: "return",
            })
            .map_err(|problems| problems.len())
        };
        assert_eq!(check(10, 10), Ok(()));
        assert_eq!(check(20, 20), Ok(()));
        assert_eq!(check(9, 10), Err(1));
        assert_eq!(check(10, 9), Err(1));
    }

    #[test]
    fn a_span_is_over_from_the_day_it_actually_ended() {
        let span = CoverSpan {
            category: "interim".into(),
            starts_on: d(2026, 5, 1),
            ends_on: None,
            actual_ended_on: Some(d(2026, 5, 10)),
            end_plan: "return".into(),
        };
        assert!(span.is_active_on(d(2026, 5, 9)));
        assert!(!span.is_active_on(d(2026, 5, 10)));
    }

    #[test]
    fn a_span_is_active_from_its_first_day() {
        let span = CoverSpan {
            category: "interim".into(),
            starts_on: d(2026, 5, 1),
            ends_on: None,
            actual_ended_on: None,
            end_plan: "return".into(),
        };
        assert!(!span.is_active_on(d(2026, 4, 30)));
        assert!(span.is_active_on(d(2026, 5, 1)));
        assert_eq!(span.calendar_days_as_of(d(2026, 4, 1)), 0);
    }
}

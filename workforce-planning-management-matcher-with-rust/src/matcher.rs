//! The matching engine: configuration, scoring and the explainable result.
//!
//! Rules the engine keeps, and the tests pin:
//!
//! 1. **An unknown is never a zero.** A field missing on either side, or that
//!    cannot be normalised, scores `None` and is left out of the average; it
//!    neither helps nor hurts.
//! 2. **Too little evidence is not a verdict.** Fewer than `min_fields`
//!    comparable fields gives [`Decision::Insufficient`] and no score.
//! 3. **Say what the answer rests on.** [`Basis`] says whether a match came
//!    from a shared employer worker number or from the weighted fields, and the
//!    [`Breakdown`] shows every field's score.
//! 4. **Disagreement on a stable fact cannot be averaged away.** A date of birth
//!    that differs, or a different worker number inside the same organization,
//!    caps the decision at [`Decision::Review`]: a person decides, not a threshold.
//! 5. **Agreement on who someone is cannot be averaged away either.** The same
//!    family name and date of birth, and the same given name or a known short
//!    form of it, is at least [`Decision::Review`], whatever the emails and
//!    phones say: those change between one job and the next.
//! 6. **Symmetric and stateless.** `match_workers(a, b)` equals `match_workers(b, a)`;
//!    the engine holds configuration only and is `Send + Sync`.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::error::MatchError;
use crate::nicknames::NicknameTable;
use crate::normalizer;
use crate::record::WorkerRecord;
use crate::scorer::combined_similarity;

/// How much each field counts toward the weighted score.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Weights {
    /// Weight of the given name.
    pub given_name: f64,
    /// Weight of the family name.
    pub family_name: f64,
    /// Weight of the date of birth.
    pub date_of_birth: f64,
    /// Weight of the email addresses.
    pub email: f64,
    /// Weight of the phone numbers.
    pub phone: f64,
}

impl Default for Weights {
    fn default() -> Self {
        Self {
            given_name: 2.0,
            family_name: 3.0,
            date_of_birth: 3.0,
            email: 3.0,
            phone: 1.5,
        }
    }
}

/// Tuning for [`MatchingEngine`]. Serialises, so it can be loaded from a file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MatchConfig {
    /// Per-field weights.
    pub weights: Weights,
    /// Score at or above which two records are a [`Decision::Match`].
    pub match_threshold: f64,
    /// Score at or above which a person should look: [`Decision::Review`].
    pub review_threshold: f64,
    /// Comparable fields needed before a score means anything.
    pub min_fields: usize,
    /// Count nicknames (Mike / Michael) as a near-exact given name.
    pub use_nicknames: bool,
    /// Treat `j.smith+x@gmail.com` and `jsmith@gmail.com` as one mailbox.
    pub fold_gmail: bool,
    /// Country calling code (digits, no `+`) for numbers written with a leading `0`.
    pub default_phone_country_code: Option<String>,
    /// A shared employer worker number settles the match without the fields.
    pub worker_number_is_deterministic: bool,
}

impl Default for MatchConfig {
    fn default() -> Self {
        Self {
            weights: Weights::default(),
            match_threshold: 0.88,
            review_threshold: 0.70,
            min_fields: 2,
            use_nicknames: true,
            fold_gmail: false,
            default_phone_country_code: None,
            worker_number_is_deterministic: true,
        }
    }
}

impl MatchConfig {
    /// For a decision nobody will review: higher bar, no nickname leniency.
    #[must_use]
    pub fn strict() -> Self {
        Self {
            match_threshold: 0.95,
            review_threshold: 0.85,
            min_fields: 3,
            use_nicknames: false,
            ..Self::default()
        }
    }

    /// For triage of a large candidate list, where a missed duplicate costs more than a look.
    #[must_use]
    pub fn lenient() -> Self {
        Self {
            match_threshold: 0.82,
            review_threshold: 0.60,
            ..Self::default()
        }
    }

    /// Refuse a configuration that cannot give a meaningful answer.
    ///
    /// # Errors
    ///
    /// A [`MatchError`] naming the first weight, threshold, minimum or country code that is unusable.
    pub fn validate(&self) -> Result<(), MatchError> {
        let w = &self.weights;
        let all = [
            ("given_name", w.given_name),
            ("family_name", w.family_name),
            ("date_of_birth", w.date_of_birth),
            ("email", w.email),
            ("phone", w.phone),
        ];
        for (field, value) in all {
            if !value.is_finite() || value < 0.0 {
                return Err(MatchError::BadWeight { field, value });
            }
        }
        let total: f64 = all.iter().map(|(_, v)| v).sum();
        if !total.is_finite() {
            return Err(MatchError::BadWeight {
                field: "total",
                value: total,
            });
        }
        if all.iter().all(|(_, v)| *v == 0.0) {
            return Err(MatchError::NoWeights);
        }
        let (r, m) = (self.review_threshold, self.match_threshold);
        if !(0.0..=1.0).contains(&r) || !(0.0..=1.0).contains(&m) || r > m {
            return Err(MatchError::BadThresholds {
                review: r,
                matched: m,
            });
        }
        if self.min_fields == 0 {
            return Err(MatchError::NoMinimum);
        }
        if let Some(cc) = &self.default_phone_country_code
            && (!(1..=3).contains(&cc.len()) || !cc.chars().all(|c| c.is_ascii_digit()))
        {
            return Err(MatchError::BadCountryCode(cc.clone()));
        }
        Ok(())
    }
}

/// What the engine concludes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    /// The same worker.
    Match,
    /// Possibly the same worker; a person should decide. The score may be under
    /// `review_threshold` when the name and the date of birth agree and the
    /// contact details do not.
    Review,
    /// Not the same worker, on the evidence given.
    NoMatch,
    /// Too little to compare; neither a match nor a non-match.
    Insufficient,
}

/// What a decision rests on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    /// The same worker number from the same organization.
    WorkerNumber,
    /// The weighted fields in the [`Breakdown`].
    Fields,
}

/// Every field's score, `None` where the field was unknown on either side.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Breakdown {
    /// Given-name score.
    pub given_name: Option<f64>,
    /// Family-name score.
    pub family_name: Option<f64>,
    /// Date-of-birth score.
    pub date_of_birth: Option<f64>,
    /// Email score.
    pub email: Option<f64>,
    /// Phone score.
    pub phone: Option<f64>,
    /// `Some(true)`: a shared number. `Some(false)`: both have numbers from a
    /// common organization and none agree. `None`: no organization in common.
    pub worker_number: Option<bool>,
}

/// The explainable result of comparing two records.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatchResult {
    /// Match, review, no match or insufficient evidence.
    pub decision: Decision,
    /// What the decision rests on.
    pub basis: Basis,
    /// Weighted average of the comparable fields; `None` for [`Decision::Insufficient`].
    pub score: Option<f64>,
    /// Every field's score.
    pub breakdown: Breakdown,
    /// How many of the five scored fields could be compared.
    pub fields_compared: usize,
}

/// One candidate's result, with its position in the input.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ranked {
    /// Index into the candidate slice that was ranked.
    pub index: usize,
    /// The comparison with that candidate.
    pub result: MatchResult,
}

/// Compares worker records. Holds configuration only.
#[derive(Debug, Clone)]
pub struct MatchingEngine {
    config: MatchConfig,
    nicknames: NicknameTable,
}

impl Default for MatchingEngine {
    fn default() -> Self {
        Self::new(MatchConfig::default()).expect("the default configuration is valid")
    }
}

impl MatchingEngine {
    /// Validates the configuration; nicknames are the built-in English table when enabled.
    ///
    /// # Errors
    ///
    /// The [`MatchError`] from [`MatchConfig::validate`].
    pub fn new(config: MatchConfig) -> Result<Self, MatchError> {
        config.validate()?;
        let nicknames = if config.use_nicknames {
            NicknameTable::english()
        } else {
            NicknameTable::empty()
        };
        Ok(Self { config, nicknames })
    }

    /// Replace the nickname table (used only when `use_nicknames` is on).
    #[must_use]
    pub fn with_nicknames(mut self, table: NicknameTable) -> Self {
        if self.config.use_nicknames {
            self.nicknames = table;
        }
        self
    }

    /// The configuration in use.
    #[must_use]
    pub fn config(&self) -> &MatchConfig {
        &self.config
    }

    /// Compare two records.
    #[must_use]
    pub fn match_workers(&self, a: &WorkerRecord, b: &WorkerRecord) -> MatchResult {
        let numbers = Self::compare_worker_numbers(a, b);
        let given = self.given_name(a, b);
        let breakdown = Breakdown {
            given_name: given.map(|(score, _)| score),
            family_name: family_name(a, b),
            date_of_birth: match (a.date_of_birth, b.date_of_birth) {
                (Some(x), Some(y)) => Some(date_of_birth(x, y)),
                _ => None,
            },
            email: self.email(a, b),
            phone: self.phone(a, b),
            worker_number: numbers,
        };
        let w = &self.config.weights;
        let parts = [
            (breakdown.given_name, w.given_name),
            (breakdown.family_name, w.family_name),
            (breakdown.date_of_birth, w.date_of_birth),
            (breakdown.email, w.email),
            (breakdown.phone, w.phone),
        ];
        // a field with weight zero is not counted as compared
        let compared: Vec<(f64, f64)> = parts
            .iter()
            .filter_map(|(s, wt)| s.filter(|_| *wt > 0.0).map(|s| (s, *wt)))
            .collect();
        let fields_compared = compared.len();

        // A date a slip away scores above zero and is still another date (WPM-R134).
        let stable_fact_disagrees =
            breakdown.date_of_birth.is_some_and(|s| s < 1.0) || numbers == Some(false);
        if numbers == Some(true) && self.config.worker_number_is_deterministic {
            return MatchResult {
                decision: if stable_fact_disagrees {
                    Decision::Review
                } else {
                    Decision::Match
                },
                basis: Basis::WorkerNumber,
                score: Some(1.0),
                breakdown,
                fields_compared,
            };
        }
        if fields_compared < self.config.min_fields {
            return MatchResult {
                decision: Decision::Insufficient,
                basis: Basis::Fields,
                score: None,
                breakdown,
                fields_compared,
            };
        }
        let total: f64 = compared.iter().map(|(_, wt)| wt).sum();
        let score = compared.iter().map(|(s, wt)| s * wt).sum::<f64>() / total;
        let mut decision = if score >= self.config.match_threshold {
            Decision::Match
        } else if score >= self.config.review_threshold {
            Decision::Review
        } else {
            Decision::NoMatch
        };
        let same_person_on_paper =
            given.is_some_and(|(_, agreed)| agreed) && self.name_and_birth_agree(&breakdown);
        if (decision == Decision::Match && stable_fact_disagrees)
            || (decision == Decision::NoMatch && same_person_on_paper)
        {
            decision = Decision::Review;
        }
        MatchResult {
            decision,
            basis: Basis::Fields,
            score: Some(score),
            breakdown,
            fields_compared,
        }
    }

    /// Whether the full name and the date of birth agree, each a field this configuration counts. A nickname
    /// from the table (0.95) agrees; a name that only sounds or looks alike does not.
    fn name_and_birth_agree(&self, breakdown: &Breakdown) -> bool {
        let w = &self.config.weights;
        w.given_name > 0.0
            && [
                (breakdown.family_name, w.family_name, 1.0),
                (breakdown.date_of_birth, w.date_of_birth, 1.0),
            ]
            .iter()
            .all(|(score, weight, least)| *weight > 0.0 && score.is_some_and(|s| s >= *least))
    }

    /// Score one query against many candidates; the output is parallel to the input.
    #[must_use]
    pub fn match_one_to_many(
        &self,
        query: &WorkerRecord,
        candidates: &[WorkerRecord],
    ) -> Vec<MatchResult> {
        candidates
            .iter()
            .map(|c| self.match_workers(query, c))
            .collect()
    }

    /// The same results, best first: by descending score, unscored last, ties by input order.
    #[must_use]
    pub fn rank_one_to_many(
        &self,
        query: &WorkerRecord,
        candidates: &[WorkerRecord],
    ) -> Vec<Ranked> {
        let mut ranked: Vec<Ranked> = self
            .match_one_to_many(query, candidates)
            .into_iter()
            .enumerate()
            .map(|(index, result)| Ranked { index, result })
            .collect();
        ranked.sort_by(|x, y| {
            match (x.result.score, y.result.score) {
                (Some(a), Some(b)) => b.partial_cmp(&a).unwrap_or(Ordering::Equal),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            }
            .then(x.index.cmp(&y.index))
        });
        ranked
    }

    fn given_name(&self, a: &WorkerRecord, b: &WorkerRecord) -> Option<(f64, bool)> {
        let x = normalizer::fold(a.given_name.as_deref()?)?;
        let y = normalizer::fold(b.given_name.as_deref()?)?;
        if x == y {
            return Some((1.0, true));
        }
        if self.nicknames.related(&x, &y) {
            return Some((0.95, true));
        }
        let base = combined_similarity(&x, &y);
        let same_sound =
            normalizer::soundex(&x).is_some_and(|s| Some(s) == normalizer::soundex(&y));
        Some((if same_sound { base.max(0.85) } else { base }, false))
    }

    fn email(&self, a: &WorkerRecord, b: &WorkerRecord) -> Option<f64> {
        let set = |r: &WorkerRecord| -> BTreeSet<String> {
            r.emails
                .iter()
                .filter_map(|e| normalizer::email(e, self.config.fold_gmail))
                .collect()
        };
        let (x, y) = (set(a), set(b));
        if x.is_empty() || y.is_empty() {
            return None;
        }
        if x.intersection(&y).next().is_some() {
            return Some(1.0);
        }
        let local = |s: &BTreeSet<String>| -> BTreeSet<String> {
            s.iter()
                .filter_map(|e| e.split('@').next().map(str::to_string))
                .collect()
        };
        Some(if local(&x).intersection(&local(&y)).next().is_some() {
            0.5
        } else {
            0.0
        })
    }

    fn phone(&self, a: &WorkerRecord, b: &WorkerRecord) -> Option<f64> {
        let cc = self.config.default_phone_country_code.as_deref();
        let set = |r: &WorkerRecord| -> BTreeSet<String> {
            r.phones
                .iter()
                .filter_map(|p| normalizer::phone(p, cc))
                .collect()
        };
        let (x, y) = (set(a), set(b));
        if x.is_empty() || y.is_empty() {
            return None;
        }
        Some(if x.intersection(&y).next().is_some() {
            1.0
        } else {
            0.0
        })
    }

    fn compare_worker_numbers(a: &WorkerRecord, b: &WorkerRecord) -> Option<bool> {
        let key = |r: &WorkerRecord| -> BTreeSet<(String, String)> {
            r.worker_numbers
                .iter()
                .filter_map(|n| {
                    Some((
                        n.organization.trim().to_lowercase(),
                        normalizer::worker_number(&n.number)?,
                    ))
                })
                .filter(|(org, _)| !org.is_empty())
                .collect()
        };
        let (x, y) = (key(a), key(b));
        let orgs = |s: &BTreeSet<(String, String)>| -> BTreeSet<String> {
            s.iter().map(|(o, _)| o.clone()).collect()
        };
        let shared_orgs: Vec<String> = orgs(&x).intersection(&orgs(&y)).cloned().collect();
        if shared_orgs.is_empty() {
            return None;
        }
        for org in &shared_orgs {
            let x_nums: BTreeSet<&str> = x
                .iter()
                .filter(|(o, _)| o == org)
                .map(|(_, n)| n.as_str())
                .collect();
            let y_nums: BTreeSet<&str> = y
                .iter()
                .filter(|(o, _)| o == org)
                .map(|(_, n)| n.as_str())
                .collect();
            if x_nums.intersection(&y_nums).next().is_none() {
                return Some(false);
            }
        }
        Some(true)
    }
}

/// Common surname prefixes/particles that carry no identifying surname root on their own.
const SURNAME_PARTICLES: &[&str] = &[
    "al", "ben", "bin", "da", "de", "del", "della", "den", "der", "di", "du", "el", "ibn", "la",
    "le", "van", "von",
];

fn has_substantive_surname_token(tokens: &BTreeSet<&str>) -> bool {
    tokens
        .iter()
        .any(|token| !SURNAME_PARTICLES.contains(token))
}

fn family_name(a: &WorkerRecord, b: &WorkerRecord) -> Option<f64> {
    let x = normalizer::fold(a.family_name.as_deref()?)?;
    let y = normalizer::fold(b.family_name.as_deref()?)?;
    if x == y {
        return Some(1.0);
    }
    let (tx, ty): (BTreeSet<&str>, BTreeSet<&str>) =
        (x.split(' ').collect(), y.split(' ').collect());
    // "van der Berg" against "Berg", or "Smith-Jones" against "Jones" —
    // never a particle-only subset such as "van" or "van der" against "van der Berg".
    if (tx.is_subset(&ty) && has_substantive_surname_token(&tx))
        || (ty.is_subset(&tx) && has_substantive_surname_token(&ty))
    {
        return Some(0.9);
    }
    Some(combined_similarity(&x, &y))
}

/// Whether two fixed-width decimal components differ by a single-digit typo,
/// an adjacent-digit transposition, or an off-by-one carry.
fn is_single_date_typo(a: i32, b: i32, width: usize) -> bool {
    if a.abs_diff(b) == 1 {
        return true;
    }
    let sa = format!("{a:0width$}");
    let sb = format!("{b:0width$}");
    if sa.len() != sb.len() {
        return false;
    }
    let diffs: Vec<usize> = sa
        .bytes()
        .zip(sb.bytes())
        .enumerate()
        .filter_map(|(i, (x, y))| (x != y).then_some(i))
        .collect();
    match diffs.as_slice() {
        [_] => true,
        [i, j] if *j == *i + 1 => {
            let ba = sa.as_bytes();
            let bb = sb.as_bytes();
            ba[*i] == bb[*j] && ba[*j] == bb[*i]
        }
        _ => false,
    }
}

/// 1 for the same day; 0.6 for day and month swapped; 0.5 for a single typo
/// in year, month or day; otherwise 0.
fn date_of_birth(a: Date, b: Date) -> f64 {
    if a == b {
        return 1.0;
    }
    if a.year() == b.year()
        && a.day() == b.month()
        && a.month() == b.day()
        && a.day() <= 12
        && a.month() <= 12
    {
        return 0.6;
    }
    let same_year = a.year() == b.year();
    let same_month = a.month() == b.month();
    let same_day = a.day() == b.day();
    let single_typo = (same_month
        && same_day
        && is_single_date_typo(i32::from(a.year()), i32::from(b.year()), 4))
        || (same_year
            && same_day
            && is_single_date_typo(i32::from(a.month()), i32::from(b.month()), 2))
        || (same_year
            && same_month
            && is_single_date_typo(i32::from(a.day()), i32::from(b.day()), 2));
    if single_typo { 0.5 } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dob(r: WorkerRecord, y: i32, m: u32, d: u32) -> WorkerRecord {
        r.with_date_of_birth(y, m, d).expect("a real date")
    }

    fn alice() -> WorkerRecord {
        dob(
            WorkerRecord::new()
                .with_given_name("Alice")
                .with_family_name("Williams"),
            1980,
            5,
            15,
        )
    }

    // WPM-R134: match worker records and report the decision, basis, score, and per-field breakdown.
    #[test]
    fn identical_records_match_on_fields() {
        let r = MatchingEngine::default().match_workers(&alice(), &alice());
        assert_eq!(r.decision, Decision::Match);
        assert_eq!(r.basis, Basis::Fields);
        assert_eq!(r.score, Some(1.0));
        assert_eq!(r.fields_compared, 3);
    }

    #[test]
    fn unknown_fields_are_none_not_zero() {
        let r = MatchingEngine::default().match_workers(&alice(), &alice());
        assert_eq!(r.breakdown.email, None);
        assert_eq!(r.breakdown.phone, None);
        assert_eq!(r.breakdown.worker_number, None);
    }

    #[test]
    fn spelling_variant_with_same_birth_date_matches() {
        let b = dob(
            WorkerRecord::new()
                .with_given_name("Alyce")
                .with_family_name("Williams"),
            1980,
            5,
            15,
        );
        let r = MatchingEngine::default().match_workers(&alice(), &b);
        assert_eq!(r.decision, Decision::Match, "{r:?}");
    }

    #[test]
    fn diacritics_do_not_matter() {
        let a = WorkerRecord::new()
            .with_given_name("José")
            .with_family_name("Müller")
            .with_email("j@x.org");
        let b = WorkerRecord::new()
            .with_given_name("Jose")
            .with_family_name("Muller")
            .with_email("J@X.org");
        assert_eq!(
            MatchingEngine::default().match_workers(&a, &b).score,
            Some(1.0)
        );
    }

    #[test]
    fn nickname_scores_high_only_when_enabled() {
        let a = WorkerRecord::new()
            .with_given_name("Michael")
            .with_family_name("Brown")
            .with_email("m@x.org");
        let b = WorkerRecord::new()
            .with_given_name("Mike")
            .with_family_name("Brown")
            .with_email("m@x.org");
        let on = MatchingEngine::default().match_workers(&a, &b);
        assert_eq!(on.breakdown.given_name, Some(0.95));
        let off = MatchingEngine::new(MatchConfig {
            use_nicknames: false,
            ..MatchConfig::default()
        })
        .unwrap()
        .match_workers(&a, &b);
        assert!(off.breakdown.given_name.unwrap() < 0.95);
    }

    #[test]
    fn one_comparable_field_is_insufficient() {
        let a = WorkerRecord::new().with_given_name("Alice");
        let b = WorkerRecord::new().with_given_name("Alice");
        let r = MatchingEngine::default().match_workers(&a, &b);
        assert_eq!(r.decision, Decision::Insufficient);
        assert_eq!(r.score, None);
    }

    #[test]
    fn empty_records_are_insufficient_not_a_match() {
        let r = MatchingEngine::default().match_workers(&WorkerRecord::new(), &WorkerRecord::new());
        assert_eq!(r.decision, Decision::Insufficient);
    }

    #[test]
    fn same_worker_number_in_same_organization_is_deterministic() {
        let a = WorkerRecord::new().with_worker_number("org:a", "AB-1042");
        let b = WorkerRecord::new()
            .with_worker_number("ORG:a", "ab 1042")
            .with_given_name("Whoever");
        let r = MatchingEngine::default().match_workers(&a, &b);
        assert_eq!(
            (r.decision, r.basis, r.score),
            (Decision::Match, Basis::WorkerNumber, Some(1.0))
        );
    }

    #[test]
    fn same_number_in_another_organization_is_not_evidence() {
        let a = WorkerRecord::new().with_worker_number("org:a", "1042");
        let b = WorkerRecord::new().with_worker_number("org:b", "1042");
        let r = MatchingEngine::default().match_workers(&a, &b);
        assert_eq!(r.breakdown.worker_number, None);
        assert_eq!(r.decision, Decision::Insufficient);
    }

    #[test]
    fn deterministic_worker_number_can_be_turned_off() {
        let cfg = MatchConfig {
            worker_number_is_deterministic: false,
            ..MatchConfig::default()
        };
        let a = WorkerRecord::new().with_worker_number("org:a", "1042");
        let r = MatchingEngine::new(cfg).unwrap().match_workers(&a, &a);
        assert_eq!(r.decision, Decision::Insufficient);
    }

    // WPM-R134: a date one slip away scores above zero, and is still a different date.
    #[test]
    fn a_near_birth_date_caps_a_match_at_review() {
        for (month, day) in [(5, 3), (4, 4), (3, 4)] {
            let a = dob(
                alice().with_email("a@x.org").with_phone("+44 20 7946 0958"),
                1990,
                4,
                3,
            );
            let b = dob(
                alice().with_email("a@x.org").with_phone("+44 20 7946 0958"),
                1990,
                month,
                day,
            );
            let r = MatchingEngine::new(MatchConfig::default())
                .unwrap()
                .match_workers(&a, &b);
            assert!(
                r.breakdown
                    .date_of_birth
                    .is_some_and(|s| s > 0.0 && s < 1.0),
                "{r:?}"
            );
            assert!(
                r.score.unwrap() >= 0.88,
                "the average alone would be a match: {r:?}"
            );
            assert_eq!(r.decision, Decision::Review, "1990-{month}-{day}");
        }
    }

    #[test]
    fn different_birth_date_caps_a_match_at_review() {
        let b = dob(
            WorkerRecord::new()
                .with_given_name("Alice")
                .with_family_name("Williams"),
            1991,
            11,
            2,
        );
        let a = alice().with_email("a@x.org");
        let b = b.with_email("a@x.org");
        // with the default weights the average falls below the match threshold anyway;
        // a low date-of-birth weight is the case where only the cap protects
        let mut cfg = MatchConfig::default();
        cfg.weights.date_of_birth = 0.5;
        let r = MatchingEngine::new(cfg).unwrap().match_workers(&a, &b);
        assert_eq!(r.breakdown.date_of_birth, Some(0.0));
        assert!(
            r.score.unwrap() >= 0.88,
            "the average alone would be a match: {r:?}"
        );
        assert_eq!(r.decision, Decision::Review);
    }

    #[test]
    fn a_different_number_in_the_same_organization_caps_a_match_at_review() {
        let a = alice().with_worker_number("org:a", "1");
        let b = alice().with_worker_number("org:a", "2");
        let r = MatchingEngine::default().match_workers(&a, &b);
        assert_eq!(r.breakdown.worker_number, Some(false));
        assert_eq!(r.decision, Decision::Review);
    }

    #[test]
    fn day_and_month_swapped_scores_between() {
        let d = |m, dd| Date::new(1980, m, dd).unwrap();
        assert_eq!(date_of_birth(d(5, 3), d(3, 5)), 0.6);
        assert_eq!(date_of_birth(d(5, 3), d(5, 4)), 0.5);
        assert_eq!(date_of_birth(d(5, 3), d(6, 4)), 0.0);
        assert_eq!(date_of_birth(d(5, 13), d(1, 5)), 0.0);
    }

    #[test]
    fn compound_family_names_match_a_part() {
        let a = WorkerRecord::new()
            .with_family_name("Smith-Jones")
            .with_given_name("Ann");
        let b = WorkerRecord::new()
            .with_family_name("Jones")
            .with_given_name("Ann");
        assert_eq!(
            MatchingEngine::default()
                .match_workers(&a, &b)
                .breakdown
                .family_name,
            Some(0.9)
        );
    }

    #[test]
    fn phone_forms_agree_with_a_default_country() {
        let cfg = MatchConfig {
            default_phone_country_code: Some("44".into()),
            ..MatchConfig::default()
        };
        let a = WorkerRecord::new()
            .with_phone("020 7946 0958")
            .with_given_name("A");
        let b = WorkerRecord::new()
            .with_phone("+44 20 7946 0958")
            .with_given_name("A");
        assert_eq!(
            MatchingEngine::new(cfg)
                .unwrap()
                .match_workers(&a, &b)
                .breakdown
                .phone,
            Some(1.0)
        );
    }

    #[test]
    fn shared_local_part_on_another_domain_is_weak_evidence() {
        let a = WorkerRecord::new().with_email("sam@a.org");
        let b = WorkerRecord::new().with_email("sam@b.org");
        assert_eq!(
            MatchingEngine::default()
                .match_workers(&a, &b)
                .breakdown
                .email,
            Some(0.5)
        );
    }

    #[test]
    fn match_is_symmetric() {
        let a = alice().with_email("a@x.org").with_phone("+44 20 7946 0958");
        let b = dob(
            WorkerRecord::new()
                .with_given_name("Alicia")
                .with_family_name("Williamson"),
            1980,
            15 % 12,
            5,
        )
        .with_email("a@y.org");
        let e = MatchingEngine::default();
        assert_eq!(e.match_workers(&a, &b), e.match_workers(&b, &a));
    }

    #[test]
    fn ranking_is_best_first_with_a_stable_tiebreak() {
        let q = alice();
        let far = dob(
            WorkerRecord::new()
                .with_given_name("Zed")
                .with_family_name("Quinn"),
            1960,
            1,
            1,
        );
        let close = alice();
        let none = WorkerRecord::new();
        let c = [far.clone(), none, close.clone(), close];
        let order: Vec<usize> = MatchingEngine::default()
            .rank_one_to_many(&q, &c)
            .iter()
            .map(|r| r.index)
            .collect();
        assert_eq!(order, vec![2, 3, 0, 1]);
    }

    #[test]
    fn one_to_many_is_parallel_to_the_input() {
        let c = [alice(), WorkerRecord::new()];
        let out = MatchingEngine::default().match_one_to_many(&alice(), &c);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].decision, Decision::Match);
        assert_eq!(out[1].decision, Decision::Insufficient);
    }

    #[test]
    fn invalid_configurations_are_refused() {
        let bad = |f: fn(&mut MatchConfig)| {
            let mut c = MatchConfig::default();
            f(&mut c);
            c.validate().unwrap_err()
        };
        assert!(matches!(
            bad(|c| c.weights.email = -1.0),
            MatchError::BadWeight { .. }
        ));
        assert!(matches!(
            bad(|c| c.weights.phone = f64::NAN),
            MatchError::BadWeight { .. }
        ));
        assert!(matches!(
            bad(|c| c.weights = Weights {
                given_name: 0.0,
                family_name: 0.0,
                date_of_birth: 0.0,
                email: 0.0,
                phone: 0.0
            }),
            MatchError::NoWeights
        ));
        assert!(matches!(
            bad(|c| c.review_threshold = 0.99),
            MatchError::BadThresholds { .. }
        ));
        assert!(matches!(
            bad(|c| c.match_threshold = 1.5),
            MatchError::BadThresholds { .. }
        ));
        assert_eq!(bad(|c| c.min_fields = 0), MatchError::NoMinimum);
        assert!(matches!(
            bad(|c| c.default_phone_country_code = Some("+44".into())),
            MatchError::BadCountryCode(_)
        ));
    }

    /// The same person hired again: a new email and phone. The two records and what the default engine makes of them.
    fn hired_again(change: impl Fn(WorkerRecord) -> WorkerRecord) -> MatchResult {
        let first = dob(
            WorkerRecord::new()
                .with_given_name("Michael")
                .with_family_name("Brown"),
            1980,
            5,
            15,
        );
        let again = change(first.clone())
            .with_email("mike@new.example")
            .with_phone("+44 7700 900222");
        let first = first
            .with_email("m.brown@old.example")
            .with_phone("+44 7700 900111");
        MatchingEngine::default().match_workers(&first, &again)
    }

    // WPM-T807: it scored 0.64, under the review line, so nobody was asked.
    #[test]
    fn the_same_name_and_birth_date_are_reviewed_whatever_the_contact_details() {
        let r = hired_again(|w| w);
        assert_eq!((r.decision, r.basis), (Decision::Review, Basis::Fields));
        assert!((r.score.unwrap() - 0.64).abs() < 1e-9, "{r:?}");
        let nickname = hired_again(|w| w.with_given_name("Mike"));
        assert_eq!(nickname.breakdown.given_name, Some(0.95));
        assert_eq!(nickname.decision, Decision::Review);
    }

    #[test]
    fn a_close_spelling_is_not_a_listed_nickname() {
        let record = |name: &str, email: &str, phone: &str| {
            dob(
                WorkerRecord::new()
                    .with_given_name(name)
                    .with_family_name("Sample")
                    .with_email(email)
                    .with_phone(phone),
                1998,
                1,
                1,
            )
        };
        let a = record("Christopher", "a@example.org", "+12025550101");
        let b = record("Christophe", "b@example.org", "+12025550102");
        let result = MatchingEngine::default().match_workers(&a, &b);
        assert!(result.breakdown.given_name.unwrap() > 0.95);
        assert_eq!(result.decision, Decision::NoMatch);
    }

    #[test]
    fn a_name_or_birth_date_that_only_resembles_is_still_no_match() {
        for r in [
            hired_again(|w| w.with_given_name("Micheal")),
            hired_again(|w| w.with_family_name("Browne")),
            hired_again(|w| dob(w, 1980, 5, 16)),
            hired_again(|w| WorkerRecord {
                date_of_birth: None,
                ..w
            }),
        ] {
            assert_eq!(r.decision, Decision::NoMatch, "{r:?}");
        }
    }

    #[test]
    fn a_name_field_with_weight_zero_does_not_ask_for_a_review() {
        let without = |change: fn(&mut Weights)| {
            let mut config = MatchConfig::default();
            change(&mut config.weights);
            let a = dob(
                WorkerRecord::new()
                    .with_given_name("Michael")
                    .with_family_name("Brown"),
                1980,
                5,
                15,
            );
            MatchingEngine::new(config)
                .unwrap()
                .match_workers(
                    &a.clone().with_email("a@x.example"),
                    &a.with_email("b@y.example"),
                )
                .decision
        };
        assert_eq!(without(|w| w.email = 9.0), Decision::Review);
        assert_eq!(
            without(|w| (w.email, w.given_name) = (9.0, 0.0)),
            Decision::NoMatch
        );
        assert_eq!(
            without(|w| (w.email, w.family_name) = (9.0, 0.0)),
            Decision::NoMatch
        );
        assert_eq!(
            without(|w| (w.email, w.date_of_birth) = (9.0, 0.0)),
            Decision::NoMatch
        );
    }

    #[test]
    fn presets_are_valid_and_ordered() {
        for c in [
            MatchConfig::strict(),
            MatchConfig::default(),
            MatchConfig::lenient(),
        ] {
            c.validate().unwrap();
        }
        assert!(MatchConfig::strict().match_threshold > MatchConfig::default().match_threshold);
        assert!(MatchConfig::lenient().match_threshold < MatchConfig::default().match_threshold);
    }

    #[test]
    fn debug_never_shows_personal_data() {
        let r = alice()
            .with_email("secret@x.org")
            .with_worker_number("org:a", "9999");
        let shown = format!("{r:?}");
        for leak in ["Alice", "Williams", "secret", "9999", "1980"] {
            assert!(!shown.contains(leak), "{shown}");
        }
    }

    // The tests below were added from a cargo-mutants run (WPM-T526); each fails under the mutant it names.

    /// `x == y` turned into `!=` gave every pair of different given names a full score.
    #[test]
    fn different_given_names_do_not_score_as_the_same() {
        let b = WorkerRecord::new()
            .with_given_name("Zoe")
            .with_family_name("Williams");
        let r = MatchingEngine::default().match_workers(&alice(), &b);
        assert!(r.breakdown.given_name.is_some_and(|s| s < 0.5), "{r:?}");
    }

    /// `||` turned into `&&` scored an address or a number held on one side only as a mismatch.
    #[test]
    fn an_email_or_phone_on_one_side_only_is_unknown() {
        let a = alice()
            .with_email("alice@example.com")
            .with_phone("+44 20 7946 0958");
        let r = MatchingEngine::default().match_workers(&a, &alice());
        assert_eq!(r.breakdown.email, None);
        assert_eq!(r.breakdown.phone, None);
        let r = MatchingEngine::default().match_workers(&alice(), &a);
        assert_eq!(r.breakdown.email, None);
        assert_eq!(r.breakdown.phone, None);
        assert_eq!(r.fields_compared, 3);
    }

    /// `> 0.0` turned into `>= 0.0` counted a field with weight zero as compared.
    #[test]
    fn a_field_with_weight_zero_is_not_counted() {
        let config = MatchConfig {
            weights: Weights {
                email: 0.0,
                ..Weights::default()
            },
            ..MatchConfig::default()
        };
        let a = alice().with_email("alice@example.com");
        let r = MatchingEngine::new(config)
            .expect("a valid configuration")
            .match_workers(&a, &a);
        assert_eq!(r.breakdown.email, Some(1.0));
        assert_eq!(r.fields_compared, 3);
    }

    /// `r > m` turned into `r >= m` refused a review threshold equal to the match threshold.
    #[test]
    fn a_review_threshold_equal_to_the_match_threshold_is_allowed() {
        let config = MatchConfig {
            match_threshold: 0.9,
            review_threshold: 0.9,
            ..MatchConfig::default()
        };
        assert_eq!(config.validate(), Ok(()));
    }

    /// Deleting a field from a preset fell back to the default value.
    #[test]
    fn the_presets_differ_from_the_default_where_they_say() {
        let strict = MatchConfig::strict();
        assert_eq!(
            (
                strict.match_threshold,
                strict.review_threshold,
                strict.min_fields,
                strict.use_nicknames
            ),
            (0.95, 0.85, 3, false)
        );
        let lenient = MatchConfig::lenient();
        assert_eq!(
            (lenient.match_threshold, lenient.review_threshold),
            (0.82, 0.60)
        );
        assert_eq!(strict.validate(), Ok(()));
        assert_eq!(lenient.validate(), Ok(()));
    }

    /// `config()` replaced with a default configuration.
    #[test]
    fn the_engine_reports_the_configuration_it_was_given() {
        let engine = MatchingEngine::new(MatchConfig::strict()).expect("a valid configuration");
        assert_eq!(engine.config(), &MatchConfig::strict());
    }

    #[test]
    fn weight_sum_overflow_is_refused() {
        let mut cfg = MatchConfig::default();
        cfg.weights.given_name = f64::MAX;
        cfg.weights.family_name = f64::MAX;
        assert!(matches!(
            cfg.validate().unwrap_err(),
            MatchError::BadWeight { field: "total", .. }
        ));
    }

    #[test]
    fn deterministic_worker_number_does_not_bypass_birth_date_disagreement() {
        let a = alice().with_worker_number("org:a", "1042");
        let b = dob(
            WorkerRecord::new()
                .with_given_name("Alice")
                .with_family_name("Williams"),
            1950,
            1,
            1,
        )
        .with_worker_number("org:a", "1042");
        let r = MatchingEngine::default().match_workers(&a, &b);
        assert_eq!(r.basis, Basis::WorkerNumber);
        assert_eq!(r.decision, Decision::Review);
    }

    #[test]
    fn conflicting_number_in_a_second_shared_org_caps_at_review() {
        let a = alice()
            .with_worker_number("org:a", "1042")
            .with_worker_number("org:b", "10");
        let b = alice()
            .with_worker_number("org:a", "1042")
            .with_worker_number("org:b", "20");
        let r = MatchingEngine::default().match_workers(&a, &b);
        assert_eq!(r.breakdown.worker_number, Some(false));
        assert_eq!(r.decision, Decision::Review);
    }

    #[test]
    fn wildly_different_birth_years_score_zero_not_half() {
        let a = Date::new(1950, 1, 1).unwrap();
        let b = Date::new(2005, 1, 1).unwrap();
        assert_eq!(date_of_birth(a, b), 0.0);
        // Single-digit typo or adjacent transposition in year still scores 0.5.
        assert_eq!(
            date_of_birth(
                Date::new(1980, 1, 1).unwrap(),
                Date::new(1989, 1, 1).unwrap()
            ),
            0.5
        );
        assert_eq!(
            date_of_birth(
                Date::new(1987, 1, 1).unwrap(),
                Date::new(1978, 1, 1).unwrap()
            ),
            0.5
        );
    }

    #[test]
    fn particle_only_surname_subset_does_not_score_as_full_subset_match() {
        let van_der_berg = WorkerRecord::new().with_family_name("van der Berg");
        let van_only = WorkerRecord::new().with_family_name("van");
        let van_der = WorkerRecord::new().with_family_name("van der");
        let berg = WorkerRecord::new().with_family_name("Berg");
        let jones = WorkerRecord::new().with_family_name("Jones");
        let smith_jones = WorkerRecord::new().with_family_name("Smith-Jones");

        assert!(family_name(&van_only, &van_der_berg).unwrap() < 0.9);
        assert!(family_name(&van_der, &van_der_berg).unwrap() < 0.9);
        assert_eq!(family_name(&berg, &van_der_berg), Some(0.9));
        assert_eq!(family_name(&jones, &smith_jones), Some(0.9));
    }

    #[test]
    fn covers_review_band_disagreements_ranking_ties_and_month_typos() {
        // Weighted score landing cleanly in the review band (no stable fact disagreement).
        let engine = MatchingEngine::default();
        let a = dob(
            WorkerRecord::new()
                .with_given_name("Alice")
                .with_family_name("Williams")
                .with_email("alice@example.org"),
            1984,
            5,
            12,
        );
        let b = dob(
            WorkerRecord::new()
                .with_given_name("Alice")
                .with_family_name("Williams")
                .with_email("bob@other.net"),
            1984,
            5,
            12,
        );
        let r = engine.match_workers(&a, &b);
        assert_eq!(r.breakdown.email, Some(0.0));
        assert_eq!(r.decision, Decision::Review);

        // Phone disagreement scores 0.0.
        let p_a = a.clone().with_phone("+447700900111");
        let p_b = b.clone().with_phone("+447700900222");
        assert_eq!(engine.match_workers(&p_a, &p_b).breakdown.phone, Some(0.0));

        // Two unscored candidates preserve input order in rank_one_to_many.
        let ranked = engine.rank_one_to_many(
            &WorkerRecord::new(),
            &[WorkerRecord::new(), WorkerRecord::new()],
        );
        assert_eq!(ranked[0].index, 0);
        assert_eq!(ranked[1].index, 1);

        // Single-digit month typo scores 0.5; non-adjacent two-digit year diff scores 0.0.
        assert_eq!(
            date_of_birth(
                Date::new(1984, 5, 12).unwrap(),
                Date::new(1984, 6, 12).unwrap()
            ),
            0.5
        );
        assert_eq!(
            date_of_birth(
                Date::new(1980, 5, 12).unwrap(),
                Date::new(1961, 5, 12).unwrap()
            ),
            0.0
        );
        assert!(!is_single_date_typo(99, 1000, 2));
    }

    #[test]
    fn covers_nicknames_override_punctuation_folding_and_invalid_new() {
        let engine = MatchingEngine::default();
        // with_nicknames is ignored when use_nicknames is false.
        let cfg = MatchConfig {
            use_nicknames: false,
            ..Default::default()
        };
        let no_nick = MatchingEngine::new(cfg)
            .unwrap()
            .with_nicknames(NicknameTable::english());
        let mike = dob(
            WorkerRecord::new()
                .with_given_name("Mike")
                .with_family_name("Williams"),
            1984,
            5,
            12,
        );
        let michael = dob(
            WorkerRecord::new()
                .with_given_name("Michael")
                .with_family_name("Williams"),
            1984,
            5,
            12,
        );
        assert!(
            no_nick
                .match_workers(&mike, &michael)
                .breakdown
                .given_name
                .unwrap()
                < 0.95
        );

        // Punctuation-only given_name, family_name, and worker_number fold to None on either side.
        let punct = WorkerRecord::new()
            .with_given_name("!!!")
            .with_family_name("---")
            .with_worker_number("org", "---");
        let plain = WorkerRecord::new()
            .with_given_name("Ada")
            .with_family_name("Lovelace")
            .with_worker_number("org", "E-1");
        let r1 = engine.match_workers(&punct, &plain);
        assert_eq!(r1.breakdown.given_name, None);
        assert_eq!(r1.breakdown.family_name, None);
        assert_eq!(r1.breakdown.worker_number, None);
        let r2 = engine.match_workers(&plain, &punct);
        assert_eq!(r2.breakdown.given_name, None);
        assert_eq!(r2.breakdown.family_name, None);
        assert_eq!(r2.breakdown.worker_number, None);

        // `MatchingEngine::new` surfaces invalid config errors; `with_nicknames` applies when enabled.
        assert!(
            MatchingEngine::new(MatchConfig {
                match_threshold: 2.0,
                ..Default::default()
            })
            .is_err()
        );
        let custom = MatchingEngine::default().with_nicknames(NicknameTable::empty());
        assert!(
            custom
                .match_workers(&mike, &michael)
                .breakdown
                .given_name
                .unwrap()
                < 0.95
        );
    }
}

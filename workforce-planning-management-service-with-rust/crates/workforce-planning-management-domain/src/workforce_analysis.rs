//! **Combined-dimension workforce analysis with complementary suppression**
//! (WPM-R256, WPM-D209), DB-free and clock-free.
//!
//! Accepts an allowlisted query of 1 to 3 dimensions, computes headcount, FTE, vacancy,
//! and optional cost (withheld whenever the caller may not read salaries), and applies
//! small-cell suppression ([`crate::suppression::visible`]) plus complementary
//! suppression ([`mod@withhold`]): no withheld cell or total is a linear combination of
//! the shown ones, and the people a shown total leaves in withheld cells are none or at
//! least the floor. A filtered answer is also checked against the same question asked
//! without the filter.
//!
//! **What this does not defend.** A reader can still narrow a withheld figure to a range.
//! Answers to different questions are not held together, apart from a filtered answer and
//! its unfiltered one: two different filters, another choice of dimensions, another date
//! or floor, or another report may be differenced by a person who keeps them.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::suppression;

mod withhold;

/// The most people a count can hold. A larger count is this: it is never under a floor, so it hides nothing by mistake.
const MOST_PEOPLE: usize = usize::MAX;

/// Two head counts added, up to [`MOST_PEOPLE`] (RCA-NONE-2).
fn add_people(a: usize, b: usize) -> usize {
    a.checked_add(b).unwrap_or(MOST_PEOPLE)
}
use withhold::{Figure as Sum, Held, withhold};

/// Maximum number of dimensions combined in one query (WPM-R256, WPM-D209).
pub const MAX_DIMENSIONS: usize = 3_usize;
/// Default small-group suppression threshold.
pub const DEFAULT_MIN_GROUP: usize = 10_usize;

/// Allowlisted analysis dimensions (WPM-R256).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dimension {
    /// Role profile / job role.
    Role,
    /// Job title.
    JobTitle,
    /// Pay band.
    Band,
    /// Pay point.
    PayPoint,
    /// Contracted FTE grouping (e.g. full-time / part-time).
    FteBand,
    /// Organizational unit or department.
    OrganizationalUnit,
    /// Cost centre code.
    CostCentre,
    /// Engagement basis (`permanent`, `fixed_term`, `contractor`, `intern`).
    EngagementBasis,
}

impl Dimension {
    /// Whether a post records this dimension. A post has a cost centre, a title and a grade; it has no role, organizational
    /// unit or engagement basis, so its vacancy cannot be placed under one.
    #[must_use]
    pub const fn carried_by_post(self) -> bool {
        !matches!(
            self,
            Self::Role | Self::OrganizationalUnit | Self::EngagementBasis
        )
    }

    /// Wire token.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Role => "role",
            Self::JobTitle => "job_title",
            Self::Band => "band",
            Self::PayPoint => "pay_point",
            Self::FteBand => "fte_band",
            Self::OrganizationalUnit => "organizational_unit",
            Self::CostCentre => "cost_centre",
            Self::EngagementBasis => "engagement_basis",
        }
    }
}

/// Allowlisted analysis measures (WPM-R256).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Measure {
    /// Number of people / posts in the cell.
    Headcount,
    /// Total FTE in hundredths (`100` = 1.00 FTE).
    Fte,
    /// Vacant FTE in hundredths.
    Vacancy,
    /// Annualized cost in minor units (withheld from callers who may not read salaries).
    Cost,
}

/// Basis used when computing the `Cost` measure (WPM-R256).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CostBasis {
    /// Derived from workers' recorded salaries.
    Salary,
    /// Derived from post grades on the configured pay scale.
    PostGrade,
}

/// Validated query shape (WPM-R256).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalysisQuery {
    /// 1 to 3 distinct dimensions.
    pub dimensions: Vec<Dimension>,
    /// 1 or more distinct measures.
    pub measures: Vec<Measure>,
    /// Basis for `Cost` (required when `Measure::Cost` is requested).
    pub cost_basis: Option<CostBasis>,
    /// Small-group threshold (defaults to [`DEFAULT_MIN_GROUP`], minimum 1).
    pub min_group: usize,
    /// Keep only the records with these dimension values.
    #[serde(default)]
    pub filters: BTreeMap<Dimension, String>,
    /// The posts given are not the posts of the date asked about, so vacancy (and the post-grade cost that includes it) is
    /// unknown.
    #[serde(default)]
    pub posts_undated: bool,
}

/// Validate an [`AnalysisQuery`]. Returns all problems found; empty means valid.
#[must_use]
pub fn validate_query(query: &AnalysisQuery) -> Vec<String> {
    let mut problems = Vec::new();
    if query.dimensions.is_empty() || query.dimensions.len() > MAX_DIMENSIONS {
        problems.push(format!(
            "dimensions must contain 1 to {MAX_DIMENSIONS} items"
        ));
    }
    let mut seen_dims = BTreeSet::new();
    for dim in &query.dimensions {
        if !seen_dims.insert(*dim) {
            problems.push(format!("duplicate dimension {}", dim.as_str()));
        }
    }
    if query.measures.is_empty() {
        problems.push("at least one measure is required".to_string());
    }
    let mut seen_measures = BTreeSet::new();
    for m in &query.measures {
        if !seen_measures.insert(*m) {
            problems.push("duplicate measure requested".to_string());
        }
    }
    if query.measures.contains(&Measure::Cost) && query.cost_basis.is_none() {
        problems.push("cost_basis is required when cost is requested".to_string());
    }
    if query.min_group == 0_usize {
        problems.push("min_group must be at least 1".to_string());
    }
    problems
}

/// One anonymized workforce record fed into combined-dimension analysis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkforceRecord {
    /// Role profile / job role (`None` -> `"unknown"`).
    pub role: Option<String>,
    /// Job title (`None` -> `"unknown"`).
    pub job_title: Option<String>,
    /// Pay band (`None` -> `"unknown"`).
    pub pay_band: Option<String>,
    /// Pay point (`None` -> `"unknown"`).
    pub pay_point: Option<String>,
    /// FTE category label (`None` -> `"unknown"`).
    pub fte_group: Option<String>,
    /// Organizational unit / department (`None` -> `"unknown"`).
    pub organizational_unit: Option<String>,
    /// Cost centre (`None` -> `"unknown"`).
    pub cost_centre: Option<String>,
    /// Engagement basis (`None` -> `"unknown"`).
    pub engagement_basis: Option<String>,
    /// Headcount contributed by this row (typically `1`, or `0` for an unfilled vacant seat).
    pub headcount: usize,
    /// Held FTE in hundredths.
    pub fte_centi: i64,
    /// Vacant FTE in hundredths (`None` when the holder's FTE is not recorded).
    pub vacancy_centi: Option<i64>,
    /// Annualized cost in minor units (`None` when uncosted / unknown).
    pub cost_minor: Option<i64>,
    /// ISO 4217 currency of `cost_minor`.
    pub currency: Option<String>,
}

impl WorkforceRecord {
    /// Resolve the value of `dim` for this record (`"unknown"` when absent or blank).
    #[must_use]
    pub fn value_of(&self, dim: Dimension) -> String {
        let raw = match dim {
            Dimension::Role => self.role.as_deref(),
            Dimension::JobTitle => self.job_title.as_deref(),
            Dimension::Band => self.pay_band.as_deref(),
            Dimension::PayPoint => self.pay_point.as_deref(),
            Dimension::FteBand => self.fte_group.as_deref(),
            Dimension::OrganizationalUnit => self.organizational_unit.as_deref(),
            Dimension::CostCentre => self.cost_centre.as_deref(),
            Dimension::EngagementBasis => self.engagement_basis.as_deref(),
        };
        raw.map(str::trim)
            .filter(|s| !s.is_empty())
            .map_or_else(|| "unknown".to_string(), ToString::to_string)
    }

    /// Whether this record satisfies every allowlisted dimension filter (case-insensitive trimmed match).
    #[must_use]
    pub fn matches_filters(&self, filters: &BTreeMap<Dimension, String>) -> bool {
        filters
            .iter()
            .all(|(dim, want)| self.value_of(*dim).eq_ignore_ascii_case(want.trim()))
    }
}

/// Derive prorated annual cost in minor units from a pay-scale grade (`scale`, `band`, optional 1-based `pay_point`)
/// and contracted `fte_percent` (`100` = 1.00 FTE). A grade with no recorded pay point is not costed: the point is unknown,
/// never the entry point (WPM-R255).
#[must_use]
pub fn post_grade_annual_minor(
    scale_id: Option<&str>,
    band_code: Option<&str>,
    pay_point: Option<i32>,
    fte_percent: i32,
) -> Option<i64> {
    if fte_percent < 0_i32 {
        return None;
    }
    let scale = crate::pay_scale::find(scale_id?.trim())?;
    let band = scale.band(band_code?.trim())?;
    // Points count from 1: none lower has an index.
    let idx = usize::try_from(pay_point?.checked_sub(1_i32)?).ok()?;
    let step = band.steps.get(idx)?;
    step.annual_minor
        .checked_mul(i64::from(fte_percent))?
        .checked_div(100_i64)
}

/// Visibility wrapper for any figure in an analysis cell or total.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Figure<T> {
    /// Shown value.
    Shown {
        /// The exact figure.
        value: T,
    },
    /// Withheld by small-group / complementary suppression or salary visibility.
    Withheld,
    /// Cannot be computed because an underlying value is unrecorded or overflowed.
    Unknown,
}

/// Suppressed measure values for one cell or marginal total.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CellMeasures {
    /// Headcount (present when `Measure::Headcount` requested).
    pub headcount: Option<Figure<usize>>,
    /// Held FTE in hundredths (present when `Measure::Fte` requested).
    pub fte_centi: Option<Figure<i64>>,
    /// Vacant FTE in hundredths (present when `Measure::Vacancy` requested).
    pub vacancy_centi: Option<Figure<i64>>,
    /// Cost in minor units (present when `Measure::Cost` requested; always `Withheld` if `!salary_visible`).
    pub cost_minor: Option<Figure<i64>>,
}

/// One cell in the output table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AnalysisCell {
    /// Dimension values in the order of `query.dimensions`.
    pub key: Vec<String>,
    /// True if suppressed (primary or complementary).
    pub suppressed: bool,
    /// Measure values.
    pub measures: CellMeasures,
}

/// One marginal subtotal over a subset of dimensions (`None` marks a summed-out axis).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MarginalTotal {
    /// Coordinate key with `None` on summed-out axes and `Some(value)` on fixed axes.
    pub key: Vec<Option<String>>,
    /// Suppressed measure values for this marginal.
    pub measures: CellMeasures,
}

/// Complete combined-dimension analysis table (WPM-R256, WPM-D209).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AnalysisTable {
    /// Dimensions requested.
    pub dimensions: Vec<Dimension>,
    /// Basis stated for cost (`None` when cost was not requested).
    pub cost_basis: Option<CostBasis>,
    /// Whether the caller was permitted to see salary/cost figures.
    pub salary_visible: bool,
    /// The currency of the cost figures (`None` when cost is not shown, or the salaries in scope use more than one).
    pub currency: Option<String>,
    /// Small-group threshold applied.
    pub min_group: usize,
    /// Cells in deterministic key order.
    pub cells: Vec<AnalysisCell>,
    /// All marginal subtotals (for 2D: row & column totals; for 3D: 2D faces & 1D lines).
    pub marginals: Vec<MarginalTotal>,
    /// Grand total across all cells.
    pub grand_total: CellMeasures,
}

#[derive(Debug, Clone, Default)]
struct Accum {
    headcount: Option<usize>,
    fte_centi: Option<i64>,
    vacancy_centi: Option<i64>,
    cost_minor: Option<i64>,
    has_unknown_cost: bool,
}

impl Accum {
    fn new_zero() -> Self {
        Self {
            headcount: Some(0_usize),
            fte_centi: Some(0_i64),
            vacancy_centi: Some(0_i64),
            cost_minor: Some(0_i64),
            has_unknown_cost: false,
        }
    }

    fn add_record(&mut self, rec: &WorkforceRecord) {
        self.headcount = self.headcount.and_then(|c| c.checked_add(rec.headcount));
        self.fte_centi = self.fte_centi.and_then(|f| f.checked_add(rec.fte_centi));
        self.vacancy_centi = self
            .vacancy_centi
            .zip(rec.vacancy_centi)
            .and_then(|(a, b)| a.checked_add(b));
        match rec.cost_minor {
            Some(c) => self.cost_minor = self.cost_minor.and_then(|s| s.checked_add(c)),
            None => self.has_unknown_cost = true,
        }
    }

    fn add_accum(&mut self, other: &Self) {
        self.headcount = self
            .headcount
            .zip(other.headcount)
            .and_then(|(a, b)| a.checked_add(b));
        self.fte_centi = self
            .fte_centi
            .zip(other.fte_centi)
            .and_then(|(a, b)| a.checked_add(b));
        self.vacancy_centi = self
            .vacancy_centi
            .zip(other.vacancy_centi)
            .and_then(|(a, b)| a.checked_add(b));
        if other.has_unknown_cost {
            self.has_unknown_cost = true;
        } else {
            self.cost_minor = self
                .cost_minor
                .zip(other.cost_minor)
                .and_then(|(a, b)| a.checked_add(b));
        }
    }

    fn to_measures(
        &self,
        query: &AnalysisQuery,
        suppressed: bool,
        salary_visible: bool,
    ) -> CellMeasures {
        let wants = |m: Measure| query.measures.contains(&m);
        let headcount = wants(Measure::Headcount).then(|| {
            if suppressed {
                Figure::Withheld
            } else {
                self.headcount
                    .map_or(Figure::Unknown, |v| Figure::Shown { value: v })
            }
        });
        let fte_centi = wants(Measure::Fte).then(|| {
            if suppressed {
                Figure::Withheld
            } else {
                self.fte_centi
                    .map_or(Figure::Unknown, |v| Figure::Shown { value: v })
            }
        });
        let vacancy_centi = wants(Measure::Vacancy).then(|| {
            if suppressed {
                Figure::Withheld
            } else {
                self.vacancy_centi
                    .map_or(Figure::Unknown, |v| Figure::Shown { value: v })
            }
        });
        let cost_minor = wants(Measure::Cost).then(|| {
            if suppressed || !salary_visible {
                Figure::Withheld
            } else if self.has_unknown_cost {
                Figure::Unknown
            } else {
                self.cost_minor
                    .map_or(Figure::Unknown, |v| Figure::Shown { value: v })
            }
        });
        CellMeasures {
            headcount,
            fte_centi,
            vacancy_centi,
            cost_minor,
        }
    }
}

/// Build every non-trivial marginal key pattern for a cell of dimension `d` (`1 <= d <= 3`).
/// A marginal pattern keeps at least 1 axis fixed and sums out at least 1 axis.
fn marginal_keys_for(key: &[String]) -> Vec<Vec<Option<String>>> {
    let d = key.len();
    if d <= 1_usize {
        return Vec::new();
    }
    let mut out = Vec::new();
    // Iterate bitmasks `1 .. (1 << d) - 1`: bit `i` set means axis `i` is kept fixed.
    let Some(shift) = u32::try_from(d).ok() else {
        return Vec::new();
    };
    let Some(limit) = 1_usize.checked_shl(shift) else {
        return Vec::new();
    };
    let Some(full) = limit.checked_sub(1_usize) else {
        return Vec::new();
    };
    for mask in 1_usize..full {
        let mut pat = Vec::with_capacity(d);
        for (i, val) in key.iter().enumerate() {
            let bit = 1_usize
                .checked_shl(u32::try_from(i).unwrap_or(0_u32))
                .unwrap_or(0_usize);
            if (mask & bit) != 0_usize {
                pat.push(Some(val.clone()));
            } else {
                pat.push(None);
            }
        }
        out.push(pat);
    }
    out
}

fn aggregate_cells(
    query: &AnalysisQuery,
    records: &[&WorkforceRecord],
) -> (Vec<Vec<String>>, Vec<Accum>) {
    let mut cell_map: BTreeMap<Vec<String>, Accum> = BTreeMap::new();
    for rec in records {
        let key: Vec<String> = query.dimensions.iter().map(|d| rec.value_of(*d)).collect();
        cell_map
            .entry(key)
            .or_insert_with(Accum::new_zero)
            .add_record(rec);
    }
    let keys: Vec<Vec<String>> = cell_map.keys().cloned().collect();
    let accums: Vec<Accum> = cell_map.into_values().collect();
    (keys, accums)
}

/// The currency every cost figure in `records` is in: `Ok(None)` when nothing is costed, `Err(())` when they differ or one
/// is not recorded. A zero cost is in every currency.
fn currency_of(records: &[&WorkforceRecord]) -> Result<Option<String>, ()> {
    let seen: BTreeSet<Option<&str>> = records
        .iter()
        .filter(|r| r.cost_minor.is_some_and(|c| c != 0_i64))
        .map(|r| r.currency.as_deref())
        .collect();
    match (seen.len(), seen.first()) {
        (0_usize, _) => Ok(None),
        (1_usize, Some(Some(one))) => Ok(Some((*one).to_string())),
        _ => Err(()),
    }
}

/// Whether the vacancy of the figure with these fixed values cannot be said: a post that may belong to it does not record
/// one of the dimensions the figure (or the filter) asks about.
fn unplaced(query: &AnalysisQuery, key: &[Option<&str>], records: &[WorkforceRecord]) -> bool {
    let fixed = || {
        query
            .dimensions
            .iter()
            .zip(key)
            .filter_map(|(d, v)| v.map(|v| (*d, v)))
    };
    let asks_of_no_post = fixed()
        .chain(query.filters.iter().map(|(d, v)| (*d, v.trim())))
        .any(|(d, v)| !d.carried_by_post() && !v.eq_ignore_ascii_case("unknown"));
    asks_of_no_post
        && records
            .iter()
            .filter(|r| r.headcount == 0_usize)
            .any(|post| {
                fixed().all(|(d, v)| !d.carried_by_post() || post.value_of(d) == v)
                    && query.filters.iter().all(|(d, v)| {
                        !d.carried_by_post() || post.value_of(*d).eq_ignore_ascii_case(v.trim())
                    })
            })
}

/// The cells, marginals and grand total of one table over `atoms`, the smallest groups of people the question can tell apart.
/// Each figure is its key pattern and the atoms it sums; cells first (in key order), then marginals, then the grand total.
fn figures_of(keys: &[Vec<String>]) -> (Vec<Vec<Option<String>>>, Vec<Vec<usize>>) {
    let mut marginals: BTreeMap<Vec<Option<String>>, Vec<usize>> = BTreeMap::new();
    for (idx, key) in keys.iter().enumerate() {
        for pat in marginal_keys_for(key) {
            marginals.entry(pat).or_default().push(idx);
        }
    }
    let mut patterns: Vec<Vec<Option<String>>> = keys
        .iter()
        .map(|k| k.iter().cloned().map(Some).collect())
        .collect();
    let mut members: Vec<Vec<usize>> = (0_usize..keys.len()).map(|i| vec![i]).collect();
    for (pat, inside) in marginals {
        patterns.push(pat);
        members.push(inside);
    }
    patterns.push(vec![None; keys.first().map_or(0_usize, Vec::len)]);
    members.push((0_usize..keys.len()).collect());
    (patterns, members)
}

/// Which figures of the filtered table may be shown, so that neither it, nor it together with the unfiltered table of the same
/// question, gives a withheld figure or a small filtered-out group. `records` are all the records, `keys` the filtered cells.
fn shown_under_filter(
    query: &AnalysisQuery,
    records: &[WorkforceRecord],
    keys: &[Vec<String>],
    patterns: &[Vec<Option<String>>],
) -> Vec<bool> {
    // One atom for the people of each unfiltered cell who match the filter, and one for those who do not.
    let mut heads: BTreeMap<(Vec<String>, bool), usize> = BTreeMap::new();
    for rec in records {
        let key: Vec<String> = query.dimensions.iter().map(|d| rec.value_of(*d)).collect();
        let entry = heads
            .entry((key, rec.matches_filters(&query.filters)))
            .or_insert(0_usize);
        *entry = add_people(*entry, rec.headcount);
    }
    let atoms: Vec<(Vec<String>, bool)> = heads.keys().cloned().collect();
    let sizes: Vec<usize> = heads.into_values().collect();
    let within = |pattern: &[Option<String>], inside: Option<bool>| -> Vec<usize> {
        atoms
            .iter()
            .enumerate()
            .filter(|(_, (key, matched))| {
                inside.is_none_or(|want| *matched == want)
                    && key
                        .iter()
                        .zip(pattern)
                        .all(|(k, p)| p.as_ref().is_none_or(|p| p == k))
            })
            .map(|(i, _)| i)
            .collect()
    };

    let mut unfiltered_keys: Vec<Vec<String>> = atoms.iter().map(|(k, _)| k.clone()).collect();
    unfiltered_keys.dedup();
    let (unfiltered, _) = figures_of(&unfiltered_keys);
    let mut figures: Vec<Sum> = unfiltered
        .iter()
        .enumerate()
        .map(|(i, p)| Sum::new(within(p, None), i < unfiltered_keys.len()))
        .collect();
    withhold(&sizes, &mut figures, &[], query.min_group);
    // The unfiltered answer is as anyone may ask for it: fixed. What it withholds stays protected.
    let mut protected: Vec<Vec<usize>> = Vec::new();
    for figure in &mut figures {
        figure.held = Held::Given;
        if !figure.shown {
            protected.push(figure.atoms.clone());
        }
    }
    for pattern in &unfiltered {
        let out = within(pattern, Some(false));
        let people = out
            .iter()
            .filter_map(|&i| sizes.get(i))
            .fold(0_usize, |sum, n| add_people(sum, *n));
        if !suppression::visible(people, query.min_group) {
            protected.push(out);
        }
    }
    let fixed = figures.len();
    figures.extend(
        patterns
            .iter()
            .enumerate()
            .map(|(i, p)| Sum::new(within(p, Some(true)), i < keys.len())),
    );
    withhold(&sizes, &mut figures, &protected, query.min_group);
    figures.iter().skip(fixed).map(|f| f.shown).collect()
}

/// Run combined-dimension workforce analysis with complementary suppression (WPM-R256, WPM-D209).
///
/// # Errors
/// Returns validation errors if `query` is invalid.
pub fn analyze(
    query: &AnalysisQuery,
    records: &[WorkforceRecord],
    salary_visible: bool,
) -> Result<AnalysisTable, Vec<String>> {
    let problems = validate_query(query);
    if !problems.is_empty() {
        return Err(problems);
    }

    let in_scope: Vec<&WorkforceRecord> = records
        .iter()
        .filter(|r| r.matches_filters(&query.filters))
        .collect();
    let (keys, accums) = aggregate_cells(query, &in_scope);
    let cell_count = keys.len();
    let (patterns, members) = figures_of(&keys);
    let sums: Vec<Accum> = members
        .iter()
        .map(|inside| {
            let mut sum = Accum::new_zero();
            for a in inside.iter().filter_map(|&i| accums.get(i)) {
                sum.add_accum(a);
            }
            sum
        })
        .collect();

    let shown: Vec<bool> = if query.filters.is_empty() {
        let sizes: Vec<usize> = accums
            .iter()
            .map(|a| a.headcount.unwrap_or(usize::MAX))
            .collect();
        let mut figures: Vec<Sum> = members
            .into_iter()
            .enumerate()
            .map(|(i, inside)| Sum::new(inside, i < cell_count))
            .collect();
        withhold(&sizes, &mut figures, &[], query.min_group);
        figures.iter().map(|f| f.shown).collect()
    } else {
        shown_under_filter(query, records, &keys, &patterns)
    };

    let costed = salary_visible && query.measures.contains(&Measure::Cost);
    let currency = if costed {
        currency_of(&in_scope)
    } else {
        Ok(None)
    };
    let with_posts = query.measures.contains(&Measure::Vacancy);
    let measures: Vec<CellMeasures> = patterns
        .iter()
        .zip(&sums)
        .zip(&shown)
        .map(|((pattern, sum), &shown)| {
            let mut out = sum.to_measures(query, !shown, salary_visible);
            let key: Vec<Option<&str>> = pattern.iter().map(Option::as_deref).collect();
            let no_vacancy = with_posts && (query.posts_undated || unplaced(query, &key, records));
            if no_vacancy && shown {
                out.vacancy_centi = out.vacancy_centi.map(|_| Figure::Unknown);
            }
            let no_cost =
                currency.is_err() || (no_vacancy && query.cost_basis == Some(CostBasis::PostGrade));
            if no_cost && shown && salary_visible {
                out.cost_minor = out.cost_minor.map(|_| Figure::Unknown);
            }
            out
        })
        .collect();

    let mut figures = measures.into_iter().zip(patterns).zip(shown);
    let cells: Vec<AnalysisCell> = figures
        .by_ref()
        .take(cell_count)
        .zip(keys)
        .map(|(((measures, _), shown), key)| AnalysisCell {
            key,
            suppressed: !shown,
            measures,
        })
        .collect();
    let mut marginals: Vec<MarginalTotal> = figures
        .map(|((measures, key), _)| MarginalTotal { key, measures })
        .collect();
    // The last figure is the grand total.
    let grand_total = marginals.pop().map_or_else(
        || Accum::new_zero().to_measures(query, false, salary_visible),
        |m| m.measures,
    );

    Ok(AnalysisTable {
        dimensions: query.dimensions.clone(),
        cost_basis: query
            .measures
            .contains(&Measure::Cost)
            .then_some(query.cost_basis)
            .flatten(),
        salary_visible,
        currency: currency.ok().flatten(),
        min_group: query.min_group,
        cells,
        marginals,
        grand_total,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(unit: &str, band: &str, basis: &str, n: usize, cost: Option<i64>) -> WorkforceRecord {
        WorkforceRecord {
            role: None,
            job_title: None,
            pay_band: Some(band.to_string()),
            pay_point: None,
            fte_group: None,
            organizational_unit: Some(unit.to_string()),
            cost_centre: None,
            engagement_basis: Some(basis.to_string()),
            headcount: n,
            fte_centi: i64::try_from(n).unwrap() * 100,
            vacancy_centi: Some(0),
            cost_minor: cost,
            currency: Some("GBP".to_string()),
        }
    }

    #[test]
    fn query_validation_enforces_up_to_three_unique_dimensions_and_cost_basis() {
        let too_many = AnalysisQuery {
            dimensions: vec![
                Dimension::Role,
                Dimension::Band,
                Dimension::CostCentre,
                Dimension::EngagementBasis,
            ],
            measures: vec![Measure::Headcount, Measure::Cost],
            cost_basis: None,
            min_group: 0,
            filters: BTreeMap::new(),
            posts_undated: false,
        };
        let errs = validate_query(&too_many);
        assert!(errs.iter().any(|e| e.contains("1 to 3")));
        assert!(errs.iter().any(|e| e.contains("cost_basis")));
        assert!(errs.iter().any(|e| e.contains("min_group")));

        let dup = AnalysisQuery {
            dimensions: vec![Dimension::Band, Dimension::Band],
            measures: vec![Measure::Headcount],
            cost_basis: None,
            min_group: 10,
            filters: BTreeMap::new(),
            posts_undated: false,
        };
        assert!(
            validate_query(&dup)
                .iter()
                .any(|e| e.contains("duplicate dimension"))
        );
    }

    #[test]
    fn cost_is_withheld_for_non_salary_callers_and_shown_with_basis_for_salary_callers() {
        let query = AnalysisQuery {
            dimensions: vec![Dimension::OrganizationalUnit],
            measures: vec![Measure::Headcount, Measure::Fte, Measure::Cost],
            cost_basis: Some(CostBasis::Salary),
            min_group: 5,
            filters: BTreeMap::new(),
            posts_undated: false,
        };
        let records = vec![rec("Wards", "5", "permanent", 12, Some(36_000_000))];

        let masked = analyze(&query, &records, false).expect("masked");
        assert_eq!(
            masked.cells[0].measures.headcount,
            Some(Figure::Shown { value: 12 })
        );
        assert_eq!(masked.cells[0].measures.cost_minor, Some(Figure::Withheld));
        assert_eq!(masked.grand_total.cost_minor, Some(Figure::Withheld));

        let visible = analyze(&query, &records, true).expect("visible");
        assert_eq!(visible.cost_basis, Some(CostBasis::Salary));
        assert_eq!(
            visible.cells[0].measures.cost_minor,
            Some(Figure::Shown { value: 36_000_000 })
        );
        assert_eq!(
            visible.grand_total.cost_minor,
            Some(Figure::Shown { value: 36_000_000 })
        );
    }

    /// Verify the core complementary-suppression invariant on any table:
    /// 1. Every small cell (`1..min_group`) is suppressed.
    /// 2. No shown marginal total or grand total has exactly 1 suppressed cell
    ///    (so no withheld cell is derivable by subtraction from shown cells and totals).
    fn assert_no_derivable_cell(table: &AnalysisTable, min_group: usize) {
        // Check grand total.
        if matches!(table.grand_total.headcount, Some(Figure::Shown { .. })) {
            let hidden = table.cells.iter().filter(|c| c.suppressed).count();
            assert_ne!(
                hidden, 1,
                "grand total shown with exactly 1 hidden cell: {table:?}"
            );
        }
        // Check every marginal total.
        for marginal in &table.marginals {
            if !matches!(marginal.measures.headcount, Some(Figure::Shown { .. })) {
                continue;
            }
            let hidden_in_slice = table
                .cells
                .iter()
                .filter(|cell| {
                    cell.key
                        .iter()
                        .zip(&marginal.key)
                        .all(|(cv, mv)| mv.as_ref().is_none_or(|m| m == cv))
                })
                .filter(|c| c.suppressed)
                .count();
            assert_ne!(
                hidden_in_slice, 1,
                "marginal {:?} shown with exactly 1 hidden cell",
                marginal.key
            );
        }
        // Check no shown cell violates the small-group floor.
        for cell in &table.cells {
            if let Some(Figure::Shown { value }) = cell.measures.headcount {
                assert!(
                    suppression::visible(value, min_group),
                    "cell {:?} leaked small count {value}",
                    cell.key
                );
            }
        }
    }

    #[test]
    fn exhaustive_2d_tables_never_allow_deriving_a_withheld_cell_from_marginals() {
        let query = AnalysisQuery {
            dimensions: vec![Dimension::OrganizationalUnit, Dimension::Band],
            measures: vec![Measure::Headcount, Measure::Fte],
            cost_basis: None,
            min_group: 5,
            filters: BTreeMap::new(),
            posts_undated: false,
        };
        // Exhaustively test every 2x2 table over representative counts {0, 1, 3, 5, 10, 20}: 6^4 = 1,296 tables.
        let vals = [0_usize, 1, 3, 5, 10, 20];
        for &a in &vals {
            for &b in &vals {
                for &c in &vals {
                    for &d in &vals {
                        let records = vec![
                            rec("U1", "B1", "permanent", a, None),
                            rec("U1", "B2", "permanent", b, None),
                            rec("U2", "B1", "permanent", c, None),
                            rec("U2", "B2", "permanent", d, None),
                        ];
                        let table = analyze(&query, &records, false).expect("2d analysis");
                        assert_no_derivable_cell(&table, 5);
                    }
                }
            }
        }
    }

    #[test]
    fn three_dimensional_complementary_suppression_protects_all_faces_and_lines() {
        let query = AnalysisQuery {
            dimensions: vec![
                Dimension::OrganizationalUnit,
                Dimension::Band,
                Dimension::EngagementBasis,
            ],
            measures: vec![Measure::Headcount, Measure::Cost],
            cost_basis: Some(CostBasis::PostGrade),
            min_group: 10,
            filters: BTreeMap::new(),
            posts_undated: false,
        };
        // 2x2x2 cube with a single small cell (3) in ("U1", "B1", "contractor"):
        // must cascade complementary suppression so NO 2D face, 1D line, or grand total leaves 1 hidden cell.
        let records = vec![
            rec("U1", "B1", "contractor", 3, Some(100)),
            rec("U1", "B1", "permanent", 12, Some(200)),
            rec("U1", "B2", "contractor", 15, Some(300)),
            rec("U1", "B2", "permanent", 20, Some(400)),
            rec("U2", "B1", "contractor", 14, Some(500)),
            rec("U2", "B1", "permanent", 18, Some(600)),
            rec("U2", "B2", "contractor", 16, Some(700)),
            rec("U2", "B2", "permanent", 25, Some(800)),
        ];
        let table = analyze(&query, &records, true).expect("3d analysis");
        assert_no_derivable_cell(&table, 10);
        // The small cell itself is suppressed, and at least 7 other cells or marginals protect it.
        assert!(table.cells[0].suppressed);
        assert_eq!(table.cells[0].measures.cost_minor, Some(Figure::Withheld));
    }

    #[test]
    fn filters_and_post_grade_cost_proration_work() {
        let sample = rec("Nursing", "5", "permanent", 1, Some(3_000_000));
        let mut filters = BTreeMap::new();
        filters.insert(Dimension::OrganizationalUnit, " nursing ".to_string());
        filters.insert(Dimension::Band, "5".to_string());
        assert!(sample.matches_filters(&filters));
        filters.insert(Dimension::EngagementBasis, "contractor".to_string());
        assert!(!sample.matches_filters(&filters));

        let full = post_grade_annual_minor(Some("national-2026-27"), Some("5"), Some(1), 100)
            .expect("band 5 step 1 exists");
        let half = post_grade_annual_minor(Some("national-2026-27"), Some("5"), Some(1), 50)
            .expect("50% prorated");
        assert_eq!(half, full / 2);
        assert_eq!(
            post_grade_annual_minor(Some("national-2026-27"), Some("5"), Some(0), 100),
            None
        );
        assert_eq!(
            post_grade_annual_minor(Some("national-2026-27"), Some("5"), Some(1), -10),
            None
        );
    }

    /// Whether `target` is a linear combination of `rows` (the figures a reader is shown), over the reals.
    fn determined(rows: &[Vec<f64>], target: &[f64]) -> bool {
        fn rank(mut m: Vec<Vec<f64>>) -> usize {
            let cols = m.first().map_or(0, Vec::len);
            let mut r = 0;
            for c in 0..cols {
                let Some(p) = (r..m.len()).max_by(|&a, &b| m[a][c].abs().total_cmp(&m[b][c].abs()))
                else {
                    break;
                };
                if m[p][c].abs() < 1e-9 {
                    continue;
                }
                m.swap(r, p);
                for i in r + 1..m.len() {
                    let f = m[i][c] / m[r][c];
                    for j in c..cols {
                        m[i][j] -= f * m[r][j];
                    }
                }
                r += 1;
            }
            r
        }
        let mut with = rows.to_vec();
        with.push(target.to_vec());
        rank(with) == rank(rows.to_vec())
    }

    /// No withheld cell or total is determined by the shown ones, and the people left over in each shown total (those in
    /// no shown cell) are none or at least the floor.
    fn assert_nothing_withheld_is_determined(table: &AnalysisTable, heads: &[usize], floor: usize) {
        let shown = |f: &CellMeasures| matches!(f.headcount, Some(Figure::Shown { .. }));
        let vector = |key: &[Option<String>]| -> Vec<f64> {
            table
                .cells
                .iter()
                .map(|cell| {
                    let inside = cell
                        .key
                        .iter()
                        .zip(key)
                        .all(|(c, m)| m.as_ref().is_none_or(|m| m == c));
                    if inside { 1.0 } else { 0.0 }
                })
                .collect()
        };
        let n = table.cells.len();
        let unit =
            |i: usize| -> Vec<f64> { (0..n).map(|j| if i == j { 1.0 } else { 0.0 }).collect() };
        let mut totals: Vec<(Vec<f64>, bool, String)> = table
            .marginals
            .iter()
            .map(|m| (vector(&m.key), shown(&m.measures), format!("{:?}", m.key)))
            .collect();
        totals.push((vec![1.0; n], shown(&table.grand_total), "grand".to_string()));
        let mut rows: Vec<Vec<f64>> = Vec::new();
        for (i, cell) in table.cells.iter().enumerate() {
            if !cell.suppressed {
                rows.push(unit(i));
            }
        }
        rows.extend(totals.iter().filter(|t| t.1).map(|t| t.0.clone()));
        for (i, cell) in table.cells.iter().enumerate() {
            if cell.suppressed {
                assert!(
                    !determined(&rows, &unit(i)),
                    "withheld cell {:?} ({} people) is determined: {table:?}",
                    cell.key,
                    heads[i]
                );
            }
        }
        for (v, is_shown, name) in &totals {
            if *is_shown {
                let beyond: usize = table
                    .cells
                    .iter()
                    .enumerate()
                    .filter(|(i, c)| c.suppressed && v[*i] > 0.0)
                    .map(|(i, _)| heads[i])
                    .try_fold(0_usize, usize::checked_add)
                    .expect("small");
                assert!(
                    suppression::visible(beyond, floor),
                    "total {name} leaves {beyond} people in withheld cells: {table:?}"
                );
            } else {
                assert!(
                    !determined(&rows, v),
                    "withheld total {name} is determined: {table:?}"
                );
            }
        }
    }

    /// Run a table of `(unit, band, basis, people)` and check nothing withheld can be worked out.
    fn check_table(dimensions: &[Dimension], counts: &[(&str, &str, &str, usize)], floor: usize) {
        let records: Vec<WorkforceRecord> = counts
            .iter()
            .filter(|c| c.3 > 0)
            .map(|c| rec(c.0, c.1, c.2, c.3, None))
            .collect();
        let q = AnalysisQuery {
            dimensions: dimensions.to_vec(),
            measures: vec![Measure::Headcount],
            cost_basis: None,
            min_group: floor,
            filters: BTreeMap::new(),
            posts_undated: false,
        };
        let table = analyze(&q, &records, false).expect("analysis");
        let heads: Vec<usize> = table
            .cells
            .iter()
            .map(|cell| {
                records
                    .iter()
                    .filter(|r| {
                        dimensions
                            .iter()
                            .zip(&cell.key)
                            .all(|(d, v)| &r.value_of(*d) == v)
                    })
                    .map(|r| r.headcount)
                    .try_fold(0_usize, usize::checked_add)
                    .expect("small")
            })
            .collect();
        assert_nothing_withheld_is_determined(&table, &heads, floor);
    }

    #[test]
    fn a_total_of_withheld_cells_does_not_give_one_of_them() {
        check_table(
            &[Dimension::OrganizationalUnit, Dimension::EngagementBasis],
            &[
                ("Finance", "B1", "permanent", 20),
                ("Nursing", "B1", "permanent", 2),
                ("Nursing", "B1", "contractor", 1),
            ],
            10,
        );
    }

    #[test]
    fn no_withheld_figure_is_determined_over_exhaustive_small_tables() {
        let two = [Dimension::OrganizationalUnit, Dimension::Band];
        let vals = [0_usize, 1, 3, 5, 10, 20];
        for n in 0..6_usize.pow(4) {
            let v = |i: u32| vals[n / 6_usize.pow(i) % 6];
            check_table(
                &two,
                &[
                    ("U1", "B1", "p", v(0)),
                    ("U1", "B2", "p", v(1)),
                    ("U2", "B1", "p", v(2)),
                    ("U2", "B2", "p", v(3)),
                ],
                5,
            );
        }
        let vals = [0_usize, 1, 3, 12];
        for n in 0..4_usize.pow(6) {
            let v = |i: u32| vals[n / 4_usize.pow(i) % 4];
            check_table(
                &two,
                &[
                    ("U1", "B1", "p", v(0)),
                    ("U1", "B2", "p", v(1)),
                    ("U2", "B1", "p", v(2)),
                    ("U2", "B2", "p", v(3)),
                    ("U3", "B1", "p", v(4)),
                    ("U3", "B2", "p", v(5)),
                ],
                10,
            );
        }
        let three = [
            Dimension::OrganizationalUnit,
            Dimension::Band,
            Dimension::EngagementBasis,
        ];
        let vals = [0_usize, 2, 12];
        for n in 0..3_usize.pow(8) {
            let v = |i: u32| vals[n / 3_usize.pow(i) % 3];
            check_table(
                &three,
                &[
                    ("U1", "B1", "c", v(0)),
                    ("U1", "B1", "p", v(1)),
                    ("U1", "B2", "c", v(2)),
                    ("U1", "B2", "p", v(3)),
                    ("U2", "B1", "c", v(4)),
                    ("U2", "B1", "p", v(5)),
                    ("U2", "B2", "c", v(6)),
                    ("U2", "B2", "p", v(7)),
                ],
                10,
            );
        }
    }

    /// The unfiltered and the filtered answer to one question, read together.
    fn check_filtered(counts: &[(&str, &str, usize)], floor: usize) {
        let records: Vec<WorkforceRecord> = counts
            .iter()
            .filter(|c| c.2 > 0)
            .map(|c| rec(c.0, "B1", c.1, c.2, None))
            .collect();
        let mut q = AnalysisQuery {
            dimensions: vec![Dimension::OrganizationalUnit],
            measures: vec![Measure::Headcount],
            cost_basis: None,
            min_group: floor,
            filters: BTreeMap::new(),
            posts_undated: false,
        };
        let all = analyze(&q, &records, false).expect("unfiltered");
        q.filters
            .insert(Dimension::EngagementBasis, "permanent".to_string());
        let some = analyze(&q, &records, false).expect("filtered");
        // Atoms: the permanent and the other people of each unit.
        let atoms: Vec<(String, bool, usize)> = counts
            .iter()
            .filter(|c| c.2 > 0)
            .map(|c| (c.0.to_string(), c.1 == "permanent", c.2))
            .collect();
        let vector = |unit: Option<&str>, permanent: Option<bool>| -> Vec<f64> {
            atoms
                .iter()
                .map(|(u, p, _)| {
                    let inside = unit.is_none_or(|w| w == u) && permanent.is_none_or(|w| w == *p);
                    if inside { 1.0 } else { 0.0 }
                })
                .collect()
        };
        let shown = |f: &CellMeasures| matches!(f.headcount, Some(Figure::Shown { .. }));
        let mut rows = Vec::new();
        let mut withheld = Vec::new();
        let figures_of = |table: &AnalysisTable, permanent: Option<bool>| {
            table
                .cells
                .iter()
                .map(|c| (Some(c.key[0].as_str()), &c.measures))
                .chain(std::iter::once((None, &table.grand_total)))
                .map(|(unit, measures)| (vector(unit, permanent), shown(measures)))
                .collect::<Vec<_>>()
        };
        let (mut public, mut mine) = (Vec::new(), Vec::new());
        for (v, is_shown) in figures_of(&all, None) {
            if is_shown {
                public.push(v);
            } else {
                withheld.push(v);
            }
        }
        for (v, is_shown) in figures_of(&some, Some(true)) {
            if is_shown {
                mine.push(v);
            } else if !determined(&public, &v) {
                withheld.push(v);
            }
        }
        // A shown grand total leaves none, or at least the floor, in the withheld cells, unless the unfiltered table says it.
        let total = vector(None, Some(true));
        if shown(&some.grand_total) && !determined(&public, &total) {
            let left: usize = atoms
                .iter()
                .filter(|a| a.1 && some.cells.iter().any(|c| c.suppressed && c.key[0] == a.0))
                .map(|a| a.2)
                .try_fold(0_usize, usize::checked_add)
                .expect("small");
            assert!(
                suppression::visible(left, floor),
                "the total leaves {left} for {counts:?}: {some:?}"
            );
        }
        rows.extend(public.iter().cloned());
        rows.extend(mine);
        for unit in [Some("U1"), Some("U2"), Some("U3"), None] {
            let out = vector(unit, Some(false));
            let people: usize = out
                .iter()
                .zip(&atoms)
                .filter(|(x, _)| **x > 0.0)
                .map(|(_, a)| a.2)
                .try_fold(0_usize, usize::checked_add)
                .expect("small");
            if !suppression::visible(people, floor) {
                withheld.push(out);
            }
        }
        for target in withheld {
            if target.iter().all(|x| *x == 0.0) {
                continue;
            }
            assert!(
                !determined(&rows, &target),
                "{target:?} is determined for {counts:?}: {all:?} / {some:?}"
            );
        }
    }

    #[test]
    fn a_filtered_answer_gives_nothing_the_unfiltered_one_withholds() {
        let vals = [0_usize, 3, 12, 40];
        for n in 0..4_usize.pow(6) {
            let v = |i: u32| vals[n / 4_usize.pow(i) % 4];
            check_filtered(
                &[
                    ("U1", "permanent", v(0)),
                    ("U1", "contractor", v(1)),
                    ("U2", "permanent", v(2)),
                    ("U2", "contractor", v(3)),
                    ("U3", "permanent", v(4)),
                    ("U3", "contractor", v(5)),
                ],
                10,
            );
        }
    }

    #[test]
    fn a_grade_with_no_salary_currency_or_two_makes_cost_unknown() {
        let q = AnalysisQuery {
            dimensions: vec![Dimension::OrganizationalUnit],
            measures: vec![Measure::Cost],
            cost_basis: Some(CostBasis::Salary),
            min_group: 5,
            filters: BTreeMap::new(),
            posts_undated: false,
        };
        let mut records = vec![
            rec("A", "5", "permanent", 12, Some(100)),
            rec("B", "5", "permanent", 12, Some(200)),
        ];
        let one = analyze(&q, &records, true).expect("one");
        assert_eq!(one.currency.as_deref(), Some("GBP"));
        assert_eq!(
            one.grand_total.cost_minor,
            Some(Figure::Shown { value: 300 })
        );
        records[1].currency = Some("JPY".to_string());
        let two = analyze(&q, &records, true).expect("two");
        assert_eq!(two.currency, None);
        assert_eq!(two.grand_total.cost_minor, Some(Figure::Unknown));
        records[1].currency = None;
        let unrecorded = analyze(&q, &records, true).expect("unrecorded");
        assert_eq!(unrecorded.grand_total.cost_minor, Some(Figure::Unknown));
    }

    #[test]
    fn an_unrecorded_pay_point_is_not_costed() {
        assert_eq!(
            post_grade_annual_minor(Some("national-2026-27"), Some("5"), None, 100),
            None
        );
    }
    #[test]
    fn one_small_cell_costs_its_rectangle_and_no_more() {
        let records: Vec<WorkforceRecord> = [
            ("Nursing", "permanent", 12),
            ("Finance", "permanent", 11),
            ("Nursing", "contractor", 3),
            ("Finance", "contractor", 12),
            ("Operations", "permanent", 15),
        ]
        .iter()
        .map(|c| rec(c.0, "B1", c.1, c.2, None))
        .collect();
        let q = AnalysisQuery {
            dimensions: vec![Dimension::OrganizationalUnit, Dimension::EngagementBasis],
            measures: vec![Measure::Headcount],
            cost_basis: None,
            min_group: 10,
            filters: BTreeMap::new(),
            posts_undated: false,
        };
        let table = analyze(&q, &records, false).expect("analysis");
        let shown: Vec<&Vec<String>> = table
            .cells
            .iter()
            .filter(|c| !c.suppressed)
            .map(|c| &c.key)
            .collect();
        assert_eq!(
            shown,
            [&vec!["Operations".to_string(), "permanent".to_string()]],
            "{table:?}"
        );
    }

    const ALL_DIMENSIONS: [Dimension; 8] = [
        Dimension::Role,
        Dimension::JobTitle,
        Dimension::Band,
        Dimension::PayPoint,
        Dimension::FteBand,
        Dimension::OrganizationalUnit,
        Dimension::CostCentre,
        Dimension::EngagementBasis,
    ];

    fn plain(dimensions: Vec<Dimension>, measures: Vec<Measure>) -> AnalysisQuery {
        AnalysisQuery {
            dimensions,
            measures,
            cost_basis: Some(CostBasis::PostGrade),
            min_group: 1,
            filters: BTreeMap::new(),
            posts_undated: false,
        }
    }

    #[test]
    fn each_dimension_has_its_wire_token_and_reads_its_own_field() {
        let record = WorkforceRecord {
            role: Some("role".to_string()),
            job_title: Some("job_title".to_string()),
            pay_band: Some("band".to_string()),
            pay_point: Some("pay_point".to_string()),
            fte_group: Some("fte_band".to_string()),
            organizational_unit: Some("organizational_unit".to_string()),
            cost_centre: Some("cost_centre".to_string()),
            engagement_basis: Some("engagement_basis".to_string()),
            ..rec("x", "x", "x", 1, None)
        };
        for dim in ALL_DIMENSIONS {
            assert_eq!(record.value_of(dim), dim.as_str());
            assert_eq!(
                serde_json::to_value(dim).expect("token"),
                serde_json::Value::from(dim.as_str())
            );
        }
        let blank = WorkforceRecord {
            job_title: Some("  ".to_string()),
            ..record
        };
        assert_eq!(blank.value_of(Dimension::JobTitle), "unknown");
        let not_on_a_post: Vec<Dimension> = ALL_DIMENSIONS
            .into_iter()
            .filter(|d| !d.carried_by_post())
            .collect();
        assert_eq!(
            not_on_a_post,
            [
                Dimension::Role,
                Dimension::OrganizationalUnit,
                Dimension::EngagementBasis
            ]
        );
    }

    #[test]
    fn a_query_with_no_measure_or_a_repeated_one_is_refused_by_analyze() {
        let none = plain(vec![Dimension::Band], Vec::new());
        assert_eq!(
            analyze(&none, &[], false),
            Err(vec!["at least one measure is required".to_string()])
        );
        let twice = plain(vec![Dimension::Band], vec![Measure::Fte, Measure::Fte]);
        assert_eq!(
            analyze(&twice, &[], false),
            Err(vec!["duplicate measure requested".to_string()])
        );
    }

    /// Two filled posts of nurses in cost centre `CC1` and one vacant post there, which records no role.
    fn filled_and_vacant() -> Vec<WorkforceRecord> {
        let filled = WorkforceRecord {
            role: Some("Nurse".to_string()),
            cost_centre: Some("CC1".to_string()),
            ..rec("Wards", "5", "permanent", 12, Some(0))
        };
        let vacant = WorkforceRecord {
            role: None,
            cost_centre: Some("CC1".to_string()),
            organizational_unit: None,
            engagement_basis: None,
            headcount: 0,
            fte_centi: 0,
            vacancy_centi: Some(100),
            ..filled.clone()
        };
        vec![filled, vacant]
    }

    #[test]
    fn vacancy_and_post_grade_cost_are_unknown_where_a_post_cannot_be_placed() {
        let records = filled_and_vacant();
        let by_role = plain(vec![Dimension::Role], vec![Measure::Vacancy, Measure::Cost]);
        let table = analyze(&by_role, &records, true).expect("by role");
        let nurses = table
            .cells
            .iter()
            .find(|c| c.key == ["Nurse"])
            .expect("nurses");
        assert_eq!(nurses.measures.vacancy_centi, Some(Figure::Unknown));
        assert_eq!(nurses.measures.cost_minor, Some(Figure::Unknown));

        let by_cost_centre = plain(vec![Dimension::CostCentre], vec![Measure::Vacancy]);
        let table = analyze(&by_cost_centre, &records, true).expect("by cost centre");
        assert_eq!(
            table.grand_total.vacancy_centi,
            Some(Figure::Shown { value: 100 })
        );

        let mut filtered = by_cost_centre.clone();
        filtered
            .filters
            .insert(Dimension::Role, " Nurse ".to_string());
        let table = analyze(&filtered, &records, true).expect("filtered");
        assert_eq!(table.cells[0].measures.vacancy_centi, Some(Figure::Unknown));

        let undated = AnalysisQuery {
            posts_undated: true,
            ..by_cost_centre
        };
        let table = analyze(&undated, &records, true).expect("undated");
        assert_eq!(table.grand_total.vacancy_centi, Some(Figure::Unknown));
    }

    #[test]
    fn unrecorded_values_are_unknown_and_small_cells_withhold_vacancy() {
        let mut record = rec("Wards", "5", "permanent", 12, None);
        record.vacancy_centi = None;
        let query = plain(vec![Dimension::Band], vec![Measure::Vacancy, Measure::Cost]);
        let table = analyze(&query, std::slice::from_ref(&record), true).expect("table");
        assert_eq!(table.grand_total.vacancy_centi, Some(Figure::Unknown));
        assert_eq!(table.grand_total.cost_minor, Some(Figure::Unknown));

        let small = AnalysisQuery {
            min_group: 20,
            ..query.clone()
        };
        let table = analyze(&small, std::slice::from_ref(&record), true).expect("small");
        assert_eq!(
            table.cells[0].measures.vacancy_centi,
            Some(Figure::Withheld)
        );

        // Nothing but zero costs: no currency is claimed.
        record.cost_minor = Some(0);
        let table = analyze(&query, std::slice::from_ref(&record), true).expect("zero");
        assert_eq!(table.currency, None);
        assert_eq!(
            table.grand_total.cost_minor,
            Some(Figure::Shown { value: 0 })
        );
    }

    #[test]
    fn a_currency_is_named_only_for_costs_that_are_asked_for_and_may_be_seen() {
        let mut query = AnalysisQuery {
            dimensions: vec![Dimension::OrganizationalUnit],
            measures: vec![Measure::Headcount],
            cost_basis: None,
            min_group: 5,
            filters: BTreeMap::new(),
            posts_undated: false,
        };
        let records = vec![rec("Wards", "5", "permanent", 12, Some(36_000_000))];
        let currency = |query: &AnalysisQuery, visible| {
            analyze(query, &records, visible).expect("table").currency
        };
        assert_eq!(currency(&query, true), None);
        query.measures.push(Measure::Cost);
        query.cost_basis = Some(CostBasis::Salary);
        assert_eq!(currency(&query, false), None);
        assert_eq!(currency(&query, true), Some("GBP".to_string()));
    }

    #[test]
    fn a_post_of_no_time_costs_nothing() {
        assert_eq!(
            post_grade_annual_minor(Some("national-2026-27"), Some("5"), Some(1), 0),
            Some(0)
        );
    }

    #[test]
    fn each_marginal_of_three_dimensions_appears_once() {
        let query = plain(
            vec![
                Dimension::OrganizationalUnit,
                Dimension::Band,
                Dimension::EngagementBasis,
            ],
            vec![Measure::Headcount],
        );
        let table =
            analyze(&query, &[rec("Wards", "5", "permanent", 12, None)], false).expect("analysis");
        let keys: BTreeSet<&Vec<Option<String>>> = table.marginals.iter().map(|m| &m.key).collect();
        // Every choice of one or two of the three to fix.
        assert_eq!((table.marginals.len(), keys.len()), (6, 6));
    }

    #[test]
    fn a_vacancy_is_unplaced_only_where_a_post_cannot_say() {
        let records = filled_and_vacant();
        let ask = |dimensions: Vec<Dimension>, key: &[&str], records: &[WorkforceRecord]| {
            let query = plain(dimensions, vec![Measure::Vacancy]);
            let key: Vec<Option<&str>> = key.iter().map(|k| Some(*k)).collect();
            unplaced(&query, &key, records)
        };
        assert!(ask(vec![Dimension::Role], &["Nurse"], &records));
        assert!(!ask(vec![Dimension::Role], &["unknown"], &records));
        assert!(!ask(vec![Dimension::CostCentre], &["CC1"], &records));
        // Only a post can be vacant.
        assert!(!ask(vec![Dimension::Role], &["Nurse"], &records[..1]));
        // The post is in another cost centre, so it is none of these nurses'.
        assert!(!ask(
            vec![Dimension::Role, Dimension::CostCentre],
            &["Nurse", "CC2"],
            &records
        ));
    }

    /// The unfiltered and the filtered answer to one question of units and bands, read together.
    #[expect(
        clippy::too_many_lines,
        reason = "one grid, asked both ways and compared"
    )]
    fn check_filtered_grid(people: [usize; 8], floor: usize) {
        // Atoms: unit, band, permanent.
        let atoms: Vec<(&str, &str, bool, usize)> = (0..8)
            .map(|i| {
                (
                    if i / 4 == 0 { "U1" } else { "U2" },
                    if i / 2 % 2 == 0 { "B1" } else { "B2" },
                    i % 2 == 0,
                    people[i],
                )
            })
            .filter(|a| a.3 > 0)
            .collect();
        let records: Vec<WorkforceRecord> = atoms
            .iter()
            .map(|a| {
                let basis = if a.2 { "permanent" } else { "contractor" };
                rec(a.0, a.1, basis, a.3, None)
            })
            .collect();
        let mut q = plain(
            vec![Dimension::OrganizationalUnit, Dimension::Band],
            vec![Measure::Headcount],
        );
        q.min_group = floor;
        let all = analyze(&q, &records, false).expect("unfiltered");
        q.filters
            .insert(Dimension::EngagementBasis, "permanent".to_string());
        let some = analyze(&q, &records, false).expect("filtered");
        let inside = |key: &[Option<String>], a: &(&str, &str, bool, usize)| {
            key[0].as_ref().is_none_or(|u| u == a.0) && key[1].as_ref().is_none_or(|b| b == a.1)
        };
        let vector = |key: &[Option<String>], permanent: Option<bool>| -> Vec<f64> {
            atoms
                .iter()
                .map(|a| {
                    let is_in = inside(key, a) && permanent.is_none_or(|w| w == a.2);
                    if is_in { 1.0 } else { 0.0 }
                })
                .collect()
        };
        let shown = |f: &CellMeasures| matches!(f.headcount, Some(Figure::Shown { .. }));
        let figures_of = |table: &AnalysisTable| -> Vec<(Vec<Option<String>>, bool, bool)> {
            table
                .cells
                .iter()
                .map(|c| {
                    let key = c.key.iter().cloned().map(Some).collect();
                    (key, !c.suppressed, true)
                })
                .chain(
                    table
                        .marginals
                        .iter()
                        .map(|m| (m.key.clone(), shown(&m.measures), false)),
                )
                .chain(std::iter::once((
                    vec![None, None],
                    shown(&table.grand_total),
                    false,
                )))
                .collect()
        };
        let (mut public, mut withheld) = (Vec::new(), Vec::new());
        for (key, is_shown, _) in figures_of(&all) {
            if is_shown {
                public.push(vector(&key, None));
            } else {
                withheld.push(vector(&key, None));
            }
            let out = vector(&key, Some(false));
            let left: usize = out
                .iter()
                .zip(&atoms)
                .filter(|(x, _)| **x > 0.0)
                .map(|(_, a)| a.3)
                .try_fold(0_usize, usize::checked_add)
                .expect("small");
            if !suppression::visible(left, floor) {
                withheld.push(out);
            }
        }
        let mine = figures_of(&some);
        let mut rows = public.clone();
        for (key, is_shown, _) in &mine {
            let v = vector(key, Some(true));
            if *is_shown {
                rows.push(v);
            } else if !determined(&public, &v) {
                withheld.push(v);
            }
        }
        for target in withheld {
            if target.iter().any(|x| *x != 0.0) {
                assert!(
                    !determined(&rows, &target),
                    "{target:?} is determined for {people:?}"
                );
            }
        }
        // Each shown total leaves none, or at least the floor, in the withheld cells.
        for (key, _, _) in mine.iter().filter(|f| f.1 && !f.2) {
            if determined(&public, &vector(key, Some(true))) {
                continue;
            }
            let left: usize = atoms
                .iter()
                .filter(|a| a.2 && inside(key, a))
                .filter(|a| {
                    !mine
                        .iter()
                        .any(|(cell, is_shown, is_cell)| *is_cell && *is_shown && inside(cell, a))
                })
                .map(|a| a.3)
                .try_fold(0_usize, usize::checked_add)
                .expect("small");
            assert!(
                suppression::visible(left, floor),
                "total {key:?} leaves {left} for {people:?}: {some:?}"
            );
        }
    }

    #[test]
    fn a_filtered_grid_gives_nothing_the_unfiltered_one_withholds() {
        let vals = [0_usize, 3, 12];
        for n in 0..3_usize.pow(8) {
            check_filtered_grid(
                std::array::from_fn(|i| {
                    vals[n / 3_usize.pow(u32::try_from(i).expect("small")) % 3]
                }),
                10,
            );
        }
    }
}

//! **Combined-dimension workforce analysis with complementary suppression**
//! (WPM-R256, WPM-D209), DB-free and clock-free.
//!
//! Accepts an allowlisted query of 1 to 3 dimensions, computes headcount, FTE, vacancy,
//! and optional cost (withheld whenever the caller may not read salaries), and applies
//! small-cell suppression ([`crate::suppression::visible`]) plus fixed-point
//! complementary suppression across every marginal slice and the grand total so that
//! no withheld cell can be derived by subtraction from shown cells and shown totals.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::suppression;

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
    /// Vacant FTE in hundredths.
    pub vacancy_centi: i64,
    /// Annualized cost in minor units (`None` when uncosted / unknown).
    pub cost_minor: Option<i64>,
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
/// and contracted `fte_percent` (`100` = 1.00 FTE). Uses entry step when `pay_point` is `None`.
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
    let step = match pay_point {
        Some(n) if n >= 1_i32 => {
            let idx = usize::try_from(n.checked_sub(1_i32)?).ok()?;
            band.steps.get(idx)?
        }
        Some(_) => return None,
        None => band.steps.first()?,
    };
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
            .and_then(|v| v.checked_add(rec.vacancy_centi));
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

    fn to_measures(&self, query: &AnalysisQuery, suppressed: bool, salary_visible: bool) -> CellMeasures {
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
            let bit = 1_usize.checked_shl(u32::try_from(i).unwrap_or(0_u32)).unwrap_or(0_usize);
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
    records: &[WorkforceRecord],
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

    let (keys, accums) = aggregate_cells(query, records);
    let cell_count = keys.len();

    // 2. Primary small-cell suppression via the single shared rule (`suppression::visible`).
    let mut hidden: Vec<bool> = accums
        .iter()
        .map(|a| {
            a.headcount
                .is_none_or(|n| !suppression::visible(n, query.min_group))
        })
        .collect();

    // 3. Build every marginal slice (plus grand total as slice index 0..=marginals).
    let mut marginal_members: BTreeMap<Vec<Option<String>>, Vec<usize>> = BTreeMap::new();
    for (idx, key) in keys.iter().enumerate() {
        for pat in marginal_keys_for(key) {
            marginal_members.entry(pat).or_default().push(idx);
        }
    }

    let marginal_keys: Vec<Vec<Option<String>>> = marginal_members.keys().cloned().collect();
    let marginal_indices: Vec<Vec<usize>> = marginal_members.into_values().collect();
    let marginal_accums: Vec<Accum> = marginal_indices
        .iter()
        .map(|members| {
            let mut sum = Accum::new_zero();
            for &idx in members {
                if let Some(a) = accums.get(idx) {
                    sum.add_accum(a);
                }
            }
            sum
        })
        .collect();
    let mut marginal_shown: Vec<bool> = marginal_accums
        .iter()
        .map(|a| {
            a.headcount
                .is_some_and(|n| suppression::visible(n, query.min_group))
        })
        .collect();

    let mut grand_accum = Accum::new_zero();
    for a in &accums {
        grand_accum.add_accum(a);
    }
    let mut grand_shown = grand_accum
        .headcount
        .is_some_and(|n| suppression::visible(n, query.min_group));

    // 4. Fixed-point complementary suppression across all marginals and the grand total:
    // never leave a shown total with exactly 1 hidden cell.
    run_complementary_suppression(
        cell_count,
        &accums,
        &marginal_indices,
        &mut hidden,
        &mut marginal_shown,
        &mut grand_shown,
    );

    let cells = keys
        .into_iter()
        .zip(accums.iter())
        .zip(hidden.iter())
        .map(|((key, accum), &sup)| AnalysisCell {
            key,
            suppressed: sup,
            measures: accum.to_measures(query, sup, salary_visible),
        })
        .collect();

    let marginals = marginal_keys
        .into_iter()
        .zip(marginal_accums.iter())
        .zip(marginal_shown.iter())
        .map(|((key, accum), &shown)| MarginalTotal {
            key,
            measures: accum.to_measures(query, !shown, salary_visible),
        })
        .collect();

    let grand_total = grand_accum.to_measures(query, !grand_shown, salary_visible);

    Ok(AnalysisTable {
        dimensions: query.dimensions.clone(),
        cost_basis: query
            .measures
            .contains(&Measure::Cost)
            .then_some(query.cost_basis)
            .flatten(),
        salary_visible,
        min_group: query.min_group,
        cells,
        marginals,
        grand_total,
    })
}

fn run_complementary_suppression(
    cell_count: usize,
    accums: &[Accum],
    marginal_indices: &[Vec<usize>],
    hidden: &mut [bool],
    marginal_shown: &mut [bool],
    grand_shown: &mut bool,
) {
    let all: Vec<usize> = (0_usize..cell_count).collect();
    loop {
        let mut changed = false;
        for (m_idx, members) in marginal_indices.iter().enumerate() {
            if !marginal_shown.get(m_idx).copied().unwrap_or(false) {
                continue;
            }
            if protect_slice(members, accums, hidden) {
                changed = true;
            } else if count_hidden(members, hidden) == 1_usize {
                if let Some(flag) = marginal_shown.get_mut(m_idx) {
                    *flag = false;
                }
                changed = true;
            }
        }
        if *grand_shown {
            if protect_slice(&all, accums, hidden) {
                changed = true;
            } else if count_hidden(&all, hidden) == 1_usize {
                *grand_shown = false;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}

fn count_hidden(members: &[usize], hidden: &[bool]) -> usize {
    members
        .iter()
        .filter(|&&i| hidden.get(i).copied().unwrap_or(false))
        .count()
}

/// If `members` currently has exactly 1 hidden cell, hide the smallest remaining visible
/// non-zero cell in `members` and return `true`. Return `false` if nothing was hidden
/// (either `hidden_count != 1`, or no visible non-zero cell exists to hide as cover).
fn protect_slice(members: &[usize], accums: &[Accum], hidden: &mut [bool]) -> bool {
    if count_hidden(members, hidden) != 1_usize {
        return false;
    }
    let cover = members
        .iter()
        .copied()
        .filter(|&i| {
            !hidden.get(i).copied().unwrap_or(true)
                && accums
                    .get(i)
                    .and_then(|a| a.headcount)
                    .is_some_and(|n| n > 0_usize)
        })
        .min_by_key(|&i| {
            (
                accums.get(i).and_then(|a| a.headcount).unwrap_or(usize::MAX),
                i,
            )
        });
    if let Some(idx) = cover
        && let Some(slot) = hidden.get_mut(idx)
    {
        *slot = true;
        return true;
    }
    false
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
            vacancy_centi: 0,
            cost_minor: cost,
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
        };
        assert!(validate_query(&dup).iter().any(|e| e.contains("duplicate dimension")));
    }

    #[test]
    fn cost_is_withheld_for_non_salary_callers_and_shown_with_basis_for_salary_callers() {
        let query = AnalysisQuery {
            dimensions: vec![Dimension::OrganizationalUnit],
            measures: vec![Measure::Headcount, Measure::Fte, Measure::Cost],
            cost_basis: Some(CostBasis::Salary),
            min_group: 5,
        };
        let records = vec![rec("Wards", "5", "permanent", 12, Some(36_000_000))];

        let masked = analyze(&query, &records, false).expect("masked");
        assert_eq!(masked.cells[0].measures.headcount, Some(Figure::Shown { value: 12 }));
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
            post_grade_annual_minor(Some("national-2026-27"), Some("5"), None, 100),
            Some(full)
        );
        assert_eq!(
            post_grade_annual_minor(Some("national-2026-27"), Some("5"), Some(0), 100),
            None
        );
        assert_eq!(
            post_grade_annual_minor(Some("national-2026-27"), Some("5"), Some(1), -10),
            None
        );
    }
}

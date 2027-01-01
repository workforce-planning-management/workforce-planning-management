//! Configurable **pay scale store** (WPM-R254, WPM-D207), DB-free and clock-free.
//!
//! Replaces the compiled-in-code part of WPM-D38 while preserving its core rule:
//! values are transcribed from a named, dated source circular, published versions
//! are immutable, publishing requires a second authorized person (maker != checker),
//! and any correction is a new version that explicitly names what it corrects.

use std::collections::BTreeSet;

use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Exact-integer JSON boundary shared with the UI and PostgreSQL (WPM-D206): `2^53 - 1`.
pub const MAX_SAFE_MINOR: i64 = 9_007_199_254_740_991_i64;
/// Maximum full-time week length in minutes (168 hours).
pub const MAX_MINUTES_PER_WEEK: u32 = 10_080_u32;
/// Maximum years before progression on a single pay point.
pub const MAX_YEARS_TO_NEXT: u8 = 50_u8;
/// Maximum number of bands in a single pay scale version.
pub const MAX_BANDS: usize = 64_usize;
/// Maximum number of pay points in a single band.
pub const MAX_POINTS_PER_BAND: usize = 64_usize;
/// Maximum number of allowances in a single pay scale version.
pub const MAX_ALLOWANCES: usize = 128_usize;
/// Maximum basis-point uplift offered for a draft preview (100% = 10,000 bp).
pub const MAX_UPLIFT_BP: i32 = 10_000_i32;
/// Minimum basis-point uplift offered for a draft preview (-50% = -5,000 bp).
pub const MIN_UPLIFT_BP: i32 = -5_000_i32;

/// Lifecycle state of a pay scale version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScaleState {
    /// Editable freely by pay-scale administrators; invisible to ordinary callers.
    Draft,
    /// Immutable and eligible for effective-date resolution.
    Published,
    /// No longer active for new resolutions; remains immutable for historical reference.
    Retired,
}

impl ScaleState {
    /// Wire token for this state.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Published => "published",
            Self::Retired => "retired",
        }
    }

    /// Parse a wire token.
    #[must_use]
    pub fn parse(token: &str) -> Option<Self> {
        match token.trim() {
            "draft" => Some(Self::Draft),
            "published" => Some(Self::Published),
            "retired" => Some(Self::Retired),
            _ => None,
        }
    }
}

/// One pay point inside a band.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PayPoint {
    /// 1-based ascending order within the band (`1`, `2`, `3`, …).
    pub order: u16,
    /// Annual full-time salary in minor units (non-negative, exact-integer safe).
    pub annual_minor: i64,
    /// Whole years on this point before eligibility to progress; `None` on the top point.
    pub years_to_next: Option<u8>,
}

/// One pay band inside a scale version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScaleBand {
    /// Short code such as `"1"`, `"5"`, `"8a"`. Unique case-insensitively within a scale.
    pub code: String,
    /// Display order (strictly ascending across the scale's bands).
    pub display_order: u16,
    /// Closed to new entrants (for example Band 1).
    pub closed: bool,
    /// Pay points in ascending `order`. Never empty.
    pub pay_points: Vec<PayPoint>,
}

/// A named allowance published alongside a scale.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScaleAllowance {
    /// Stable machine code, unique case-insensitively within the scale.
    pub code: String,
    /// Human-readable allowance name.
    pub name: String,
    /// Value in minor units (non-negative, exact-integer safe).
    pub amount_minor: i64,
}

/// One version of a pay scale.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScaleVersion {
    /// Unique identifier of this version.
    pub pid: Uuid,
    /// Logical scale identifier shared across versions (e.g. `national-2026-27`).
    pub scale_key: String,
    /// Monotonically increasing version number within `scale_key` (1-based).
    pub version_number: u32,
    /// Owning organization URN, or `None` for a shared/national scale.
    pub organization_ref: Option<String>,
    /// Display name of the scale.
    pub name: String,
    /// Jurisdiction code or label (e.g. `national`, `GB-WLS`, `US`).
    pub jurisdiction: String,
    /// ISO 4217 three-letter uppercase currency code.
    pub currency: String,
    /// First day this version applies (inclusive).
    pub effective_from: Date,
    /// Optional last day this version applies (inclusive).
    pub effective_to: Option<Date>,
    /// Full-time week length in whole minutes (e.g. `2250` for 37.5 hours).
    pub minutes_per_week: u32,
    /// Required circular, agreement, or policy reference.
    pub source: String,
    /// Date of the source circular or agreement.
    pub source_dated_on: Date,
    /// Current lifecycle state.
    pub state: ScaleState,
    /// Actor who authored the draft (maker).
    pub created_by: String,
    /// Actor who published this version (checker), once published.
    pub published_by: Option<String>,
    /// If this version corrects an earlier published version, the earlier version's `pid`.
    pub corrects_version: Option<Uuid>,
    /// Bands in ascending `display_order`.
    pub bands: Vec<ScaleBand>,
    /// Named allowances set by the same source.
    pub allowances: Vec<ScaleAllowance>,
}

/// A resolved point on a published scale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedPoint<'a> {
    /// The matched band.
    pub group: &'a ScaleBand,
    /// The matched pay point, when a point order was requested.
    pub point: Option<&'a PayPoint>,
}

fn valid_slug(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.is_empty() || bytes.len() > 64_usize {
        return false;
    }
    let Some(&first) = bytes.first() else {
        return false;
    };
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-' || *b == b'_')
}

fn valid_currency_code(code: &str) -> bool {
    code.len() == 3_usize && code.bytes().all(|b| b.is_ascii_uppercase())
}

fn normalized_actor(actor: &str) -> String {
    actor.trim().to_ascii_lowercase()
}

/// Validate a pay scale version's metadata, bands, pay points, and allowances.
///
/// Returns every problem found; an empty `Vec` means the version is structurally valid.
#[must_use]
pub fn validate_version(version: &ScaleVersion) -> Vec<String> {
    let mut problems = Vec::new();
    validate_metadata(version, &mut problems);
    validate_bands(&version.bands, &mut problems);
    validate_allowances(&version.allowances, &mut problems);
    problems
}

fn validate_metadata(version: &ScaleVersion, problems: &mut Vec<String>) {
    if !valid_slug(&version.scale_key) {
        problems.push(
            "scale_key must be 1 to 64 lowercase letters, digits, hyphens, or underscores starting with a letter or digit"
                .to_string(),
        );
    }
    if version.version_number == 0_u32 {
        problems.push("version_number must be at least 1".to_string());
    }
    if let Some(org) = &version.organization_ref
        && !org.starts_with("organization:")
    {
        problems.push("organization_ref must be an organization: URN when present".to_string());
    }
    if !(1_usize..=120_usize).contains(&version.name.trim().chars().count()) {
        problems.push("name must be 1 to 120 characters".to_string());
    }
    if !(1_usize..=40_usize).contains(&version.jurisdiction.trim().chars().count()) {
        problems.push("jurisdiction must be 1 to 40 characters".to_string());
    }
    if !valid_currency_code(&version.currency) {
        problems.push("currency must be a 3-letter uppercase ISO 4217 code".to_string());
    }
    if version
        .effective_to
        .is_some_and(|end| end < version.effective_from)
    {
        problems.push("effective_to must not be before effective_from".to_string());
    }
    if !(1_u32..=MAX_MINUTES_PER_WEEK).contains(&version.minutes_per_week) {
        problems.push(format!(
            "minutes_per_week must be between 1 and {MAX_MINUTES_PER_WEEK}"
        ));
    }
    if !(1_usize..=240_usize).contains(&version.source.trim().chars().count()) {
        problems.push("source is required and must be 1 to 240 characters".to_string());
    }
    if version.created_by.trim().is_empty() {
        problems.push("created_by (maker) is required".to_string());
    }
    if version.corrects_version == Some(version.pid) {
        problems.push("a scale version cannot correct itself".to_string());
    }
}

fn validate_bands(bands: &[ScaleBand], problems: &mut Vec<String>) {
    if bands.is_empty() {
        problems.push("at least one band is required".to_string());
        return;
    }
    if bands.len() > MAX_BANDS {
        problems.push(format!("at most {MAX_BANDS} bands are allowed"));
    }
    let mut seen_codes = BTreeSet::new();
    let mut prev_order: Option<u16> = None;
    for group in bands {
        let code = group.code.trim();
        if !(1_usize..=24_usize).contains(&code.chars().count()) {
            problems.push("every band code must be 1 to 24 characters".to_string());
        } else if !seen_codes.insert(code.to_ascii_lowercase()) {
            problems.push(format!("duplicate band code {code}"));
        }
        if prev_order.is_some_and(|prev| group.display_order <= prev) {
            problems.push(format!(
                "band {code} display_order must strictly increase across bands"
            ));
        }
        prev_order = Some(group.display_order);
        validate_pay_points(code, &group.pay_points, problems);
    }
}

fn validate_pay_points(band_code: &str, points: &[PayPoint], problems: &mut Vec<String>) {
    if points.is_empty() {
        problems.push(format!("band {band_code} must have at least one pay point"));
        return;
    }
    if points.len() > MAX_POINTS_PER_BAND {
        problems.push(format!(
            "band {band_code} exceeds the limit of {MAX_POINTS_PER_BAND} pay points"
        ));
    }
    let last_idx = points.len().checked_sub(1_usize);
    let mut prev_minor: Option<i64> = None;
    for (idx, pt) in points.iter().enumerate() {
        let expected_order = idx.checked_add(1_usize).and_then(|n| u16::try_from(n).ok());
        if expected_order != Some(pt.order) {
            problems.push(format!(
                "band {band_code} pay points must be ordered sequentially from 1"
            ));
        }
        if !(0_i64..=MAX_SAFE_MINOR).contains(&pt.annual_minor) {
            problems.push(format!(
                "band {band_code} pay point {} annual_minor must be between 0 and {MAX_SAFE_MINOR}",
                pt.order
            ));
        }
        if prev_minor.is_some_and(|prev| pt.annual_minor < prev) {
            problems.push(format!(
                "band {band_code} pay point {} annual_minor must not decrease",
                pt.order
            ));
        }
        prev_minor = Some(pt.annual_minor);
        let is_top = last_idx == Some(idx);
        if is_top {
            if pt.years_to_next.is_some() {
                problems.push(format!(
                    "band {band_code} top pay point {} must not set years_to_next",
                    pt.order
                ));
            }
        } else {
            match pt.years_to_next {
                Some(y) if (1_u8..=MAX_YEARS_TO_NEXT).contains(&y) => {}
                Some(_) => problems.push(format!(
                    "band {band_code} pay point {} years_to_next must be between 1 and {MAX_YEARS_TO_NEXT}",
                    pt.order
                )),
                None => problems.push(format!(
                    "band {band_code} non-top pay point {} must set years_to_next",
                    pt.order
                )),
            }
        }
    }
}

fn validate_allowances(allowances: &[ScaleAllowance], problems: &mut Vec<String>) {
    if allowances.len() > MAX_ALLOWANCES {
        problems.push(format!("at most {MAX_ALLOWANCES} allowances are allowed"));
    }
    let mut seen_codes = BTreeSet::new();
    for item in allowances {
        let code = item.code.trim();
        if !valid_slug(code) {
            problems.push(format!(
                "allowance code '{code}' must be a valid lowercase slug"
            ));
        } else if !seen_codes.insert(code.to_ascii_lowercase()) {
            problems.push(format!("duplicate allowance code {code}"));
        }
        if !(1_usize..=120_usize).contains(&item.name.trim().chars().count()) {
            problems.push(format!("allowance {code} name must be 1 to 120 characters"));
        }
        if !(0_i64..=MAX_SAFE_MINOR).contains(&item.amount_minor) {
            problems.push(format!(
                "allowance {code} amount_minor must be between 0 and {MAX_SAFE_MINOR}"
            ));
        }
    }
}

/// Check whether a scale version may be edited in place.
///
/// Only `Draft` versions are editable; published and retired versions are immutable (WPM-D207).
///
/// # Errors
/// Explains why the version cannot be edited.
pub fn check_editable(version: &ScaleVersion) -> Result<(), &'static str> {
    match version.state {
        ScaleState::Draft => Ok(()),
        ScaleState::Published => {
            Err("published pay scale versions are immutable; publish a correction version instead")
        }
        ScaleState::Retired => Err("retired pay scale versions are immutable"),
    }
}

/// Check whether `checker` may publish `draft` (WPM-R254, WPM-D207).
///
/// Enforces draft-only publication, structural validity, and maker != checker.
///
/// # Errors
/// Returns every reason publication is refused.
pub fn check_publish(draft: &ScaleVersion, checker: &str) -> Result<(), Vec<String>> {
    let mut problems = Vec::new();
    if draft.state != ScaleState::Draft {
        problems.push(format!(
            "only a draft pay scale can be published (current state is {})",
            draft.state.as_str()
        ));
    }
    let checker_norm = normalized_actor(checker);
    if checker_norm.is_empty() {
        problems.push("checker is required to publish a pay scale".to_string());
    } else if checker_norm == normalized_actor(&draft.created_by) {
        problems.push(
            "publishing requires a second authorized person (checker must differ from maker)"
                .to_string(),
        );
    }
    problems.extend(validate_version(draft));
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems)
    }
}

/// Check whether a scale version can move to `Retired`.
///
/// # Errors
/// Explains why the transition is refused.
pub fn check_retire(version: &ScaleVersion) -> Result<(), &'static str> {
    match version.state {
        ScaleState::Published => Ok(()),
        ScaleState::Draft => Err("a draft pay scale cannot be retired; discard or publish it"),
        ScaleState::Retired => Err("pay scale version is already retired"),
    }
}

/// Check that `correction` validly names and succeeds `prior` (WPM-R254, WPM-D207).
///
/// # Errors
/// Returns every reason the correction link is invalid.
pub fn check_correction(
    prior: &ScaleVersion,
    correction: &ScaleVersion,
) -> Result<(), Vec<String>> {
    let mut problems = Vec::new();
    if prior.state == ScaleState::Draft {
        problems.push(
            "a correction must target a published or retired version, not a draft".to_string(),
        );
    }
    if correction.corrects_version != Some(prior.pid) {
        problems
            .push("correction must name the prior version's pid in corrects_version".to_string());
    }
    if correction.scale_key != prior.scale_key {
        problems
            .push("correction must keep the same scale_key as the version it corrects".to_string());
    }
    if correction.organization_ref != prior.organization_ref {
        problems.push(
            "correction must belong to the same organization scope as the prior version"
                .to_string(),
        );
    }
    if correction.version_number <= prior.version_number {
        problems
            .push("correction version_number must be greater than the prior version".to_string());
    }
    problems.extend(validate_version(correction));
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems)
    }
}

/// Resolve the published version of `scale_key` in force on `as_of` for an organization (WPM-R254).
///
/// Rules:
/// - Only the organization's own versions and the shared ones (no organization) are considered;
///   its own come first. With no organization, only the shared ones.
/// - Only `Published` versions are eligible (drafts and retired versions are ignored).
/// - A version that a published or retired correction names in `corrects_version` stays
///   superseded: retiring a correction does not put what it corrected back in force.
/// - Among remaining versions whose `[effective_from, effective_to]` covers `as_of`,
///   the latest `effective_from` wins, breaking ties by highest `version_number`.
#[must_use]
pub fn resolve_in_force<'a>(
    versions: &'a [ScaleVersion],
    organization_ref: Option<&str>,
    scale_key: &str,
    as_of: Date,
) -> Option<&'a ScaleVersion> {
    let in_force = |owner: Option<&str>| {
        let theirs =
            |v: &&ScaleVersion| v.organization_ref.as_deref() == owner && v.scale_key == scale_key;
        let superseded: BTreeSet<Uuid> = versions
            .iter()
            .filter(theirs)
            .filter(|v| v.state != ScaleState::Draft)
            .filter_map(|v| v.corrects_version)
            .collect();
        versions
            .iter()
            .filter(theirs)
            .filter(|v| {
                v.state == ScaleState::Published
                    && !superseded.contains(&v.pid)
                    && v.effective_from <= as_of
                    && v.effective_to.is_none_or(|end| as_of <= end)
            })
            .max_by_key(|v| (v.effective_from, v.version_number))
    };
    organization_ref
        .and_then(|own| in_force(Some(own)))
        .or_else(|| in_force(None))
}

/// Look up a band (and optional 1-based pay point) on `version`.
///
/// When `for_new_entrant` is true, a `closed` band is refused.
///
/// # Errors
/// Names why the band or pay point is not valid on `version`.
pub fn resolve_point<'a>(
    version: &'a ScaleVersion,
    band_code: &str,
    pay_point: Option<u16>,
    for_new_entrant: bool,
) -> Result<ResolvedPoint<'a>, String> {
    let wanted = band_code.trim();
    let group = version
        .bands
        .iter()
        .find(|b| b.code.eq_ignore_ascii_case(wanted))
        .ok_or_else(|| {
            format!(
                "band '{wanted}' does not exist on scale {}",
                version.scale_key
            )
        })?;
    if for_new_entrant && group.closed {
        return Err(format!("band '{}' is closed to new entrants", group.code));
    }
    let point = match pay_point {
        None => None,
        Some(order) => Some(
            group
                .pay_points
                .iter()
                .find(|p| p.order == order)
                .ok_or_else(|| {
                    format!(
                        "pay point {order} does not exist on band '{}' of scale {}",
                        group.code, version.scale_key
                    )
                })?,
        ),
    };
    Ok(ResolvedPoint { group, point })
}

fn scale_minor_by_bp(amount_minor: i64, uplift_bp: i32) -> Result<i64, String> {
    let factor = 10_000_i128
        .checked_add(i128::from(uplift_bp))
        .ok_or_else(|| "uplift overflow".to_string())?;
    let numerator = i128::from(amount_minor)
        .checked_mul(factor)
        .ok_or_else(|| "uplift product overflow".to_string())?;
    // Half away from zero (amounts are non-negative).
    let rounded = numerator
        .checked_add(5_000_i128)
        .and_then(|n| n.checked_div(10_000_i128))
        .ok_or_else(|| "uplift division overflow".to_string())?;
    let value = i64::try_from(rounded).map_err(|_| "uplift exceeds i64 range".to_string())?;
    if !(0_i64..=MAX_SAFE_MINOR).contains(&value) {
        return Err(format!("uplifted amount exceeds {MAX_SAFE_MINOR}"));
    }
    Ok(value)
}

/// Offer a **draft** pay scale by applying `uplift_bp` (basis points, e.g. `330` = `+3.3%`)
/// to every pay point and allowance of `base` (WPM-R254).
///
/// The returned version is always a `Draft` with no `published_by`, intended for a human
/// administrator to verify and correct against the published pay circular before publication.
///
/// # Errors
/// Returns an error if `uplift_bp` is outside `[MIN_UPLIFT_BP, MAX_UPLIFT_BP]`, if `maker`
/// is blank, or if any uplifted amount overflows the exact-integer safe range.
pub fn offer_uplift_draft(
    base: &ScaleVersion,
    new_pid: Uuid,
    new_version_number: u32,
    effective_from: Date,
    uplift_bp: i32,
    maker: &str,
) -> Result<ScaleVersion, String> {
    if !(MIN_UPLIFT_BP..=MAX_UPLIFT_BP).contains(&uplift_bp) {
        return Err(format!(
            "uplift_bp must be between {MIN_UPLIFT_BP} and {MAX_UPLIFT_BP}"
        ));
    }
    if maker.trim().is_empty() {
        return Err("maker is required".to_string());
    }
    let mut bands = Vec::with_capacity(base.bands.len());
    for group in &base.bands {
        let mut pts = Vec::with_capacity(group.pay_points.len());
        for pt in &group.pay_points {
            pts.push(PayPoint {
                order: pt.order,
                annual_minor: scale_minor_by_bp(pt.annual_minor, uplift_bp)?,
                years_to_next: pt.years_to_next,
            });
        }
        bands.push(ScaleBand {
            code: group.code.clone(),
            display_order: group.display_order,
            closed: group.closed,
            pay_points: pts,
        });
    }
    let mut allowances = Vec::with_capacity(base.allowances.len());
    for item in &base.allowances {
        allowances.push(ScaleAllowance {
            code: item.code.clone(),
            name: item.name.clone(),
            amount_minor: scale_minor_by_bp(item.amount_minor, uplift_bp)?,
        });
    }
    Ok(ScaleVersion {
        pid: new_pid,
        scale_key: base.scale_key.clone(),
        version_number: new_version_number,
        organization_ref: base.organization_ref.clone(),
        name: base.name.clone(),
        jurisdiction: base.jurisdiction.clone(),
        currency: base.currency.clone(),
        effective_from,
        effective_to: None,
        minutes_per_week: base.minutes_per_week,
        source: base.source.clone(),
        source_dated_on: base.source_dated_on,
        state: ScaleState::Draft,
        created_by: maker.trim().to_string(),
        published_by: None,
        corrects_version: None,
        bands,
        allowances,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ymd(y: i16, m: i8, d: i8) -> Date {
        Date::constant(y, m, d)
    }

    fn sample_draft() -> ScaleVersion {
        ScaleVersion {
            pid: Uuid::from_u128(10),
            scale_key: "national-2026-27".to_string(),
            version_number: 1,
            organization_ref: None,
            name: "National banded pay scale 2026/27".to_string(),
            jurisdiction: "national".to_string(),
            currency: "GBP".to_string(),
            effective_from: ymd(2026, 4, 1),
            effective_to: Some(ymd(2027, 3, 31)),
            minutes_per_week: 2_250,
            source: "Pay circular 2026/27 Annex 1".to_string(),
            source_dated_on: ymd(2026, 3, 15),
            state: ScaleState::Draft,
            created_by: "hr:maker-1".to_string(),
            published_by: None,
            corrects_version: None,
            bands: vec![
                ScaleBand {
                    code: "1".to_string(),
                    display_order: 1,
                    closed: true,
                    pay_points: vec![PayPoint {
                        order: 1,
                        annual_minor: 2_630_000,
                        years_to_next: None,
                    }],
                },
                ScaleBand {
                    code: "5".to_string(),
                    display_order: 2,
                    closed: false,
                    pay_points: vec![
                        PayPoint {
                            order: 1,
                            annual_minor: 3_255_700,
                            years_to_next: Some(2),
                        },
                        PayPoint {
                            order: 2,
                            annual_minor: 3_511_400,
                            years_to_next: Some(2),
                        },
                        PayPoint {
                            order: 3,
                            annual_minor: 3_963_100,
                            years_to_next: None,
                        },
                    ],
                },
            ],
            allowances: vec![ScaleAllowance {
                code: "on_call_weekday".to_string(),
                name: "On-call (weekday/weekend)".to_string(),
                amount_minor: 2_605,
            }],
        }
    }

    #[test]
    fn valid_scale_passes_validation_and_state_tokens_round_trip() {
        let draft = sample_draft();
        assert_eq!(validate_version(&draft), Vec::<String>::new());
        for state in [
            ScaleState::Draft,
            ScaleState::Published,
            ScaleState::Retired,
        ] {
            assert_eq!(ScaleState::parse(state.as_str()), Some(state));
        }
        assert_eq!(ScaleState::parse("archived"), None);
    }

    #[test]
    fn validation_catches_metadata_band_point_and_allowance_faults() {
        let mut bad = sample_draft();
        bad.scale_key = "Bad Key!".to_string();
        bad.version_number = 0;
        bad.organization_ref = Some("person:1".to_string());
        bad.name = "   ".to_string();
        bad.jurisdiction = String::new();
        bad.currency = "gbp".to_string();
        bad.effective_to = Some(ymd(2026, 3, 31));
        bad.minutes_per_week = 0;
        bad.source = String::new();
        bad.created_by = String::new();
        bad.corrects_version = Some(bad.pid);
        bad.bands[1].display_order = 1; // not strictly increasing
        bad.bands[1].pay_points[0].years_to_next = None; // non-top missing years
        bad.bands[1].pay_points[1].annual_minor = 3_000_000; // decreased
        bad.bands[1].pay_points[2].years_to_next = Some(2); // top must not set years
        bad.bands[1].pay_points[2].order = 4; // non-sequential
        bad.allowances.push(ScaleAllowance {
            code: "on_call_weekday".to_string(), // duplicate
            name: String::new(),
            amount_minor: -1,
        });

        let problems = validate_version(&bad);
        assert!(problems.len() >= 15, "got {problems:?}");
        assert!(problems.iter().any(|p| p.contains("scale_key")));
        assert!(problems.iter().any(|p| p.contains("currency")));
        assert!(problems.iter().any(|p| p.contains("effective_to")));
        assert!(problems.iter().any(|p| p.contains("correct itself")));
        assert!(problems.iter().any(|p| p.contains("strictly increase")));
        assert!(problems.iter().any(|p| p.contains("must not decrease")));
        assert!(problems.iter().any(|p| p.contains("top pay point")));
        assert!(problems.iter().any(|p| p.contains("non-top pay point")));
        assert!(problems.iter().any(|p| p.contains("duplicate allowance")));
        assert!(problems.iter().any(|p| p.contains("amount_minor")));
    }

    #[test]
    fn duplicate_band_codes_empty_bands_and_empty_points_are_refused() {
        let mut empty = sample_draft();
        empty.bands.clear();
        assert!(
            validate_version(&empty)
                .iter()
                .any(|p| p.contains("at least one band"))
        );

        let mut dup = sample_draft();
        dup.bands.push(ScaleBand {
            code: "5".to_string(),
            display_order: 3,
            closed: false,
            pay_points: Vec::new(),
        });
        let problems = validate_version(&dup);
        assert!(problems.iter().any(|p| p.contains("duplicate band code")));
        assert!(
            problems
                .iter()
                .any(|p| p.contains("at least one pay point"))
        );
    }

    #[test]
    fn publish_requires_second_person_and_published_versions_are_immutable() {
        let mut draft = sample_draft();
        assert!(check_editable(&draft).is_ok());
        assert!(check_publish(&draft, "hr:checker-2").is_ok());

        // Same person (even with different case/whitespace) is refused.
        let same_err = check_publish(&draft, "  HR:MAKER-1 ").unwrap_err();
        assert!(
            same_err
                .iter()
                .any(|m| m.contains("checker must differ from maker"))
        );

        // Blank checker is refused.
        assert!(check_publish(&draft, "  ").is_err());

        // Once published, editing or re-publishing is refused; retiring is allowed.
        draft.state = ScaleState::Published;
        draft.published_by = Some("hr:checker-2".to_string());
        assert!(check_editable(&draft).is_err());
        assert!(check_publish(&draft, "hr:checker-3").is_err());
        assert!(check_retire(&draft).is_ok());

        draft.state = ScaleState::Retired;
        assert!(check_editable(&draft).is_err());
        assert!(check_retire(&draft).is_err());
    }

    #[test]
    fn corrections_must_name_prior_published_version_with_higher_number() {
        let mut v1 = sample_draft();
        v1.state = ScaleState::Published;
        v1.published_by = Some("hr:checker-2".to_string());

        let mut v2 = sample_draft();
        v2.pid = Uuid::from_u128(11);
        v2.version_number = 2;
        v2.corrects_version = Some(v1.pid);
        assert!(check_correction(&v1, &v2).is_ok());

        // Wrong version number, wrong link, and targeting a draft are all refused.
        let mut bad = v2.clone();
        bad.version_number = 1;
        bad.corrects_version = None;
        bad.scale_key = "other-scale".to_string();
        let errs = check_correction(&v1, &bad).unwrap_err();
        assert!(errs.len() >= 3);

        let draft_prior = sample_draft();
        assert!(check_correction(&draft_prior, &v2).is_err());
    }

    #[test]
    fn effective_date_resolution_picks_published_uncorrected_version_in_force() {
        let mut v1 = sample_draft();
        v1.state = ScaleState::Published;
        v1.published_by = Some("hr:checker-2".to_string());

        // A draft for the same period must never be returned.
        let mut v_draft = sample_draft();
        v_draft.pid = Uuid::from_u128(12);
        v_draft.version_number = 3;

        // A retired version is ignored.
        let mut v_retired = sample_draft();
        v_retired.pid = Uuid::from_u128(13);
        v_retired.version_number = 4;
        v_retired.state = ScaleState::Retired;

        // Before effective_from -> None; inside -> v1; after effective_to -> None.
        let set = vec![v1.clone(), v_draft.clone(), v_retired.clone()];
        assert!(resolve_in_force(&set, None, "national-2026-27", ymd(2026, 3, 31)).is_none());
        assert_eq!(
            resolve_in_force(&set, None, "national-2026-27", ymd(2026, 4, 1)).map(|v| v.pid),
            Some(v1.pid)
        );
        assert_eq!(
            resolve_in_force(&set, None, "national-2026-27", ymd(2027, 3, 31)).map(|v| v.pid),
            Some(v1.pid)
        );
        assert!(resolve_in_force(&set, None, "national-2026-27", ymd(2027, 4, 1)).is_none());

        // Once a published correction arrives for v1, the correction wins.
        let mut v2 = sample_draft();
        v2.pid = Uuid::from_u128(14);
        v2.version_number = 2;
        v2.state = ScaleState::Published;
        v2.published_by = Some("hr:checker-2".to_string());
        v2.corrects_version = Some(v1.pid);
        v2.bands[1].pay_points[0].annual_minor = 3_260_000;

        let with_correction = vec![v1, v2.clone(), v_draft, v_retired];
        let picked = resolve_in_force(&with_correction, None, "national-2026-27", ymd(2026, 6, 1))
            .expect("correction is in force");
        assert_eq!(picked.pid, v2.pid);
        assert_eq!(picked.bands[1].pay_points[0].annual_minor, 3_260_000);
    }

    #[test]
    fn a_scale_is_resolved_for_its_own_organization_and_a_retired_correction_revives_nothing() {
        let published = |pid: u128, owner: Option<&str>, version: u32| {
            let mut v = sample_draft();
            v.pid = Uuid::from_u128(pid);
            v.organization_ref = owner.map(str::to_string);
            v.version_number = version;
            v.state = ScaleState::Published;
            v
        };
        let pick = |set: &[ScaleVersion], owner| {
            resolve_in_force(set, owner, "national-2026-27", ymd(2026, 6, 1)).map(|v| v.pid)
        };
        let first = published(1, Some("organization:a"), 1);
        let other = published(2, Some("organization:b"), 2);
        let two = [first.clone(), other];
        assert_eq!(pick(&two, Some("organization:a")), Some(first.pid));
        assert_eq!(pick(&two, Some("organization:c")), None);

        let mut correction = published(3, Some("organization:a"), 2);
        correction.corrects_version = Some(first.pid);
        correction.state = ScaleState::Retired;
        assert_eq!(pick(&[first, correction], Some("organization:a")), None);
    }

    #[test]
    fn resolve_point_respects_closed_band_for_new_entrants_and_case_insensitivity() {
        let scale = sample_draft();
        assert!(resolve_point(&scale, "1", Some(1), true).is_err());
        assert!(resolve_point(&scale, "1", Some(1), false).is_ok());
        let ok = resolve_point(&scale, " 5 ", Some(2), true).expect("band 5 point 2");
        assert_eq!(ok.point.map(|p| p.annual_minor), Some(3_511_400));
        assert!(resolve_point(&scale, "5", Some(9), true).is_err());
        assert!(resolve_point(&scale, "99", None, false).is_err());
    }

    #[test]
    fn offer_uplift_produces_a_draft_with_half_away_from_zero_rounding() {
        let mut published = sample_draft();
        published.state = ScaleState::Published;
        published.published_by = Some("hr:checker-2".to_string());

        // +3.3% (330 bp) on 3_255_700 -> 3_255_700 * 10330 / 10000 = 3_363_138.1 -> 3_363_138
        // +3.3% on 2_605 -> 2_605 * 10330 / 10000 = 2_690.965 -> 2_691
        let draft = offer_uplift_draft(
            &published,
            Uuid::from_u128(99),
            2,
            ymd(2027, 4, 1),
            330,
            "hr:maker-2",
        )
        .expect("uplift draft");
        assert_eq!(draft.state, ScaleState::Draft);
        assert_eq!(draft.published_by, None);
        assert_eq!(draft.bands[1].pay_points[0].annual_minor, 3_363_138);
        assert_eq!(draft.allowances[0].amount_minor, 2_691);
        assert_eq!(validate_version(&draft), Vec::<String>::new());

        assert!(
            offer_uplift_draft(
                &published,
                Uuid::from_u128(100),
                2,
                ymd(2027, 4, 1),
                20_000,
                "m"
            )
            .is_err()
        );
    }

    fn has(problems: &[String], wanted: &str) -> bool {
        problems.iter().any(|p| p.contains(wanted))
    }

    #[test]
    fn counts_lengths_and_ranges_beyond_the_limits_are_each_named() {
        let mut bad = sample_draft();
        bad.scale_key = "x".repeat(65);
        let point = bad.bands[1].pay_points[0].clone();
        bad.bands[1].pay_points = (1..=u16::try_from(MAX_POINTS_PER_BAND).expect("small") + 1)
            .map(|order| PayPoint {
                order,
                ..point.clone()
            })
            .collect();
        bad.bands[1].pay_points[0].years_to_next = Some(0);
        bad.bands[1].pay_points[1].annual_minor = -1;
        bad.bands[0].code = "x".repeat(25);
        let repeated = bad.bands[0].clone();
        bad.bands.extend((0..MAX_BANDS).map(|_| repeated.clone()));
        let allowance = bad.allowances[0].clone();
        bad.allowances = (0..=MAX_ALLOWANCES).map(|_| allowance.clone()).collect();
        bad.allowances[0].code = "Not A Slug".to_string();
        let problems = validate_version(&bad);
        for wanted in [
            "scale_key",
            "bands are allowed",
            "band code must be 1 to 24",
            "exceeds the limit of",
            "years_to_next must be between",
            "annual_minor must be between",
            "allowances are allowed",
            "valid lowercase slug",
        ] {
            assert!(has(&problems, wanted), "{wanted}: {problems:?}");
        }
    }

    #[test]
    fn retiring_correcting_and_uplifting_refuse_with_the_reason() {
        let draft = sample_draft();
        assert!(check_retire(&draft).unwrap_err().contains("draft"));

        let mut prior = sample_draft();
        prior.state = ScaleState::Published;
        let mut correction = sample_draft();
        correction.pid = Uuid::from_u128(11);
        correction.version_number = 2;
        correction.corrects_version = Some(prior.pid);
        correction.organization_ref =
            Some("organization:00000000-0000-4000-8000-000000000001".to_string());
        let problems = check_correction(&prior, &correction).unwrap_err();
        assert!(has(&problems, "same organization scope"), "{problems:?}");

        let uplift = |base: &ScaleVersion, bp, maker| {
            offer_uplift_draft(base, Uuid::from_u128(12), 2, ymd(2027, 4, 1), bp, maker)
        };
        assert_eq!(uplift(&draft, 0, " "), Err("maker is required".to_string()));
        let mut huge = sample_draft();
        huge.bands[0].pay_points[0].annual_minor = i64::MAX;
        assert!(
            uplift(&huge, MAX_UPLIFT_BP, "hr:maker")
                .unwrap_err()
                .contains("exceeds")
        );
    }

    #[test]
    fn a_version_at_every_limit_is_valid() {
        let mut version = sample_draft();
        version.scale_key = "k".repeat(64);
        version.organization_ref = Some("organization:trust".to_string());
        version.effective_to = Some(version.effective_from);
        let point = |order: usize, last: usize| PayPoint {
            order: u16::try_from(order).expect("small"),
            annual_minor: 2_000_000,
            years_to_next: (order < last).then_some(1),
        };
        version.bands = (1..=MAX_BANDS)
            .map(|n| ScaleBand {
                code: format!("b{n}"),
                display_order: u16::try_from(n).expect("small"),
                closed: false,
                pay_points: (1..=MAX_POINTS_PER_BAND)
                    .map(|o| point(o, MAX_POINTS_PER_BAND))
                    .collect(),
            })
            .collect();
        version.allowances = (1..=MAX_ALLOWANCES)
            .map(|n| ScaleAllowance {
                code: format!("a{n}"),
                name: "Allowance".to_string(),
                amount_minor: 1,
            })
            .collect();
        assert_eq!(validate_version(&version), Vec::<String>::new());
    }
}

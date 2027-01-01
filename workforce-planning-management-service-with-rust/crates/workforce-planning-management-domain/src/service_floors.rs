//! **Products and services as demand, and critical-service floors** (WPM-R258),
//! DB-free and clock-free.
//!
//! A demand claim may name a `programme:`, `product:`, or `service:` URN (plus `thing:`,
//! the legacy programme reference used by the PPM bridge). A critical service can carry
//! a minimum FTE requirement per pool; if active demand from everything else leaves less
//! than that minimum, the pool-month reports `below_floor` as an advisory bottleneck
//! warning (it never blocks a claim). Operations reservations may also be broken down by
//! service so "kept for running live services" names which services are covered.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::capacity::{CellStatus, FULL_BP, MAX_FTE_CENTI};

/// Longest accepted demand-source URN.
pub const MAX_SOURCE_LEN: usize = 200_usize;

/// What kind of thing makes a demand claim (WPM-R258).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DemandSourceKind {
    /// A programme (`programme:<id>` or legacy `thing:<id>`).
    Programme,
    /// A product (`product:<id>`).
    Product,
    /// A live service (`service:<id>`).
    Service,
}

impl DemandSourceKind {
    /// Wire token for this demand source kind.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Programme => "programme",
            Self::Product => "product",
            Self::Service => "service",
        }
    }
}

/// A parsed, validated demand source reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemandSource {
    /// The kind inferred from the URN prefix.
    pub kind: DemandSourceKind,
    /// The URN as it is kept (`thing:...`, `product:...`, or `service:...`): see [`canonical_demand_source`].
    pub urn: String,
}

/// A demand source as it is kept and compared: trimmed, and one programme under one name (WPM-R258, WPM-D308). `thing:<id>`
/// is the family's programme reference (`spec/cross-app-bridges.md`), so `programme:<id>`, as it may be typed, becomes that.
/// It checks nothing: see [`parse_demand_source`].
#[must_use]
pub fn canonical_demand_source(raw: &str) -> String {
    let trimmed = raw.trim();
    match trimmed.strip_prefix("programme:") {
        Some(id) if !id.is_empty() => format!("thing:{id}"),
        _ => trimmed.to_string(),
    }
}

/// Parse and validate a demand source URN (`programme:`, `product:`, `service:`, or `thing:`).
///
/// # Errors
/// Explains why the reference is invalid.
pub fn parse_demand_source(raw: &str) -> Result<DemandSource, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().count() > MAX_SOURCE_LEN {
        return Err(format!(
            "demand source must be 1 to {MAX_SOURCE_LEN} characters"
        ));
    }
    if trimmed.chars().any(char::is_whitespace) {
        return Err("demand source must not contain whitespace".to_string());
    }
    let Some((prefix, rest)) = trimmed.split_once(':') else {
        return Err(
            "demand source must be a programme:, product:, service:, or thing: URN".to_string(),
        );
    };
    if rest.is_empty() {
        return Err("demand source identifier after ':' must not be empty".to_string());
    }
    let kind = match prefix {
        "programme" | "thing" => DemandSourceKind::Programme,
        "product" => DemandSourceKind::Product,
        "service" => DemandSourceKind::Service,
        _ => {
            return Err(format!(
                "unsupported demand source kind '{prefix}'; expected programme, product, service, or thing"
            ));
        }
    };
    Ok(DemandSource {
        kind,
        urn: canonical_demand_source(trimmed),
    })
}

/// A critical-service minimum FTE requirement on one skill pool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceFloor {
    /// The service URN (`service:<id>`).
    pub service_ref: String,
    /// The skill pool this minimum applies to.
    pub pool_pid: Uuid,
    /// Whether this service is marked critical (only critical services trigger `below_floor`).
    pub critical: bool,
    /// Minimum FTE needed to run safely, in hundredths (`100` = 1.00 FTE).
    pub minimum_fte_centi: i64,
}

/// Validate a [`ServiceFloor`] definition.
///
/// # Errors
/// Returns every validation problem found.
pub fn validate_service_floor(item: &ServiceFloor) -> Result<(), Vec<String>> {
    let mut problems = Vec::new();
    match parse_demand_source(&item.service_ref) {
        Ok(src) if src.kind == DemandSourceKind::Service => {}
        Ok(_) => problems.push("service_ref must be a service: URN".to_string()),
        Err(msg) => problems.push(msg),
    }
    if !(1_i64..=MAX_FTE_CENTI).contains(&item.minimum_fte_centi) {
        problems.push(format!(
            "minimum_fte_centi must be between 1 and {MAX_FTE_CENTI}"
        ));
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems)
    }
}

/// One active claim against a pool in a single month.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveClaim {
    /// Demand source URN (`programme:`, `product:`, `service:`, or `thing:`).
    pub source_ref: String,
    /// Active claimed FTE in hundredths.
    pub fte_centi: i64,
}

/// Standing of one critical service against its pool-month minimum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FloorStanding {
    /// Remaining firm supply after other active demand meets the minimum.
    Met,
    /// Remaining firm supply after other active demand falls short of the minimum.
    BelowFloor,
    /// Cannot be determined because demand is unknown or an unanswered partner could cover the gap.
    Unknown,
}

impl FloorStanding {
    /// Wire token.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Met => "met",
            Self::BelowFloor => "below_floor",
            Self::Unknown => "unknown",
        }
    }
}

/// Per-service minimum evaluation for a single pool-month.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ServiceFloorResult {
    /// The critical service URN.
    pub service_ref: String,
    /// Required minimum in centi-FTE.
    pub minimum_fte_centi: i64,
    /// Active demand from all *other* sources in centi-FTE (`None` when demand is unknown).
    pub other_demand_centi: Option<i64>,
    /// What the pool's operations reservation holds for this service this month, in centi-FTE (WPM-D305).
    pub own_reservation_centi: i64,
    /// Firm supply remaining for this service after other active demand, with what is held for it (`None` when unknown).
    pub remaining_for_service_centi: Option<i64>,
    /// Shortfall below the minimum (`Some(0)` when met, `Some(n)` when `BelowFloor`, `None` when `Unknown`).
    pub shortfall_centi: Option<i64>,
    /// Resulting standing.
    pub standing: FloorStanding,
}

/// Summary of all critical-service floors for one pool-month.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PoolMonthFloorCheck {
    /// Underlying capacity cell status (`fits`, `fits_with_partners`, `over`, or `unknown`).
    pub cell_status: &'static str,
    /// True if any critical service on this pool is `BelowFloor` in this month.
    pub below_floor: bool,
    /// True if any critical service is `Unknown` and none is definitively `BelowFloor`.
    pub floor_unknown: bool,
    /// One entry per critical service floor configured for this pool.
    pub services: Vec<ServiceFloorResult>,
}

/// Evaluate every critical service minimum for one pool-month (WPM-R258).
///
/// Non-critical floors are ignored. For each critical service:
/// - If `!demand_known` (e.g. a silent peer), standing is [`FloorStanding::Unknown`].
/// - Otherwise `other_demand` is the sum of active claims whose `source_ref` differs from
///   `service_ref`, and `remaining` is `supply_centi + firm_partner_centi - other_demand`, plus what `held` has for
///   `service_ref`: the supply is what is left after the operations reservation, and a service's own slice of that
///   reservation is there for it. Another service's slice and the unassigned part are not.
/// - If `remaining` covers `minimum_fte_centi`, standing is [`FloorStanding::Met`] regardless
///   of whether another partner is still unanswered.
/// - Otherwise, if `cell_status == CellStatus::Unknown` (an unanswered partner could still
///   cover the gap), standing is [`FloorStanding::Unknown`]; else [`FloorStanding::BelowFloor`].
///
/// Returns `None` on arithmetic overflow.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "The figures of one pool-month, each named; a struct would only move the list"
)]
pub fn evaluate_pool_month_floors(
    pool_pid: Uuid,
    cell_status: CellStatus,
    demand_known: bool,
    supply_centi: i64,
    firm_partner_centi: i64,
    active_claims: &[ActiveClaim],
    floors: &[ServiceFloor],
    held: &BTreeMap<String, i64>,
) -> Option<PoolMonthFloorCheck> {
    let total_firm = supply_centi.checked_add(firm_partner_centi)?;
    let mut results = Vec::new();
    let mut any_below = false;
    let mut any_unknown = false;

    for cfg in floors {
        if cfg.pool_pid != pool_pid || !cfg.critical {
            continue;
        }
        let own = held.get(&cfg.service_ref).copied().unwrap_or(0_i64);
        if !demand_known {
            any_unknown = true;
            results.push(ServiceFloorResult {
                service_ref: cfg.service_ref.clone(),
                minimum_fte_centi: cfg.minimum_fte_centi,
                other_demand_centi: None,
                own_reservation_centi: own,
                remaining_for_service_centi: None,
                shortfall_centi: None,
                standing: FloorStanding::Unknown,
            });
            continue;
        }

        let mut other_demand = 0_i64;
        for claim in active_claims {
            if claim.source_ref != cfg.service_ref {
                other_demand = other_demand.checked_add(claim.fte_centi)?;
            }
        }
        let remaining = total_firm.checked_sub(other_demand)?.checked_add(own)?;
        let required = cfg.minimum_fte_centi;

        if remaining >= required {
            results.push(ServiceFloorResult {
                service_ref: cfg.service_ref.clone(),
                minimum_fte_centi: required,
                other_demand_centi: Some(other_demand),
                own_reservation_centi: own,
                remaining_for_service_centi: Some(remaining),
                shortfall_centi: Some(0_i64),
                standing: FloorStanding::Met,
            });
        } else if cell_status == CellStatus::Unknown {
            any_unknown = true;
            results.push(ServiceFloorResult {
                service_ref: cfg.service_ref.clone(),
                minimum_fte_centi: required,
                other_demand_centi: Some(other_demand),
                own_reservation_centi: own,
                remaining_for_service_centi: Some(remaining),
                shortfall_centi: None,
                standing: FloorStanding::Unknown,
            });
        } else {
            let shortfall = required.checked_sub(remaining)?;
            any_below = true;
            results.push(ServiceFloorResult {
                service_ref: cfg.service_ref.clone(),
                minimum_fte_centi: required,
                other_demand_centi: Some(other_demand),
                own_reservation_centi: own,
                remaining_for_service_centi: Some(remaining),
                shortfall_centi: Some(shortfall),
                standing: FloorStanding::BelowFloor,
            });
        }
    }

    Some(PoolMonthFloorCheck {
        cell_status: cell_status.as_str(),
        below_floor: any_below,
        floor_unknown: !any_below && any_unknown,
        services: results,
    })
}

/// One service's share of a pool's operations reservation (WPM-R258).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceReservation {
    /// The service URN (`service:<id>`).
    pub service_ref: String,
    /// Basis points of gross pool supply reserved for this service (`1..=10_000`).
    pub reservation_bp: i32,
}

/// Resolved operations reservation split across named services plus any unassigned remainder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReservationBreakdown {
    /// Total pool operations reservation in basis points.
    pub total_reservation_bp: i32,
    /// Per-service shares in basis points and centi-FTE (from gross supply).
    pub by_service: Vec<ServiceReservationSlice>,
    /// Basis points of the pool reservation not attributed to a specific service.
    pub unassigned_bp: i32,
    /// Centi-FTE corresponding to `unassigned_bp`.
    pub unassigned_centi: i64,
}

/// One service's computed operations reservation slice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ServiceReservationSlice {
    /// The service URN.
    pub service_ref: String,
    /// Basis points reserved.
    pub reservation_bp: i32,
    /// Centi-FTE reserved (`gross_supply_centi * reservation_bp / 10_000`, rounded half away from zero).
    pub reserved_centi: i64,
}

/// Validate that per-service reservation slices fit within `pool_reservation_bp`.
///
/// # Errors
/// Returns every validation problem found.
pub fn validate_service_reservations(
    pool_reservation_bp: i32,
    slices: &[ServiceReservation],
) -> Result<(), Vec<String>> {
    let mut problems = Vec::new();
    if !(0_i32..=FULL_BP).contains(&pool_reservation_bp) {
        problems.push(format!(
            "pool operations_reservation_bp must be between 0 and {FULL_BP}"
        ));
    }
    let mut seen = BTreeSet::new();
    let mut total_bp = 0_i32;
    for slice in slices {
        match parse_demand_source(&slice.service_ref) {
            Ok(src) if src.kind == DemandSourceKind::Service => {
                if !seen.insert(src.urn) {
                    problems.push(format!(
                        "duplicate service reservation for {}",
                        slice.service_ref
                    ));
                }
            }
            Ok(_) => problems.push(format!(
                "reservation '{}' must be a service: URN",
                slice.service_ref
            )),
            Err(msg) => problems.push(msg),
        }
        if !(1_i32..=FULL_BP).contains(&slice.reservation_bp) {
            problems.push(format!(
                "reservation_bp for {} must be between 1 and {FULL_BP}",
                slice.service_ref
            ));
        } else if let Some(next) = total_bp.checked_add(slice.reservation_bp) {
            total_bp = next;
        } else {
            problems.push("total service reservation basis points overflowed".to_string());
        }
    }
    if total_bp > pool_reservation_bp {
        problems.push(format!(
            "service reservations sum to {total_bp} bp, exceeding pool operations_reservation_bp ({pool_reservation_bp})"
        ));
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems)
    }
}

fn bp_of_centi(gross_centi: i64, bp: i32) -> Option<i64> {
    let numerator = i128::from(gross_centi).checked_mul(i128::from(bp))?;
    let half = i128::from(FULL_BP).checked_div(2_i128)?;
    let rounded = numerator
        .checked_add(half)?
        .checked_div(i128::from(FULL_BP))?;
    i64::try_from(rounded).ok()
}

/// Break a pool's operations reservation down by service against `gross_supply_centi`.
///
/// # Errors
/// Returns validation errors or overflow.
pub fn reservation_breakdown(
    gross_supply_centi: i64,
    pool_reservation_bp: i32,
    slices: &[ServiceReservation],
) -> Result<ReservationBreakdown, Vec<String>> {
    validate_service_reservations(pool_reservation_bp, slices)?;
    if gross_supply_centi < 0_i64 {
        return Err(vec!["gross_supply_centi must not be negative".to_string()]);
    }
    let mut allocated_bp = 0_i32;
    let mut by_service = Vec::with_capacity(slices.len());
    for slice in slices {
        allocated_bp = allocated_bp
            .checked_add(slice.reservation_bp)
            .ok_or_else(|| vec!["reservation_bp overflow".to_string()])?;
        let reserved_centi = bp_of_centi(gross_supply_centi, slice.reservation_bp)
            .ok_or_else(|| vec!["reserved centi-FTE overflow".to_string()])?;
        by_service.push(ServiceReservationSlice {
            service_ref: slice.service_ref.trim().to_string(),
            reservation_bp: slice.reservation_bp,
            reserved_centi,
        });
    }
    let unassigned_bp = pool_reservation_bp
        .checked_sub(allocated_bp)
        .ok_or_else(|| vec!["unassigned_bp underflow".to_string()])?;
    let unassigned_centi = bp_of_centi(gross_supply_centi, unassigned_bp)
        .ok_or_else(|| vec!["unassigned centi-FTE overflow".to_string()])?;
    Ok(ReservationBreakdown {
        total_reservation_bp: pool_reservation_bp,
        by_service,
        unassigned_bp,
        unassigned_centi,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pool() -> Uuid {
        Uuid::from_u128(42)
    }

    fn critical_service(min_fte: i64) -> ServiceFloor {
        ServiceFloor {
            service_ref: "service:emergency-care".to_string(),
            pool_pid: pool(),
            critical: true,
            minimum_fte_centi: min_fte,
        }
    }

    #[test]
    fn demand_source_accepts_programme_product_service_and_legacy_thing() {
        assert_eq!(
            parse_demand_source("programme:digital-front-door")
                .unwrap()
                .kind,
            DemandSourceKind::Programme
        );
        assert_eq!(
            parse_demand_source("thing:00000000-0000-4000-8000-000000000001")
                .unwrap()
                .kind,
            DemandSourceKind::Programme
        );
        assert_eq!(
            parse_demand_source("product:patient-portal").unwrap().kind,
            DemandSourceKind::Product
        );
        assert_eq!(
            parse_demand_source("service:emergency-care").unwrap().kind,
            DemandSourceKind::Service
        );
        assert!(parse_demand_source("person:123").is_err());
        assert!(parse_demand_source("service:").is_err());
        assert!(parse_demand_source("service:has space").is_err());
        assert!(parse_demand_source("").is_err());
    }

    #[test]
    fn a_programme_has_one_name() {
        for typed in ["programme:p-1", " thing:p-1 ", "thing:p-1"] {
            assert_eq!(canonical_demand_source(typed), "thing:p-1", "{typed}");
            assert_eq!(
                parse_demand_source(typed).unwrap().urn,
                "thing:p-1",
                "{typed}"
            );
        }
        // Only that prefix is rewritten, and nothing is checked here.
        for kept in [
            "programme:",
            "product:p-1",
            "project:p-1",
            "not a reference",
        ] {
            assert_eq!(canonical_demand_source(kept), kept);
        }
    }

    #[test]
    fn service_floor_validation_requires_service_urn_and_positive_minimum() {
        assert!(validate_service_floor(&critical_service(200)).is_ok());

        let bad_kind = ServiceFloor {
            service_ref: "product:portal".to_string(),
            pool_pid: pool(),
            critical: true,
            minimum_fte_centi: 0,
        };
        let errs = validate_service_floor(&bad_kind).unwrap_err();
        assert_eq!(errs.len(), 2);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "The whole table of cases in one place"
    )]
    fn every_combination_of_four_cell_results_with_a_critical_floor() {
        let floors = vec![critical_service(300)]; // critical service needs 3.00 FTE

        // Matrix across all 4 CellStatus values x (remaining covers minimum vs remaining short).
        let cases = [
            // 1. Fits, remaining = 500 - 150 = 350 >= 300 -> Met
            (
                CellStatus::Fits,
                500,
                0,
                150,
                FloorStanding::Met,
                false,
                false,
                Some(0),
            ),
            // 2. Fits, remaining = 500 - 250 = 250 < 300 -> BelowFloor (shortfall 50)
            (
                CellStatus::Fits,
                500,
                0,
                250,
                FloorStanding::BelowFloor,
                true,
                false,
                Some(50),
            ),
            // 3. FitsWithPartners, remaining = (200 + 250) - 100 = 350 >= 300 -> Met
            (
                CellStatus::FitsWithPartners,
                200,
                250,
                100,
                FloorStanding::Met,
                false,
                false,
                Some(0),
            ),
            // 4. FitsWithPartners, remaining = (200 + 150) - 100 = 250 < 300 -> BelowFloor (shortfall 50)
            (
                CellStatus::FitsWithPartners,
                200,
                150,
                100,
                FloorStanding::BelowFloor,
                true,
                false,
                Some(50),
            ),
            // 5. Over, remaining = 400 - 100 = 300 >= 300 -> Met (exact boundary)
            (
                CellStatus::Over,
                400,
                0,
                100,
                FloorStanding::Met,
                false,
                false,
                Some(0),
            ),
            // 6. Over, remaining = 400 - 220 = 180 < 300 -> BelowFloor (shortfall 120)
            (
                CellStatus::Over,
                400,
                0,
                220,
                FloorStanding::BelowFloor,
                true,
                false,
                Some(120),
            ),
            // 7. Unknown (unanswered partner), remaining = (300 + 100) - 50 = 350 >= 300 -> Met
            (
                CellStatus::Unknown,
                300,
                100,
                50,
                FloorStanding::Met,
                false,
                false,
                Some(0),
            ),
            // 8. Unknown (unanswered partner), remaining = (200 + 50) - 100 = 150 < 300 -> Unknown
            (
                CellStatus::Unknown,
                200,
                50,
                100,
                FloorStanding::Unknown,
                false,
                true,
                None,
            ),
        ];

        for (
            status,
            supply,
            partner,
            other_fte,
            expected_standing,
            expected_below,
            expected_unk,
            expected_shortfall,
        ) in cases
        {
            let claims = vec![
                ActiveClaim {
                    source_ref: "programme:other-work".to_string(),
                    fte_centi: other_fte,
                },
                // The service's own active claim does NOT count as "other active demand".
                ActiveClaim {
                    source_ref: "service:emergency-care".to_string(),
                    fte_centi: 250,
                },
            ];
            let check = evaluate_pool_month_floors(
                pool(),
                status,
                true,
                supply,
                partner,
                &claims,
                &floors,
                &BTreeMap::new(),
            )
            .expect("evaluation");
            assert_eq!(check.cell_status, status.as_str());
            assert_eq!(check.below_floor, expected_below, "status={status:?}");
            assert_eq!(check.floor_unknown, expected_unk, "status={status:?}");
            assert_eq!(check.services.len(), 1);
            assert_eq!(
                check.services[0].standing, expected_standing,
                "status={status:?}"
            );
            assert_eq!(
                check.services[0].shortfall_centi, expected_shortfall,
                "status={status:?}"
            );
            assert_eq!(check.services[0].other_demand_centi, Some(other_fte));
        }
    }

    #[test]
    fn unknown_demand_always_yields_unknown_and_non_critical_or_other_pool_floors_are_ignored() {
        let floors = vec![
            critical_service(300),
            ServiceFloor {
                service_ref: "service:non-critical".to_string(),
                pool_pid: pool(),
                critical: false,
                minimum_fte_centi: 500,
            },
            ServiceFloor {
                service_ref: "service:other-pool".to_string(),
                pool_pid: Uuid::from_u128(999),
                critical: true,
                minimum_fte_centi: 500,
            },
        ];
        let check = evaluate_pool_month_floors(
            pool(),
            CellStatus::Unknown,
            false,
            1_000,
            0,
            &[],
            &floors,
            &BTreeMap::new(),
        )
        .expect("unknown demand evaluation");
        assert!(!check.below_floor);
        assert!(check.floor_unknown);
        assert_eq!(check.services.len(), 1);
        assert_eq!(check.services[0].standing, FloorStanding::Unknown);
        assert_eq!(check.services[0].other_demand_centi, None);
    }

    #[test]
    fn a_services_own_slice_counts_toward_its_floor_and_no_other() {
        let other = ServiceFloor {
            service_ref: "service:pathology".to_string(),
            ..critical_service(300)
        };
        let floors = [critical_service(300), other];
        let held = BTreeMap::from([("service:emergency-care".to_string(), 400_i64)]);
        let claims = [ActiveClaim {
            source_ref: "thing:p-1".to_string(),
            fte_centi: 500,
        }];
        let check = evaluate_pool_month_floors(
            pool(),
            CellStatus::Fits,
            true,
            600,
            0,
            &claims,
            &floors,
            &held,
        )
        .expect("evaluation");
        let [own, none] = check.services.as_slice() else {
            panic!("two floors: {check:?}");
        };
        assert_eq!(own.standing, FloorStanding::Met);
        assert_eq!(own.own_reservation_centi, 400);
        assert_eq!(own.remaining_for_service_centi, Some(500));
        assert_eq!(none.standing, FloorStanding::BelowFloor);
        assert_eq!(none.own_reservation_centi, 0);
        assert_eq!(none.shortfall_centi, Some(200));
    }

    #[test]
    fn operations_reservation_breakdown_checks_bounds_and_keeps_unassigned_explicit() {
        let slices = vec![
            ServiceReservation {
                service_ref: "service:emergency-care".to_string(),
                reservation_bp: 1_500, // 15%
            },
            ServiceReservation {
                service_ref: "service:pathology-lab".to_string(),
                reservation_bp: 500, // 5%
            },
        ];
        // Pool has 25% ops reservation on 10.00 FTE (1000 centi-FTE):
        // emergency-care = 150, pathology = 50, unassigned = 5% = 50.
        let breakdown = reservation_breakdown(1_000, 2_500, &slices).expect("valid breakdown");
        assert_eq!(breakdown.by_service.len(), 2);
        assert_eq!(breakdown.by_service[0].reserved_centi, 150);
        assert_eq!(breakdown.by_service[1].reserved_centi, 50);
        assert_eq!(breakdown.unassigned_bp, 500);
        assert_eq!(breakdown.unassigned_centi, 50);

        // Exceeding pool reservation is refused.
        let too_much = reservation_breakdown(1_000, 1_800, &slices).unwrap_err();
        assert!(too_much.iter().any(|e| e.contains("exceeding")));

        // Duplicate service or non-service URN is refused.
        let bad = vec![
            ServiceReservation {
                service_ref: "service:emergency-care".to_string(),
                reservation_bp: 500,
            },
            ServiceReservation {
                service_ref: "service:emergency-care".to_string(),
                reservation_bp: 500,
            },
            ServiceReservation {
                service_ref: "programme:not-a-service".to_string(),
                reservation_bp: 500,
            },
        ];
        let errs = reservation_breakdown(1_000, 2_500, &bad).unwrap_err();
        assert!(errs.iter().any(|e| e.contains("duplicate")));
        assert!(errs.iter().any(|e| e.contains("service: URN")));
    }

    #[test]
    fn wire_tokens_match_the_serialized_form() {
        for kind in [
            DemandSourceKind::Programme,
            DemandSourceKind::Product,
            DemandSourceKind::Service,
        ] {
            assert_eq!(
                serde_json::to_value(kind).expect("token"),
                serde_json::Value::from(kind.as_str())
            );
        }
        for standing in [
            FloorStanding::Met,
            FloorStanding::BelowFloor,
            FloorStanding::Unknown,
        ] {
            assert_eq!(
                serde_json::to_value(standing).expect("token"),
                serde_json::Value::from(standing.as_str())
            );
        }
    }

    #[test]
    fn bad_references_shares_and_supply_are_refused_with_what_is_wrong() {
        let floor = ServiceFloor {
            service_ref: "no-prefix".to_string(),
            ..critical_service(100)
        };
        let problems = validate_service_floor(&floor).unwrap_err();
        assert!(problems[0].contains("URN"), "{problems:?}");

        let slices = [ServiceReservation {
            service_ref: "no-prefix".to_string(),
            reservation_bp: 0,
        }];
        let problems = validate_service_reservations(-1, &slices).unwrap_err();
        assert!(
            problems
                .iter()
                .any(|p| p.contains("pool operations_reservation_bp"))
        );
        assert!(problems.iter().any(|p| p.contains("URN")));
        assert!(
            problems
                .iter()
                .any(|p| p.contains("reservation_bp for no-prefix"))
        );

        assert_eq!(
            reservation_breakdown(-1, 1_000, &[]),
            Err(vec!["gross_supply_centi must not be negative".to_string()])
        );
    }

    #[test]
    fn service_reservations_may_use_all_of_the_pools_reservation() {
        let slices = [ServiceReservation {
            service_ref: "service:emergency-care".to_string(),
            reservation_bp: 2_000,
        }];
        assert_eq!(validate_service_reservations(2_000, &slices), Ok(()));
        assert!(validate_service_reservations(1_999, &slices).is_err());
    }

    #[test]
    fn a_source_is_at_most_the_stated_length_and_a_pool_may_have_no_supply() {
        let longest = format!("thing:{}", "a".repeat(MAX_SOURCE_LEN - 6));
        assert!(parse_demand_source(&longest).is_ok());
        let refused = parse_demand_source(&format!("{longest}a")).unwrap_err();
        assert!(refused.contains("characters"), "{refused}");
        assert!(reservation_breakdown(0, 1_000, &[]).is_ok());
    }
}

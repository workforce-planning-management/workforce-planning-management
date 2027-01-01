//! **Strategic workforce planning** (WPM-R36–R38, WPM-D26–D28): workforce
//! plans (draft worlds of aggregate hypothetical headcount), demand lines,
//! strategic objectives, the supply forecast and gap analysis, and the
//! alignment view. Pure rules in [`crate::rules::planning`].
//!
//! A plan never references a worker row (WPM-D26). The forecast is stated
//! assumptions plus arithmetic — with too little history it answers
//! `insufficient_history`, not an extrapolation (WPM-D27). Gaps are
//! aggregate and levers are suggestions (WPM-D28).

use super::{ensure_org_in_scope, ratio_json};
use axa::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

use super::{ensure_valid, record_rejection, unprocessable};
use crate::auth::{self, MaybeAuthUser};
use crate::models::_entities::{plan_demand_lines, workforce_plans};
use crate::models::{memberships, records};
use crate::rules::cost as cost_rules;
use crate::rules::planning as rules;
use crate::rules::talent as talent_rules;
use crate::validation::Problems;

/// A `{pid}` reference response.
#[derive(Serialize)]
struct PidRef {
    pid: String,
}

mod alignment;
mod cost;
mod demand_lines;
mod escalations;
mod forecast;
mod objectives;
mod org_shape;
mod plans;
mod staff;
mod tolerances;
mod versions;
// The sections share this module's imports and each other's handlers.
use self::alignment::{alignment, alignment_value};
use self::cost::{CostQuery, cost, cost_value};
use self::demand_lines::{remove_line, set_line};
use self::escalations::{
    decide_escalation, escalation_json, list_open_escalations, list_plan_escalations,
    raise_escalation, raise_level,
};
use self::forecast::{departments_of, forecast, forecast_value, resolve_attrition};
use self::objectives::{create_objective, set_line_objectives};
use self::org_shape::{get_target, organization_diff, set_target};
use self::plans::{
    create_plan, ensure_editable, get_plan, list_plans, plan_lines, role_titles, scoped_plan,
    set_status,
};
use self::staff::{
    converting_by_department, people_by_department, salaries_by_department,
    skill_levels_by_department,
};
use self::tolerances::{delete_tolerance, dimension_states, list_tolerances, set_tolerance};
use self::versions::{
    adopt_scenario, compare_versions, copy_scenario, list_versions, publish_version, set_levers,
    version_accuracy,
};

/// The workforce-planning routes.
pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api")
        .add("/workforce-plans", post(create_plan))
        .add("/workforce-plans", get(list_plans))
        .add("/workforce-plans/versions/compare", get(compare_versions))
        .add(
            "/workforce-plans/versions/{pid}/accuracy",
            get(version_accuracy),
        )
        .add("/workforce-plans/{pid}", get(get_plan))
        .add("/workforce-plans/{pid}/copy", post(copy_scenario))
        .add("/workforce-plans/{pid}/adopt", post(adopt_scenario))
        .add("/workforce-plans/{pid}/versions", get(list_versions))
        .add(
            "/workforce-plans/{pid}/versions/publish",
            post(publish_version),
        )
        .add("/workforce-plans/{pid}/levers", put(set_levers))
        .add("/workforce-plans/{pid}/status", post(set_status))
        .add("/workforce-plans/{pid}/demand-lines", put(set_line))
        .add(
            "/workforce-plans/{pid}/demand-lines/{line_pid}",
            delete(remove_line),
        )
        .add(
            "/workforce-plans/{pid}/demand-lines/{line_pid}/objectives",
            put(set_line_objectives),
        )
        .add("/workforce-plans/{pid}/objectives", post(create_objective))
        .add("/workforce-plans/{pid}/forecast", get(forecast))
        .add("/workforce-plans/{pid}/cost", get(cost))
        .add("/workforce-plans/{pid}/alignment", get(alignment))
        .add(
            "/workforce-plans/{pid}/target-organization",
            get(get_target).put(set_target),
        )
        .add(
            "/workforce-plans/{pid}/organization-diff",
            get(organization_diff),
        )
        .add("/workforce-plans/{pid}/tolerances", get(list_tolerances))
        .add(
            "/workforce-plans/{pid}/escalations",
            post(raise_escalation).get(list_plan_escalations),
        )
        .add("/escalations", get(list_open_escalations))
        .add("/escalations/{pid}/raise-level", post(raise_level))
        .add("/escalations/{pid}/decide", post(decide_escalation))
        .add(
            "/workforce-plans/{pid}/tolerances/{dimension}",
            put(set_tolerance).delete(delete_tolerance),
        )
}

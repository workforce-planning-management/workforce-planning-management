//! Scoring input and individual-measure guards (`WPM-R99`, `WPM-D67`, `WPM-D68`, `WPM-T169`).
//!
//! Two DB-free standing invariants:
//!
//! 1. **Forbidden score inputs:** no module implementing a score in `rules::scoring::REGISTER`
//!    (and no `inputs` description in the register) may reference protected characteristics,
//!    equality-monitoring declarations, date of birth, union membership or activity, sickness
//!    absence, leave, reasonable adjustments, or postcode.
//! 2. **No individual risk-of-loss / flight-risk measure (`S9`):** no individual attrition,
//!    leaving-probability, or flight-risk measure exists in the Rust code, migrations, or OpenAPI
//!    schema. The only pre-existing `risk_of_loss` token in the repository is the human-entered
//!    optional criticality field on `succession_plans` (cleared on incumbent erasure), pinned here
//!    so no worker-level or automated `risk_of_loss` measure can be added.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use workforce_planning_management::rules::scoring::REGISTER;

/// Identifier tokens or substrings that must never be inputs to any registered score.
const DENIED_SCORE_INPUTS: &[&str] = &[
    // Protected characteristics and equality monitoring (WPM-D74, WPM-D114)
    "equality_declaration",
    "equality_monitoring",
    "protected_characteristic",
    "ethnicity",
    "ethnic_origin",
    "religion",
    "sexual_orientation",
    "marital_status",
    "pregnancy",
    "maternity",
    "paternity",
    "gender_reassignment",
    "disability",
    "disabled",
    "date_of_birth",
    "birth_date",
    "dob",
    // Union membership or representative activity (WPM-D68)
    "union_member",
    "trade_union",
    "union_activity",
    "union_rep",
    "shop_steward",
    "steward",
    "check_off",
    "checkoff",
    // Sickness absence and leave
    "sickness",
    "sick_leave",
    "sick_days",
    "absence_days",
    "absence_rate",
    "leave_request",
    "leave_days",
    "annual_leave",
    // Reasonable adjustments
    "reasonable_adjustment",
    "adjustment_passport",
    "adjustments",
    // Geographic proxy
    "postcode",
    "postal_code",
    "zip_code",
];

/// Short words that name a protected characteristic or an absence measure, matched as whole words of an identifier (`worker_age`,
/// `sex`): as parts of a word they would catch `stage`, `usage` or `trace`.
const DENIED_SCORE_WORDS: &[&str] = &[
    "age",
    "sex",
    "gender",
    "race",
    "nationality",
    "belief",
    "married",
    "bradford",
];

/// Individual attrition / flight-risk identifiers banned everywhere in code, migrations, and API (WPM-D67).
const DENIED_INDIVIDUAL_MEASURES: &[&str] = &[
    "flight_risk",
    "flightrisk",
    "attrition_risk",
    "leaving_risk",
    "retention_risk",
    "churn_risk",
    "turnover_risk",
    "exit_risk",
    "leaving_probability",
    "quit_probability",
    "risk_of_loss_score",
    "individual_attrition",
    "predict_attrition",
    "riskofloss",
];

/// The pre-existing human-entered `succession_plans.risk_of_loss` role field (never computed, never
/// on a worker record, cleared on incumbent erasure). No other file may mention `risk_of_loss`.
const PINNED_SUCCESSION_RISK_OF_LOSS_FILES: &[&str] = &[
    "crates/workforce-planning-management-domain/src/talent.rs",
    "migrations/20260723000010_talent.sql",
    "src/controllers/development.rs",
    "src/controllers/intelligence.rs",
    "src/controllers/planning/alignment.rs",
    "src/controllers/privacy.rs",
    "src/models/_entities/succession_plans.rs",
    "src/openapi.rs",
    "../workforce-planning-management-ui-with-svelte/src/lib/api/openapi.json",
];

fn crate_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn strip_tests_and_comments(text: &str, is_rust: bool) -> String {
    let body = if is_rust {
        text.split("#[cfg(test)]").next().unwrap_or(text)
    } else {
        text
    };
    let mut out = String::with_capacity(body.len());
    for line in body.lines() {
        if is_rust {
            let trimmed = line.trim_start();
            if trimmed.starts_with("//") || trimmed.starts_with("/*") || trimmed.starts_with('*') {
                continue;
            }
            out.push_str(line.split("//").next().unwrap_or(line));
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

fn forbidden_input_breaches(text: &str, is_rust: bool) -> Vec<String> {
    let cleaned = strip_tests_and_comments(text, is_rust).to_lowercase();
    let tokens: BTreeSet<&str> = cleaned
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|t| !t.is_empty())
        .collect();
    let mut hits = Vec::new();
    for &denied in DENIED_SCORE_INPUTS {
        if tokens.contains(denied)
            || (denied.len() > 4 && tokens.iter().any(|t| t.contains(denied)))
        {
            hits.push(denied.to_string());
        }
    }
    for &denied in DENIED_SCORE_WORDS {
        if tokens
            .iter()
            .any(|t| t.split('_').any(|word| word == denied))
        {
            hits.push(denied.to_string());
        }
    }
    hits.sort();
    hits.dedup();
    hits
}

fn individual_measure_breaches(
    text: &str,
    is_rust: bool,
    allow_succession_rol: bool,
) -> Vec<String> {
    let cleaned = strip_tests_and_comments(text, is_rust).to_lowercase();
    let mut hits = Vec::new();
    for &denied in DENIED_INDIVIDUAL_MEASURES {
        if cleaned.contains(denied) {
            hits.push(denied.to_string());
        }
    }
    if !allow_succession_rol && cleaned.contains("risk_of_loss") {
        hits.push("risk_of_loss".to_string());
    }
    hits.sort();
    hits.dedup();
    hits
}

fn collect_files(dir: &Path, extensions: &[&str], out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut list: Vec<_> = entries.flatten().collect();
    list.sort_by_key(fs::DirEntry::path);
    for entry in list {
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, extensions, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| extensions.contains(&e))
        {
            out.push(path);
        }
    }
}

/// Every module named by `rules::scoring::REGISTER` (and the register's own `inputs` text) is free
/// of forbidden input fields (`WPM-R99`, `WPM-D68`, `WPM-T169`).
#[test]
fn no_registered_score_uses_a_forbidden_input_field() {
    let domain_src = crate_root().join("crates/workforce-planning-management-domain/src");
    let mut module_files = BTreeSet::new();

    for entry in REGISTER {
        let desc_hits = forbidden_input_breaches(entry.inputs, false);
        assert!(
            desc_hits.is_empty(),
            "score {} ({}) names forbidden inputs in REGISTER.inputs: {desc_hits:?}",
            entry.id,
            entry.name
        );
        for code_ref in entry.code {
            let parts: Vec<&str> = code_ref.split("::").collect();
            assert!(
                parts.len() >= 2 && parts[0] == "rules",
                "unexpected REGISTER code reference: {code_ref}"
            );
            let module = parts[1];
            let file = domain_src.join(format!("{module}.rs"));
            assert!(
                file.is_file(),
                "REGISTER code reference `{code_ref}` does not resolve to {}",
                file.display()
            );
            module_files.insert(file);
        }
    }

    assert!(
        module_files.len() >= 8,
        "expected at least 8 scoring modules from REGISTER, found {}",
        module_files.len()
    );

    let mut failures = Vec::new();
    for path in module_files {
        let text = fs::read_to_string(&path).unwrap();
        let hits = forbidden_input_breaches(&text, true);
        if !hits.is_empty() {
            failures.push(format!("{}: {hits:?}", path.display()));
        }
    }
    assert!(
        failures.is_empty(),
        "registered scoring modules reference forbidden input fields (WPM-R99, WPM-D68):\n  {}",
        failures.join("\n  ")
    );
}

/// No individual flight-risk or risk-of-loss measure (`S9`) exists in Rust code, migrations, or
/// OpenAPI (`WPM-R99`, `WPM-D67`, `WPM-T169`).
#[test]
fn no_individual_flight_risk_or_new_risk_of_loss_measure_exists() {
    let root = crate_root();
    let pinned: BTreeSet<PathBuf> = PINNED_SUCCESSION_RISK_OF_LOSS_FILES
        .iter()
        .map(|rel| {
            root.join(rel)
                .canonicalize()
                .unwrap_or_else(|_| root.join(rel))
        })
        .collect();

    let mut files = Vec::new();
    collect_files(&root.join("src"), &["rs"], &mut files);
    collect_files(
        &root.join("crates/workforce-planning-management-domain/src"),
        &["rs"],
        &mut files,
    );
    collect_files(&root.join("migrations"), &["sql"], &mut files);
    let openapi =
        root.join("../workforce-planning-management-ui-with-svelte/src/lib/api/openapi.json");
    if openapi.is_file() {
        files.push(openapi);
    }

    assert!(files.len() > 200, "scanned too few files: {}", files.len());

    let mut failures = Vec::new();
    let mut seen_pinned = BTreeSet::new();

    for path in files {
        let canon = path.canonicalize().unwrap_or_else(|_| path.clone());
        let is_rust = path.extension().is_some_and(|e| e == "rs");
        let allow_rol = pinned.contains(&canon);
        let text = fs::read_to_string(&path).unwrap();
        if allow_rol
            && strip_tests_and_comments(&text, is_rust)
                .to_lowercase()
                .contains("risk_of_loss")
        {
            seen_pinned.insert(canon);
        }
        let hits = individual_measure_breaches(&text, is_rust, allow_rol);
        if !hits.is_empty() {
            failures.push(format!("{}: {hits:?}", path.display()));
        }
    }

    // Ensure the workers entity carries no `risk_of_loss` column.
    let workers_entity = fs::read_to_string(root.join("src/models/_entities/workers.rs")).unwrap();
    assert!(
        !strip_tests_and_comments(&workers_entity, true)
            .to_lowercase()
            .contains("risk_of_loss"),
        "workers entity must never carry a risk_of_loss column"
    );

    assert!(
        failures.is_empty(),
        "banned individual flight-risk / risk-of-loss measure found (WPM-D67):\n  {}",
        failures.join("\n  ")
    );
    let stale: Vec<PathBuf> = pinned.difference(&seen_pinned).cloned().collect();
    assert!(
        stale.is_empty(),
        "stale PINNED_SUCCESSION_RISK_OF_LOSS_FILES entries (remove them): {stale:?}"
    );
}

/// Mutation checks: both guards fail when a forbidden input or individual risk measure is introduced
/// and pass on clean scoring code (`WPM-T169`).
#[test]
fn scoring_guards_catch_injected_forbidden_inputs_and_flight_risk_measures() {
    let clean = "pub fn fit_score(met: usize, total: usize) -> Option<u32> { Some(100) }";
    assert!(forbidden_input_breaches(clean, true).is_empty());
    assert!(individual_measure_breaches(clean, true, false).is_empty());

    for sample in [
        "pub fn score(ethnicity: &str) -> u32 { 0 }",
        "pub fn score(union_member: bool) -> u32 { 0 }",
        "pub fn score(sickness_days: u32) -> u32 { 0 }",
        "pub fn score(annual_leave: u32) -> u32 { 0 }",
        "pub fn score(reasonable_adjustment: bool) -> u32 { 0 }",
        "pub fn score(postcode: &str) -> u32 { 0 }",
        "pub fn score(date_of_birth: Date) -> u32 { 0 }",
        "pub fn score(sex: Sex) -> u32 { 0 }",
        "pub fn score(gender: &str) -> u32 { 0 }",
        "pub fn score(worker_age: u32) -> u32 { 0 }",
        "pub fn score(age: u32) -> u32 { 0 }",
        "pub fn score(race: &str) -> u32 { 0 }",
        "pub fn score(nationality_code: &str) -> u32 { 0 }",
        "pub fn score(belief: &str) -> u32 { 0 }",
        "pub fn score(married: bool) -> u32 { 0 }",
        "pub fn score(bradford_factor: u32) -> u32 { 0 }",
    ] {
        assert!(
            !forbidden_input_breaches(sample, true).is_empty(),
            "expected forbidden-input guard to fail on: {sample}"
        );
    }

    // Longer words that merely contain a denied one are not inputs.
    for sample in [
        "pub fn score(stage: u8, usage: u32, coverage: u32, average: u32) -> u32 { 0 }",
        "pub fn score(trace: &str, message: &str, sextant: u8) -> u32 { 0 }",
    ] {
        assert!(
            forbidden_input_breaches(sample, true).is_empty(),
            "{sample}"
        );
    }

    for sample in [
        "pub fn flight_risk(worker_id: Uuid) -> f64 { 0.5 }",
        "pub fn attrition_risk_score(id: Uuid) -> u32 { 42 }",
        "pub struct WorkerScore { pub risk_of_loss: f64 }",
        "{\"paths\": {\"/api/workers/{pid}/leaving_probability\": {}}}",
    ] {
        let is_rust = !sample.starts_with('{');
        assert!(
            !individual_measure_breaches(sample, is_rust, false).is_empty(),
            "expected flight-risk guard to fail on: {sample}"
        );
    }
}

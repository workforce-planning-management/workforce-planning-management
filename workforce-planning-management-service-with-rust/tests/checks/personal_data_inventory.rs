//! The personal-data inventory (WPM-R92, WPM-T353): every table that is keyed to a person is in the subject-access export, and is either
//! erased or on the retention schedule, or is named here with the reason it is not. A new table that holds personal data cannot be
//! added without one of the two, which is the rule in `AGENTS/privacy-and-data-rules.md` made checkable.
//!
//! This reads the migrations and the erasure and export code (no database), and keeps `spec/governance/personal-data-inventory.md`
//! current: run `WORKFORCE_PLANNING_MANAGEMENT_WRITE_INVENTORY=1 cargo test --test main` to rewrite it.
//!
//! A table that hangs off a person's rows (the goals and feedback of a review, the results of an assessment) must be in every export that
//! has those rows, and erased with them (WPM-T784): it is found by a `<table>_pid` column.
//!
//! What it **cannot** see: a table whose link is not one of the column names below or a `<table>_pid`, personal data in a column of a table
//! that is not keyed to a person, and whether an export or an erasure statement does the right thing. A reviewer still reads those.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use workforce_planning_management::rules::privacy::kind_of;

/// Columns that tie a row to a person. A table with one of these is in the inventory.
const PERSON_COLUMNS: &[&str] = &[
    "worker_pid",
    "person_ref",
    "holder_worker_pid",
    "from_worker",
    "to_worker",
    "requester_pid",
    "taker_pid",
    "backup_pid",
    "assignee_pid",
    "candidate_pid",
    "report_pid",
    "manager_pid",
    "rater_pid",
    "subject_pid",
    "mentor_pid",
    "mentee_pid",
    "incumbent_pid",
];

/// Link columns whose name matches a person-keyed table but which name another one: `(column, what it names)`. A development plan is the
/// one plan about a person, see `CHILD_COLUMNS`.
const NAMES_ANOTHER_TABLE: &[(&str, &str)] = &[
    ("skill_pid", "skills"),
    ("level_pid", "oversight_levels"),
    ("measure_pid", "oversight_measures"),
    ("plan_pid", "workforce_plans"),
];

/// Links that `NAMES_ANOTHER_TABLE` would hide, or that several tables' names fit: `(table, column, the person-keyed table)`.
const CHILD_COLUMNS: &[(&str, &str, &str)] = &[
    ("development_plan_items", "plan_pid", "development_plans"),
    ("ergonomic_items", "assessment_pid", "ergonomic_assessments"),
    ("assessment_results", "assessment_pid", "assessments"),
    ("injury_reports", "record_pid", "injury_records"),
];

/// Tables that hang off a person's rows and are not in the export of those rows, or not erased with them, each with the reason.
const CHILD_LEFT_OUT: &[(&str, &str)] = &[
    (
        "position_state_moves",
        "The history of a post, whoever held it: no column says who. The person's own tenures are exported and cut on erasure.",
    ),
    (
        "position_temporary_covers",
        "Post-level temporary cover history (WPM-R291, WPM-D131): no column names a person or worker.",
    ),
    (
        "injury_reports",
        "Exported. Kept on erasure with the statutory record, which loses the person (WPM-D179): when and how a report went, and its reference.",
    ),
];

/// Tables that hold a person's data under a general reference rather than one of the columns above.
const ALSO_KEYED: &[(&str, &str)] = &[
    ("event_outbox", "entity_pid"),
    ("webhook_deliveries", "subject"),
];

/// Person-keyed tables that are **not** in the subject-access export, each with the reason. A table leaves this list when it is
/// exported (the test fails if one is listed and is in the export).
const NOT_EXPORTED: &[(&str, &str)] = &[
    (
        "erasure_ledger",
        "Records only that an erasure happened (a pid and a time, WPM-D63); it is not data about the person.",
    ),
    (
        "event_outbox",
        "Copies of changes waiting to be sent to other systems; the records they are about are exported from their own tables.",
    ),
    (
        "webhook_deliveries",
        "Copies of changes sent to other systems; the records they are about are exported from their own tables.",
    ),
    (
        "succession_candidates",
        "A redacted view of the person's own entry is not built yet (WPM-D129), and the export names the exclusion. Erased with the worker.",
    ),
    (
        "succession_plans",
        "A role's plan; the risk that its holder leaves is HR's judgement and is not disclosed (WPM-D129). The export names the exclusion.",
    ),
    (
        "early_warnings",
        "Its subject is a skill pool or an oversight measure, never a person (WPM-R68).",
    ),
    (
        "link_tokens",
        "Only the hash of a single-use token and its expiry; nothing here says anything about its subject.",
    ),
    (
        "movement_items",
        "A task assigned to a worker about someone else's move; the worker's own joiner and leaver record is exported. Erasure unassigns it.",
    ),
];

/// Person-keyed tables that are neither erased by a statement nor on the retention schedule, each with the reason.
const NOT_ERASED_OR_RETAINED: &[(&str, &str)] = &[
    (
        "erasure_ledger",
        "Must stay: it is what makes a restore erase the person again (WPM-D63). It holds a pid and a time.",
    ),
    (
        "early_warnings",
        "Its subject is a skill pool or an oversight measure, never a person (WPM-R68).",
    ),
    (
        "link_tokens",
        "The hash of a single-use token, purged after its expiry.",
    ),
];

/// Tables about a worker that an erasure leaves for the retention schedule, each with the reason. Retention removes only a
/// **soft-deleted** row, so a table may rely on it only where a decision says the row stays; otherwise it needs a statement.
const KEPT_ON_ERASURE: &[(&str, &str)] = &[
    (
        "appraisal_nominations",
        "Who was asked for a 360 view: two pids that identify no one once the person is erased. The comment is scrubbed.",
    ),
    (
        "benefit_enrollments",
        "A financial record (WPM-D22): plan, dates and a pid that identifies no one once the person is erased.",
    ),
    (
        "leave_entitlements",
        "Days by kind and year against a pid that identifies no one once the person is erased; no free text.",
    ),
    (
        "payslips",
        "A financial record under statutory retention (WPM-D22), against a pid that identifies no one once the person is erased.",
    ),
    (
        "shift_assignments",
        "Which shift was covered, against a pid that identifies no one once the person is erased; no free text.",
    ),
];

struct Table {
    name: String,
    linked_by: Vec<&'static str>,
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Every table created by raw SQL in the migrations, with the first word of each line of its body: its columns, and a few keywords.
fn all_tables() -> BTreeMap<String, Vec<String>> {
    let mut seen: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut dir: Vec<_> = fs::read_dir(root().join("migrations"))
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "sql"))
        .collect();
    dir.sort();
    for path in dir {
        let src = fs::read_to_string(&path).unwrap();
        let mut rest = src.as_str();
        while let Some(i) = rest.find("CREATE TABLE IF NOT EXISTS ") {
            rest = &rest[i + "CREATE TABLE IF NOT EXISTS ".len()..];
            let name: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            let body_start = rest.find('(').unwrap_or(0);
            let mut depth = 0;
            let mut end = rest.len();
            for (k, ch) in rest[body_start..].char_indices() {
                if ch == '(' {
                    depth += 1;
                }
                if ch == ')' {
                    depth -= 1;
                    if depth == 0 {
                        end = body_start + k;
                        break;
                    }
                }
            }
            let body = &rest[body_start..end];
            let columns = body
                .lines()
                .filter_map(|l| l.split_whitespace().next())
                .map(ToString::to_string)
                .collect();
            seen.entry(name).or_insert(columns);
        }
    }
    seen
}

/// The tables with a person column, and which.
fn person_tables() -> Vec<Table> {
    all_tables()
        .into_iter()
        .filter_map(|(name, columns)| {
            let linked_by: Vec<&'static str> = PERSON_COLUMNS
                .iter()
                .copied()
                .filter(|c| columns.iter().any(|column| column == c))
                .chain(
                    ALSO_KEYED
                        .iter()
                        .filter(|(table, _)| *table == name)
                        .map(|(_, column)| *column),
                )
                .collect();
            (!linked_by.is_empty()).then_some(Table { name, linked_by })
        })
        .collect()
}

/// A table that is not keyed to a person but hangs off one that is.
struct Child {
    name: String,
    column: String,
    parents: Vec<String>,
}

/// The tables with a `<table>_pid` column that names a person-keyed table.
fn child_tables() -> Vec<Child> {
    let person: Vec<String> = person_tables().into_iter().map(|t| t.name).collect();
    let mut found = Vec::new();
    for (name, columns) in all_tables() {
        if person.contains(&name) {
            continue;
        }
        for column in columns {
            let Some(stem) = column.strip_suffix("_pid") else {
                continue;
            };
            let known = CHILD_COLUMNS
                .iter()
                .find(|(t, c, _)| *t == name && *c == column)
                .map(|(_, _, parent)| (*parent).to_string());
            let parents: Vec<String> = if let Some(parent) = known {
                vec![parent]
            } else if NAMES_ANOTHER_TABLE.iter().any(|(c, _)| *c == column) {
                continue;
            } else {
                let plural = format!("{stem}s");
                person
                    .iter()
                    .filter(|t| **t == plural || t.ends_with(&format!("_{plural}")))
                    .cloned()
                    .collect()
            };
            if !parents.is_empty() {
                found.push(Child {
                    name: name.clone(),
                    column,
                    parents,
                });
            }
        }
    }
    found
}

/// The two exports: the worker's and the applicant's.
fn export_sources(source: &str) -> [&str; 2] {
    let worker = source.find("async fn subject_access(").unwrap();
    let candidate = source.find("async fn candidate_subject_access(").unwrap();
    let end = source.find("fn erasure_statements(").unwrap();
    [&source[worker..candidate], &source[candidate..end]]
}

fn privacy_source() -> String {
    let mut source = fs::read_to_string(root().join("src/controllers/privacy.rs")).unwrap();
    // WPM-T649: the position update is shared with termination. Only count the called
    // function, since other position writes have nothing to do with erasure.
    if source.contains("positions::release_all_held_by(") {
        let positions = fs::read_to_string(root().join("src/controllers/positions.rs")).unwrap();
        let (_, release) = positions
            .split_once("async fn release_all_held_by(")
            .unwrap();
        source.push_str("\n// position release\n");
        source.push_str(release.split_once("\n}").unwrap().0);
    }
    source
}

fn exported(source: &str, table: &str) -> bool {
    source.contains(&format!("rows_for!(db, {table},"))
        || source.contains(&format!("rows_for!(\n            db,\n            {table},"))
        || source.contains(&format!("\"{table}\":"))
        || (table == "workers" && source.contains("\"worker\": worker"))
        // `rows_for!` split over lines by rustfmt: `rows_for!(db, <table>, Column, epid)` after a wrapped key.
        || regex_like(source, table)
}

/// `rows_for!(` followed by whitespace, `db,`, whitespace and the table name, which rustfmt produces for a long line.
fn regex_like(source: &str, table: &str) -> bool {
    source.match_indices("rows_for!(").any(|(i, _)| {
        let after = source[i + "rows_for!(".len()..].trim_start();
        after
            .strip_prefix("db,")
            .map(str::trim_start)
            .is_some_and(|r| r.starts_with(&format!("{table},")))
    })
}

/// The code an erasure runs: from the statements to the end of `erase_data`, and the position release it calls. A statement
/// elsewhere in the file, such as the retention sweep's, is not an erasure.
fn erasure_source(source: &str) -> String {
    let start = source.find("fn erasure_statements(").unwrap();
    let end = source.find("pub struct ReplayReport").unwrap();
    let mut only = source[start..end].to_string();
    if let Some((_, released)) = source.split_once("\n// position release\n") {
        only.push_str(released);
    }
    only
}

#[test]
fn only_a_statement_of_the_erasure_path_counts_as_erasure() {
    let source = "fn erasure_statements() { \"DELETE FROM a\" } pub struct ReplayReport; fn sweep() { \"UPDATE candidates\" }";
    assert!(erased(source, "a"));
    assert!(!erased(source, "candidates"));
}

fn erased(source: &str, table: &str) -> bool {
    let source = &erasure_source(source);
    ["DELETE FROM ", "UPDATE "].iter().any(|verb| {
        source
            .match_indices(&format!("{verb}{table}"))
            .any(|(i, m)| {
                !source[i + m.len()..]
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
            })
    })
}

fn reason<'a>(list: &'a [(&str, &str)], table: &str) -> Option<&'a str> {
    list.iter().find(|(t, _)| *t == table).map(|(_, r)| *r)
}

#[test]
fn every_person_keyed_table_is_exported_and_erased_or_retained_or_explained() {
    let source = privacy_source();
    let tables = person_tables();
    assert!(
        tables.len() > 50,
        "found only {} person-keyed tables",
        tables.len()
    );
    let mut bad = Vec::new();
    for t in &tables {
        let in_export = exported(&source, &t.name);
        let kept = erased(&source, &t.name) || kind_of(&t.name).is_some();
        if !in_export && reason(NOT_EXPORTED, &t.name).is_none() {
            bad.push(format!("{}: not in the subject-access export (add it to privacy.rs, or to NOT_EXPORTED with the reason)", t.name));
        }
        if in_export && reason(NOT_EXPORTED, &t.name).is_some() {
            bad.push(format!(
                "{}: is exported now; remove it from NOT_EXPORTED",
                t.name
            ));
        }
        let by_schedule_only = !erased(&source, &t.name) && kind_of(&t.name).is_some();
        if by_schedule_only && reason(KEPT_ON_ERASURE, &t.name).is_none() {
            bad.push(format!("{}: an erasure leaves it, and retention removes only what is soft-deleted (add a statement, or add it to KEPT_ON_ERASURE with the reason)", t.name));
        }
        if !by_schedule_only && reason(KEPT_ON_ERASURE, &t.name).is_some() {
            bad.push(format!(
                "{}: is erased now; remove it from KEPT_ON_ERASURE",
                t.name
            ));
        }
        if !kept && reason(NOT_ERASED_OR_RETAINED, &t.name).is_none() {
            bad.push(format!("{}: neither erased nor on the retention schedule (add a statement, add it to rules::privacy::kind_of, or to NOT_ERASED_OR_RETAINED with the reason)", t.name));
        }
        if kept && reason(NOT_ERASED_OR_RETAINED, &t.name).is_some() {
            bad.push(format!(
                "{}: is erased or retained now; remove it from NOT_ERASED_OR_RETAINED",
                t.name
            ));
        }
    }
    for (name, why) in NOT_EXPORTED
        .iter()
        .chain(NOT_ERASED_OR_RETAINED)
        .chain(KEPT_ON_ERASURE)
    {
        assert!(why.len() > 20, "{name}: the reason is too short to be one");
        if !tables.iter().any(|t| t.name == *name) {
            bad.push(format!(
                "{name}: is listed but is not a person-keyed table any more"
            ));
        }
    }
    assert!(bad.is_empty(), "\n{}\n", bad.join("\n"));
}

#[test]
fn what_hangs_off_a_persons_rows_is_exported_and_erased_with_them() {
    let source = privacy_source();
    let tables = all_tables();
    let person = person_tables();
    for (column, names) in NAMES_ANOTHER_TABLE {
        assert!(tables.contains_key(*names), "{column}: no table {names}");
        assert!(
            !person.iter().any(|t| t.name == *names),
            "{column}: {names} is about a person now"
        );
    }
    let children = child_tables();
    for (table, column, parent) in CHILD_COLUMNS {
        assert!(
            children
                .iter()
                .any(|c| c.name == *table && c.column == *column),
            "{table}.{column} (of {parent}) is gone"
        );
    }
    let mut bad = Vec::new();
    for c in &children {
        let explained = reason(CHILD_LEFT_OUT, &c.name).is_some();
        let mut whole = erased(&source, &c.name) || kind_of(&c.name).is_some();
        if !whole && !explained {
            bad.push(format!(
                "{}: neither erased nor on the retention schedule",
                c.name
            ));
        }
        // Several tables can answer to one column name; the child belongs to at least one of them.
        let with_a_parent: Vec<&str> = export_sources(&source)
            .into_iter()
            .filter(|export| c.parents.iter().any(|p| exported(export, p)))
            .collect();
        if with_a_parent
            .iter()
            .any(|export| !exported(export, &c.name))
        {
            whole = false;
            if !explained {
                bad.push(format!(
                    "{}: an export has {} without it ({})",
                    c.name,
                    c.parents.join(" or "),
                    c.column
                ));
            }
        }
        if whole && explained {
            bad.push(format!(
                "{}: is exported and erased now; remove it from CHILD_LEFT_OUT",
                c.name
            ));
        }
    }
    for (name, why) in CHILD_LEFT_OUT {
        assert!(why.len() > 20, "{name}: the reason is too short to be one");
        assert!(
            children.iter().any(|c| c.name == *name),
            "{name} is listed but hangs off nothing"
        );
    }
    assert!(bad.is_empty(), "\n{}\n", bad.join("\n"));
}

fn inventory() -> String {
    let source = privacy_source();
    let mut out = String::from(
        "# Personal-data inventory\n\n\
         Every table that is keyed to a person, and what happens to it on a subject-access request and on erasure. **Generated** by\n\
         `workforce-planning-management-service-with-rust/tests/checks/personal_data_inventory.rs` from the migrations and the export and erasure code.\n\
         Do not edit by hand. Regenerate with `WORKFORCE_PLANNING_MANAGEMENT_WRITE_INVENTORY=1 cargo test --test main`. The test fails on a stale copy.\n\n\
         - **Export**: the table is in `GET /api/workers/{pid}/subject-access` (or, for applicants, `GET /api/candidates/{pid}/subject-access`).\n\
         - **Erasure**: the erasure transaction deletes or scrubs it when a worker is erased (WPM-D22).\n\
         - **Retention**: the table is on the retention schedule ([retention-schedule.md](retention-schedule.md)); a soft-deleted row is removed for good after its horizon.\n\
         - A table with neither erasure nor retention, or no export, carries the reason in the last column.\n\
         - A table that hangs off a person's rows (the goals and feedback of a review, the results of an assessment) is not listed: the same test\n\
         \x20 finds it by its link and requires it in every export that has those rows, and erased with them, or a reason in the test.\n\n\
         **What this does not cover.** A table is listed because it has a column that names a person (`worker_pid`, `person_ref` and the others in the test). Personal data in a\n\
         free-text column of a table that is not keyed to a person, a table linked by some other name, and whether an export or erasure statement is *right* are for a reviewer.\n\
         Applicants have their own export, `GET /api/candidates/{pid}/subject-access`; erasing an applicant who was never hired, before consent expires, is not built. Erasing a worker erases their own applicant record (WPM-D296).\n\n\
         | Table | Linked by | Export | Erasure | Retention | Reason, where something is missing |\n\
         | --- | --- | --- | --- | --- | --- |\n",
    );
    for t in person_tables() {
        let ex = exported(&source, &t.name);
        let er = erased(&source, &t.name);
        let kind = kind_of(&t.name)
            .map_or_else(|| "none".to_string(), |k| format!("{k:?}").to_lowercase());
        let mut why = Vec::new();
        if let Some(r) = reason(NOT_EXPORTED, &t.name) {
            why.push(format!("Not exported: {r}"));
        }
        if let Some(r) = reason(KEPT_ON_ERASURE, &t.name) {
            why.push(format!("Kept on erasure: {r}"));
        }
        if let Some(r) = reason(NOT_ERASED_OR_RETAINED, &t.name) {
            why.push(format!("Not erased or retained: {r}"));
        }
        out.push_str(&format!(
            "| `{}` | {} | {} | {} | {} | {} |\n",
            t.name,
            t.linked_by
                .iter()
                .map(|c| format!("`{c}`"))
                .collect::<Vec<_>>()
                .join(", "),
            if ex { "yes" } else { "no" },
            if er { "yes" } else { "no" },
            kind,
            why.join(" "),
        ));
    }
    out
}

#[test]
fn the_inventory_document_is_current() {
    let path = root().join("../spec/governance/personal-data-inventory.md");
    let fresh = inventory();
    if std::env::var("WORKFORCE_PLANNING_MANAGEMENT_WRITE_INVENTORY").is_ok() {
        fs::write(&path, &fresh).unwrap();
        return;
    }
    let have = fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(
        have, fresh,
        "spec/governance/personal-data-inventory.md is out of date: run `WORKFORCE_PLANNING_MANAGEMENT_WRITE_INVENTORY=1 cargo test --test main`"
    );
}

//! Standing CI check for the metric and log-event catalogue (`WPM-R252`, `WPM-T518`).
//!
//! Verifies that:
//! 1. Every Prometheus metric rendered by [`workforce_planning_management::metrics::Metrics`]
//!    appears in `spec/rust-tracing-stack.md`'s Metric catalogue table, and every metric listed
//!    in that table is actually emitted (flagging any dead listed metric).
//! 2. Every counter/gauge metric in the catalogue is referenced in `src/` outside `src/metrics.rs`
//!    (or rendered directly in `src/metrics.rs` for the per-job gauge vector) so no counter sits
//!    registered without ever being incremented.
//! 3. Every Prometheus metric label is in the non-PII allowlist (`job`).
//! 4. No logging macro in `src/` (with or without its `tracing::` path) carries forbidden personal data (email,
//!    display_name, salary, token, secret, etc.) as a field, a value, a format argument or a capture, and every module
//!    that logs is catalogued in `spec/rust-tracing-stack.md` with each field it uses. Event names are not compared.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use workforce_planning_management::metrics::{Live, Metrics};

/// Allowed Prometheus metric label names (static operational identifiers only; never person data).
const ALLOWED_METRIC_LABELS: &[&str] = &["job"];

/// Field names that must never appear as structured `tracing` event or span fields (WPM-R122, WPM-R252).
const FORBIDDEN_LOG_FIELDS: &[&str] = &[
    "email",
    "display_name",
    "worker_name",
    "person_ref",
    "worker_pid",
    "worker_number",
    "salary",
    "salary_minor",
    "phone",
    "birth_date",
    "date_of_birth",
    "address",
    "token",
    "secret",
    "password",
    "authorization",
    "cookie",
    "diagnosis",
    "barrier",
];

/// Parsed row from `spec/rust-tracing-stack.md`'s Metric catalogue table.
#[derive(Debug, PartialEq, Eq)]
struct CatalogueMetric {
    name: String,
    kind: String,
    labels: BTreeSet<String>,
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("service sits inside repo root")
        .to_path_buf()
}

fn parse_metric_catalogue(markdown: &str) -> Vec<CatalogueMetric> {
    let mut in_section = false;
    let mut out = Vec::new();
    for line in markdown.lines() {
        let trimmed = line.trim();
        if trimmed == "## Metric catalogue" {
            in_section = true;
            continue;
        }
        if in_section && trimmed.starts_with("## ") {
            break;
        }
        if !in_section || !trimmed.starts_with('|') {
            continue;
        }
        let cols: Vec<&str> = trimmed
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect();
        if cols.len() < 4 || cols[0] == "Metric name" || cols[0].starts_with("---") {
            continue;
        }
        let name = cols[0].trim_matches('`').to_string();
        let kind = cols[1].trim_matches('`').to_string();
        let labels = if cols[2] == "—" || cols[2].is_empty() {
            BTreeSet::new()
        } else {
            cols[2]
                .split(',')
                .map(|s| s.trim().trim_matches('`').to_string())
                .filter(|s| !s.is_empty())
                .collect()
        };
        out.push(CatalogueMetric { name, kind, labels });
    }
    out
}

fn parse_log_catalogue_modules(markdown: &str) -> BTreeMap<String, BTreeSet<String>> {
    let mut in_section = false;
    let mut out = BTreeMap::new();
    for line in markdown.lines() {
        let trimmed = line.trim();
        if trimmed == "## Log-event catalogue" {
            in_section = true;
            continue;
        }
        if in_section && trimmed.starts_with("## ") {
            break;
        }
        if !in_section || !trimmed.starts_with('|') {
            continue;
        }
        let cols: Vec<&str> = trimmed
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect();
        if cols.len() < 2 || cols[0] == "Source module" || cols[0].starts_with("---") {
            continue;
        }
        let fields = cols
            .get(3)
            .into_iter()
            .flat_map(|c| c.split(','))
            .map(|f| f.trim().trim_matches('`').to_string())
            .filter(|f| !f.is_empty() && f != "—")
            .collect();
        out.insert(cols[0].trim_matches('`').to_string(), fields);
    }
    out
}

/// Extract `(metric_name -> (kind, labels))` from rendered Prometheus exposition text.
fn parse_emitted_prometheus(text: &str) -> BTreeMap<String, (String, BTreeSet<String>)> {
    let mut out: BTreeMap<String, (String, BTreeSet<String>)> = BTreeMap::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("# TYPE ") {
            let mut parts = rest.split_whitespace();
            if let (Some(name), Some(kind)) = (parts.next(), parts.next()) {
                out.entry(name.to_string())
                    .or_insert_with(|| (kind.to_string(), BTreeSet::new()));
            }
            continue;
        }
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(brace) = trimmed.find('{')
            && let Some(end_brace) = trimmed[brace + 1..].find('}')
        {
            let name = &trimmed[..brace];
            let label_block = &trimmed[brace + 1..brace + 1 + end_brace];
            if let Some((_, labels)) = out.get_mut(name) {
                for pair in label_block.split(',') {
                    if let Some((k, _)) = pair.split_once('=') {
                        labels.insert(k.trim().to_string());
                    }
                }
            }
        }
    }
    out
}

fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = fs::read_dir(dir).unwrap().filter_map(Result::ok).collect();
    entries.sort_by_key(fs::DirEntry::path);
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            collect_rs(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The logging macros, with or without their `tracing::` path: events take fields and then a format string and its arguments,
/// spans take a name and then fields.
const EVENT_MACROS: &[&str] = &["error", "warn", "info", "debug", "trace", "event"];
const SPAN_MACROS: &[&str] = &[
    "span",
    "error_span",
    "warn_span",
    "info_span",
    "debug_span",
    "trace_span",
];

/// Names that hold a whole record about a person, so logging one logs everything in it.
const RECORD_NAMES: &[&str] = &["worker", "employee", "person", "candidate", "applicant"];

/// What one log call carries: its field names, and the expressions whose values go into the line.
#[derive(Debug, Default)]
struct LogCall {
    fields: Vec<String>,
    values: Vec<String>,
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The text of a call's arguments, from just after its opening bracket, and each argument split at the top level.
fn arguments(code: &str) -> Vec<&str> {
    let (mut depth, mut start, mut in_str, mut escape) = (0_usize, 0, false, false);
    let mut parts = Vec::new();
    for (at, c) in code.char_indices() {
        if in_str {
            (in_str, escape) = (escape || c != '"', !escape && c == '\\');
            continue;
        }
        match c {
            '"' => in_str = true,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth > 0 => depth -= 1,
            ')' => {
                parts.push(code[start..at].trim());
                break;
            }
            ',' if depth == 0 => {
                parts.push(code[start..at].trim());
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.retain(|p| !p.is_empty());
    parts
}

/// `key = value` at the top level of an argument.
fn assignment(part: &str) -> Option<(&str, &str)> {
    let at = if let Some(quoted) = part.strip_prefix('"') {
        let close = quoted.find('"')? + 2;
        close + part[close..].find('=')?
    } else {
        part.find('=')
            .filter(|&at| !part[..at].contains(['(', '"']))?
    };
    let value = &part[at + 1..];
    (!value.starts_with('=')).then(|| (part[..at].trim().trim_matches('"'), value.trim()))
}

fn log_calls(code: &str) -> Vec<LogCall> {
    let code: String = code
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .map(|l| format!("{l}\n"))
        .collect();
    let mut calls = Vec::new();
    for (bang, _) in code.match_indices("!(") {
        let name_at = code[..bang].trim_end_matches(is_word).len();
        let name = &code[name_at..bang];
        let span = SPAN_MACROS.contains(&name);
        if !span && !EVENT_MACROS.contains(&name) {
            continue;
        }
        let mut call = LogCall::default();
        let mut message_seen = false;
        for part in arguments(&code[bang + 2..]) {
            let literal =
                part.starts_with('"') || part.starts_with("r\"") || part.starts_with("r#");
            if literal && assignment(part).is_none() {
                // A span's name, or an event's format string, whose `{captures}` are values.
                if !span {
                    call.values.push(part.to_string());
                    message_seen = true;
                }
            } else if message_seen {
                call.values
                    .push(assignment(part).map_or(part, |(_, v)| v).to_string());
            } else if let Some((key, value)) = assignment(part) {
                call.fields.push(key.to_string());
                call.values.push(value.to_string());
            } else if !(part.starts_with("target:")
                || part.starts_with("parent:")
                || part.starts_with("name:")
                || part.contains("Level::"))
            {
                // The short form, `email`, `%email` or `?worker`: the name is the field and the value.
                let path = part.trim_start_matches(['%', '?']).trim();
                call.fields.push(path.to_string());
                call.values.push(path.to_string());
            }
        }
        calls.push(call);
    }
    calls
}

/// The dotted names an expression reads: those outside its string literals, and the `{captures}` inside them.
fn names_read(expression: &str) -> Vec<String> {
    let (mut outside, mut inside) = (String::new(), Vec::new());
    for (number, piece) in expression.split('"').enumerate() {
        if number % 2 == 0 {
            outside.push_str(piece);
            outside.push(' ');
        } else {
            let piece = piece.replace("{{", " ");
            inside.extend(piece.split('{').skip(1).filter_map(|after| {
                let name: String = after
                    .chars()
                    .take_while(|&c| is_word(c) || c == '.')
                    .collect();
                after[name.len()..].starts_with(['}', ':']).then_some(name)
            }));
        }
    }
    inside.extend(
        outside
            .split(|c: char| !(is_word(c) || c == '.'))
            .map(str::to_string),
    );
    inside.retain(|n| !n.is_empty());
    inside
}

/// The forbidden personal data a piece of code puts into a log line, by any of the ways a macro can carry it.
fn log_breaches(code: &str) -> Vec<String> {
    let mut found = Vec::new();
    let forbidden = |name: &str| {
        name.split('.')
            .find(|segment| FORBIDDEN_LOG_FIELDS.contains(segment))
            .map(str::to_string)
    };
    // The whole of an expression that is one record, as `?worker` or a positional `row.candidate`.
    let record = |expression: &str| {
        let path = expression.trim().trim_start_matches(['%', '?', '&']);
        let last = path.rsplit('.').next().unwrap_or(path);
        (path.chars().all(|c| is_word(c) || c == '.') && RECORD_NAMES.contains(&last))
            .then(|| last.to_string())
    };
    for call in log_calls(code) {
        found.extend(call.fields.iter().filter_map(|f| forbidden(f)));
        for value in &call.values {
            found.extend(names_read(value).iter().filter_map(|n| forbidden(n)));
            found.extend(record(value));
        }
    }
    // `#[instrument]` records every argument of its function unless it is told to skip them all.
    for attribute in ["#[tracing::instrument", "#[instrument"] {
        for (at, _) in code.match_indices(attribute) {
            let end = code[at..].find(']').map_or(code.len(), |e| at + e);
            if !code[at..end].contains("skip_all") {
                found.push("an instrumented function's arguments".to_string());
            }
        }
    }
    found
}

#[test]
fn emitted_metrics_match_catalogue_and_carry_no_personal_data_labels() {
    let md_path = repo_root().join("spec/rust-tracing-stack.md");
    let markdown = fs::read_to_string(&md_path).expect("read spec/rust-tracing-stack.md");
    let catalogued = parse_metric_catalogue(&markdown);
    assert!(
        !catalogued.is_empty(),
        "spec/rust-tracing-stack.md must declare a non-empty Metric catalogue"
    );

    let live = Live {
        workers_active: 1,
        requisitions_open: 1,
        leave_pending: 1,
        idempotency_cleanup_lag_seconds: 0,
    };
    let jobs = BTreeMap::from([(
        "webhook_deliver".to_string(),
        Timestamp::from_second(1_800_000_000).unwrap(),
    )]);
    let rendered = Metrics::global().render(Some(live), &jobs);
    let emitted = parse_emitted_prometheus(&rendered);

    let cat_map: BTreeMap<String, (String, BTreeSet<String>)> = catalogued
        .into_iter()
        .map(|m| (m.name, (m.kind, m.labels)))
        .collect();

    let missing_from_catalogue: Vec<&String> = emitted
        .keys()
        .filter(|k| !cat_map.contains_key(*k))
        .collect();
    assert!(
        missing_from_catalogue.is_empty(),
        "metrics emitted by service but missing from spec/rust-tracing-stack.md: {missing_from_catalogue:?}"
    );

    let unemitted_in_catalogue: Vec<&String> = cat_map
        .keys()
        .filter(|k| !emitted.contains_key(*k))
        .collect();
    assert!(
        unemitted_in_catalogue.is_empty(),
        "metrics listed in spec/rust-tracing-stack.md that nothing emits: {unemitted_in_catalogue:?}"
    );

    for (name, (emitted_kind, emitted_labels)) in &emitted {
        let (cat_kind, cat_labels) = &cat_map[name];
        assert_eq!(
            emitted_kind, cat_kind,
            "metric {name} kind differs between code and catalogue"
        );
        assert_eq!(
            emitted_labels, cat_labels,
            "metric {name} labels differ between code and catalogue"
        );
        for label in emitted_labels {
            assert!(
                ALLOWED_METRIC_LABELS.contains(&label.as_str()),
                "metric {name} uses unapproved label {label:?}; labels must never carry person data"
            );
        }
    }

    // Verify every counter in Metrics is actually incremented somewhere in src/ outside src/metrics.rs.
    let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    collect_rs(&src_dir, &mut files);
    let mut other_src = String::new();
    for file in &files {
        if file.ends_with("src/metrics.rs") {
            continue;
        }
        let text = fs::read_to_string(file).unwrap();
        let non_test = text.split("#[cfg(test)]").next().unwrap_or(&text);
        other_src.push_str(non_test);
        other_src.push('\n');
    }
    for (name, (kind, _)) in &cat_map {
        if kind == "counter" {
            let needle = format!(".{name}.inc()");
            assert!(
                other_src.contains(&needle),
                "listed counter metric {name} is registered but never incremented in src/ (missing `{needle}`)"
            );
        }
    }
}

#[test]
fn tracing_log_events_are_catalogued_and_contain_no_forbidden_pii_fields() {
    let md_path = repo_root().join("spec/rust-tracing-stack.md");
    let markdown = fs::read_to_string(&md_path).expect("read spec/rust-tracing-stack.md");
    let catalogued_modules = parse_log_catalogue_modules(&markdown);
    assert!(
        !catalogued_modules.is_empty(),
        "spec/rust-tracing-stack.md must declare a non-empty Log-event catalogue"
    );

    let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    collect_rs(&src_dir, &mut files);

    let mut uncatalogued_modules = BTreeSet::new();
    let mut uncatalogued_fields = BTreeSet::new();
    let mut pii_violations = Vec::new();

    for file in &files {
        let rel = file
            .strip_prefix(Path::new(env!("CARGO_MANIFEST_DIR")))
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let text = fs::read_to_string(file).unwrap();
        let non_test = text.split("#[cfg(test)]").next().unwrap_or(&text);

        let calls = log_calls(non_test);
        pii_violations.extend(
            log_breaches(non_test)
                .into_iter()
                .map(|field| format!("{rel}: `{field}`")),
        );
        if calls.is_empty() {
            continue;
        }

        let row = if rel.starts_with("src/tasks/") && !catalogued_modules.contains_key(&rel) {
            "src/tasks/*.rs"
        } else {
            rel.as_str()
        };
        let Some(listed) = catalogued_modules.get(row) else {
            uncatalogued_modules.insert(rel.clone());
            continue;
        };
        for field in calls.iter().flat_map(|c| &c.fields) {
            if !listed.contains(field) {
                uncatalogued_fields.insert(format!("{rel}: {field}"));
            }
        }
    }

    assert!(
        uncatalogued_fields.is_empty(),
        "log fields missing from the module's row in spec/rust-tracing-stack.md: {uncatalogued_fields:#?}"
    );
    assert!(
        uncatalogued_modules.is_empty(),
        "modules emitting tracing events missing from spec/rust-tracing-stack.md: {uncatalogued_modules:?}"
    );
    assert!(
        pii_violations.is_empty(),
        "tracing events with forbidden personal-data fields: {pii_violations:?}"
    );
}

#[test]
fn every_way_of_logging_a_personal_field_is_seen() {
    for sample in [
        r#"tracing::info!("signed in {}", worker.email);"#,
        r#"tracing::info!("hired {display_name}");"#,
        r#"tracing::info!("hired {display_name:?}");"#,
        r#"tracing::info!("paid {amount}", amount = row.salary_minor);"#,
        r#"tracing::info!(worker.email = %e, "x");"#,
        r#"tracing::info!(email = %e);"#,
        r#"tracing::warn!(?worker, "x");"#,
        r#"info!(email = %e, "x");"#,
        r#"tracing::info!(name = %w.display_name, "x");"#,
        r#"tracing::event!(Level::INFO, salary_minor, "x");"#,
        r#"tracing::error_span!("s", person_ref = %p);"#,
        r#"#[tracing::instrument] async fn pay(email: String) {}"#,
    ] {
        assert!(!log_breaches(sample).is_empty(), "not seen: {sample}");
    }
    for sample in [
        r#"tracing::info!(deployment = %deployment, "bound");"#,
        r#"tracing::warn!(error = %e, "the token was refused {{email}}");"#,
        r#"tracing::info!(why = "password policy", "cookie absent");"#,
        r#"tracing::info!(workers = workers.len(), "counted {}", worker.pid);"#,
        r#"tracing::info_span!("http-request", method = %method, route = %route);"#,
        r#"let s = format!("{email}"); assert_eq!(email, s);"#,
    ] {
        assert_eq!(log_breaches(sample), Vec::<String>::new(), "{sample}");
    }
}

#[test]
fn catalogue_parser_flags_unemitted_metric_and_pii_log_field() {
    let sample_md = "\
## Metric catalogue

| Metric name | Kind | Labels | Emitted in | Purpose |
| --- | --- | --- | --- | --- |
| `ghost_metric_total` | counter | — | `src/none.rs` | Unused |
";
    let parsed = parse_metric_catalogue(sample_md);
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].name, "ghost_metric_total");

    let bad_code = r#"tracing::info!(email = %user_email, "signed in");"#;
    assert!(log_breaches(bad_code).contains(&"email".to_string()));
}

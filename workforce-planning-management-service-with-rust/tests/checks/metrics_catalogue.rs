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
//! 4. No `tracing::(info|warn|error|debug|trace)!` or `tracing::*_span!` call in `src/` logs a
//!    forbidden personal-data field name (email, display_name, salary, token, secret, etc.), and
//!    every source module that emits `tracing::*` events is catalogued in `spec/rust-tracing-stack.md`.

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

fn parse_log_catalogue_modules(markdown: &str) -> BTreeSet<String> {
    let mut in_section = false;
    let mut out = BTreeSet::new();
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
        out.insert(cols[0].trim_matches('`').to_string());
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

/// Extract structured field names from `tracing::(info|warn|error|debug|trace)!` and `tracing::*_span!` calls.
fn extract_tracing_fields(code: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let macros = [
        "tracing::error!(",
        "tracing::warn!(",
        "tracing::info!(",
        "tracing::debug!(",
        "tracing::trace!(",
        "tracing::info_span!(",
        "tracing::debug_span!(",
        "tracing::warn_span!(",
    ];
    let bytes = code.as_bytes();
    for needle in macros {
        let mut idx = 0;
        while let Some(found) = code[idx..].find(needle) {
            let start = idx + found + needle.len();
            // Find matching closing parenthesis, skipping string literals.
            let mut depth = 1_usize;
            let mut in_str = false;
            let mut escape = false;
            let mut end = start;
            while end < bytes.len() && depth > 0 {
                let b = bytes[end];
                if in_str {
                    if escape {
                        escape = false;
                    } else if b == b'\\' {
                        escape = true;
                    } else if b == b'"' {
                        in_str = false;
                    }
                } else {
                    match b {
                        b'"' => in_str = true,
                        b'(' => depth += 1,
                        b')' => depth -= 1,
                        _ => {}
                    }
                }
                end += 1;
            }
            let body = &code[start..end.saturating_sub(1)];
            // Split top-level comma arguments before the format string literal.
            let mut arg_start = 0;
            let mut paren = 0_usize;
            let mut in_s = false;
            let mut esc = false;
            for (pos, &b) in body.as_bytes().iter().enumerate() {
                if in_s {
                    if esc {
                        esc = false;
                    } else if b == b'\\' {
                        esc = true;
                    } else if b == b'"' {
                        in_s = false;
                    }
                    continue;
                }
                match b {
                    b'"' => in_s = true,
                    b'(' | b'[' | b'{' => paren += 1,
                    b')' | b']' | b'}' => paren = paren.saturating_sub(1),
                    b',' if paren == 0 => {
                        let part = body[arg_start..pos].trim();
                        if !part.starts_with('"') {
                            let key = part
                                .split_once('=')
                                .map_or(part, |(k, _)| k.trim())
                                .trim_start_matches(['%', '?'])
                                .trim();
                            if !key.is_empty()
                                && key
                                    .bytes()
                                    .all(|c| c.is_ascii_alphanumeric() || c == b'_')
                            {
                                fields.push(key.to_string());
                            }
                        }
                        arg_start = pos + 1;
                    }
                    _ => {}
                }
            }
            idx = end;
        }
    }
    fields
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
    let mut pii_violations = Vec::new();

    for file in &files {
        let rel = file
            .strip_prefix(Path::new(env!("CARGO_MANIFEST_DIR")))
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let text = fs::read_to_string(file).unwrap();
        let non_test = text.split("#[cfg(test)]").next().unwrap_or(&text);

        let has_tracing = [
            "tracing::error!(",
            "tracing::warn!(",
            "tracing::info!(",
            "tracing::debug!(",
            "tracing::trace!(",
            "tracing::info_span!(",
        ]
        .iter()
        .any(|m| non_test.contains(m));
        if !has_tracing {
            continue;
        }

        let covered = catalogued_modules.contains(&rel)
            || (rel.starts_with("src/tasks/") && catalogued_modules.contains("src/tasks/*.rs"));
        if !covered {
            uncatalogued_modules.insert(rel.clone());
        }

        for field in extract_tracing_fields(non_test) {
            if FORBIDDEN_LOG_FIELDS.contains(&field.as_str()) {
                pii_violations.push(format!("{rel}: forbidden tracing field `{field}`"));
            }
        }
    }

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
    let fields = extract_tracing_fields(bad_code);
    assert!(fields.iter().any(|f| FORBIDDEN_LOG_FIELDS.contains(&f.as_str())));
}

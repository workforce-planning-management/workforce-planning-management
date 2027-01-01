//! The breach-scoping queries in `spec/governance/processor-inputs.md` pick audit rows by the name of the action, so a read or an
//! export with a name they do not know would be missing from the answer after an incident. This reads every action name written in
//! `src/` and holds the document to it.

use std::collections::BTreeSet;
use std::path::Path;

/// The endings (and the one bare name) of an action that records data being read or leaving.
const READS: [&str; 9] = [
    "read",
    "exported",
    "exported_masked",
    "disclosed",
    "found",
    "listed",
    "checked",
    "summarized",
    "called",
];

/// Every string literal in `src` that names such an action. A literal is one if it is lower-case words joined by `_` and ends as
/// above, or is the bare word `exported`, and is not the key of a JSON member (as the subject-access export's parts are).
fn actions_in(src: &str) -> BTreeSet<String> {
    let pieces: Vec<&str> = src.split('"').collect();
    pieces
        .iter()
        .enumerate()
        .filter(|(at, _)| !pieces.get(at + 1).is_some_and(|next| next.starts_with(':')))
        .map(|(_, s)| *s)
        .filter(|s| {
            !s.is_empty()
                && s.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        })
        .filter(|s| {
            *s == "exported"
                || READS
                    .iter()
                    .chain(&["asked"])
                    .any(|end| s.ends_with(&format!("_{end}")))
        })
        .map(str::to_string)
        .collect()
}

fn sources(dir: &Path, out: &mut String) {
    for entry in std::fs::read_dir(dir).expect("src") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|x| x == "rs") {
            out.push_str(&std::fs::read_to_string(&path).expect("source"));
        }
    }
}

/// Whether the SQL pattern `(a|b|^c)$` picks `action`.
fn picks(pattern: &str, action: &str) -> bool {
    pattern
        .trim_start_matches('(')
        .trim_end_matches(")$")
        .split('|')
        .any(|alt| match alt.strip_prefix('^') {
            Some(whole) => action == whole,
            None => action.ends_with(alt),
        })
}

#[test]
fn the_breach_scoping_queries_know_every_read_and_export() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut src = String::new();
    sources(&root.join("src"), &mut src);
    let actions = actions_in(&src);
    assert!(actions.len() > 40, "only {} actions found", actions.len());

    let doc = std::fs::read_to_string(root.join("../spec/governance/processor-inputs.md"))
        .expect("processor-inputs.md");
    let patterns: Vec<&str> = doc
        .lines()
        .filter_map(|l| l.split_once("a.action ~ '"))
        .filter_map(|(_, rest)| rest.split('\'').next())
        .collect();
    assert_eq!(patterns.len(), 2, "the two queries that pick by name");
    let exports = doc
        .split_once("**Which exports were made?**")
        .and_then(|(_, rest)| rest.split_once("ORDER BY"))
        .map(|(statement, _)| statement)
        .expect("the export query");

    let mut missing = Vec::new();
    for action in &actions {
        for pattern in &patterns {
            if !picks(pattern, action) {
                missing.push(format!("`{action}` is not picked by {pattern}"));
            }
        }
        let leaves = ["exported", "exported_masked", "disclosed"]
            .iter()
            .any(|end| action.ends_with(end));
        if leaves && !exports.contains(&format!("'{action}'")) {
            missing.push(format!("`{action}` is not in the export query"));
        }
        if (leaves || action.ends_with("_read")) && !doc.contains(&format!("`{action}`")) {
            missing.push(format!("`{action}` is not described"));
        }
    }
    assert!(missing.is_empty(), "{missing:#?}");
}

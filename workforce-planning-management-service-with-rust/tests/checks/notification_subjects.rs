//! A notification that names a person says whose name it is, so that erasing them removes it (WPM-D295): every call that
//! builds its text from a person's name also puts `worker_pid` in the data. It reads the source, so it cannot see a name
//! that reaches the text by another variable; `tests/requests/erasure_complete.rs` reads the messages themselves.

use std::fs;
use std::path::{Path, PathBuf};

fn sources(dir: &Path, into: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap().filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, into);
        } else if path.extension().is_some_and(|x| x == "rs") {
            into.push(path);
        }
    }
}

#[test]
fn a_notification_that_names_a_person_records_their_pid() {
    let mut files = Vec::new();
    sources(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    let (mut calls, mut bad) = (0, Vec::new());
    for path in files {
        let source = fs::read_to_string(&path).unwrap();
        for (at, _) in source.match_indices("db::notify(") {
            let call = &source[at..];
            let call = &call[..call.find(".await").unwrap_or(call.len())];
            calls += 1;
            if (call.contains("display_name") || call.contains("subject_name"))
                && !call.contains("worker_pid")
            {
                bad.push(format!("{}: {call}", path.display()));
            }
        }
    }
    assert!(calls > 20, "found only {calls} notification calls");
    assert!(bad.is_empty(), "\n{}\n", bad.join("\n"));
}

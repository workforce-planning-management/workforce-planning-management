//! A transaction never asks the pool for a second connection (WPM-R304). It holds its own connection, and often a lock, while it
//! waits; enough of them at once would hold every connection and none could finish. What a handler needs to read by another
//! connection, it reads before the transaction opens.

use std::fs;
use std::path::{Path, PathBuf};

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap().filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|x| x == "rs") {
            out.push(path);
        }
    }
}

/// The lines that ask the pool, or hand the application's context to something that may, between `.begin()` and `.commit()`.
fn second_connections(source: &str) -> Vec<(usize, String)> {
    let mut open = false;
    let mut found = Vec::new();
    for (number, line) in source.lines().enumerate() {
        let code = line.split("//").next().unwrap_or(line);
        if code.contains(".begin()") {
            open = true;
            continue;
        }
        // The transaction ends at its commit or roll-back, or with the function (a closing brace in the first column).
        if code.contains(".commit()") || code.contains(".rollback()") || code.starts_with('}') {
            open = false;
        }
        let asks = [
            "pool(ctx)",
            "pool(&ctx)",
            "(ctx,",
            "(&ctx,",
            "(ctx)",
            "(&ctx)",
        ]
        .iter()
        .any(|call| code.contains(call));
        if open && asks {
            found.push((number + 1, line.trim().to_string()));
        }
    }
    found
}

#[test]
fn a_transaction_never_waits_for_a_second_connection() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&root, &mut files);
    let mut opened = 0;
    let mut bad = Vec::new();
    for path in &files {
        let source = fs::read_to_string(path).unwrap();
        opened += source.matches(".begin()").count();
        for (number, line) in second_connections(&source) {
            bad.push(format!("{}:{number}: {line}", path.display()));
        }
    }
    assert!(opened > 100, "found only {opened} transactions");
    assert!(bad.is_empty(), "\n{}\n", bad.join("\n"));
}

#[test]
fn the_check_sees_a_pool_read_inside_a_transaction_and_not_one_outside() {
    let inside = "async fn f() {\n    let mut tx = pool.begin().await?;\n    let w = worker_by_pid(ctx, pid).await?;\n    tx.commit().await?;\n}\n";
    assert_eq!(second_connections(inside).len(), 1);
    let outside = "async fn f() {\n    let w = worker_by_pid(ctx, pid).await?;\n    let mut tx = pool.begin().await?;\n    tx.commit().await?;\n    g(ctx, 1).await?;\n}\n";
    assert_eq!(second_connections(outside), []);
}

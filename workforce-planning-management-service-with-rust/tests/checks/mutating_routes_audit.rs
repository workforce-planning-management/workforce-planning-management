//! Every mutating HTTP route reaches an audit write (`WPM-R16`, `WPM-D107`, `WPM-T668`).
//!
//! Because `db::audit` also stamps the request's idempotency claim as committed inside the change's
//! own transaction (`crate::idempotency::mark_committed`), a mutating route that skips `db::audit`
//! would break both the audit trail invariant and lost-response idempotency recovery.
//!
//! DB-free: walks every `post(...)`, `put(...)`, `patch(...)`, and `delete(...)` handler registered
//! in `src/controllers/**/*.rs` and traces calls across local functions, `use` imports, sibling
//! submodules, `super::` / `crate::` paths, and file-local `macro_rules!` handler generators until
//! it finds a `db::audit(` or `audit_in(` call.
//!
//! Routes that deliberately write no audit entry (read-only `POST` queries and strictly idempotent
//! read receipts / derived sweeps) are listed in [`EXEMPT_MUTATING_HANDLERS`] with their reason.
//! That list may only shrink: any entry that now reaches an audit call, or no longer matches a
//! registered route, fails this check.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// `(relative controller file, HTTP method, handler expression, reason)` for mutating HTTP routes
/// that intentionally do not call `db::audit`.
const EXEMPT_MUTATING_HANDLERS: &[(&str, &str, &str, &str)] = &[
    (
        "announcements.rs",
        "POST",
        "mark_read",
        "idempotent read receipt; repeating produces the same state (WPM-T668)",
    ),
    (
        "capacity/mod.rs",
        "POST",
        "start_check",
        "read-only calculation using POST for a JSON payload; stores nothing",
    ),
    (
        "duplicates.rs",
        "POST",
        "possible_duplicates",
        "read-only duplicate lookup using POST for a JSON payload; stores nothing",
    ),
    (
        "early_warning.rs",
        "POST",
        "run_sweep",
        "idempotent derived-state sweep matching the scheduled task",
    ),
    (
        "me.rs",
        "POST",
        "super::announcements::mark_mine_read",
        "idempotent self-service read receipt; repeating produces the same state (WPM-T668)",
    ),
    (
        "notifications.rs",
        "POST",
        "mark_read",
        "idempotent read receipt setting read_at on the caller's own notification",
    ),
];

struct FileIndex {
    text: String,
    fns: BTreeMap<String, String>,
    macro_generated: BTreeMap<String, String>,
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

fn is_ident_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn is_path_char(b: u8) -> bool {
    is_ident_char(b) || b == b':'
}

fn extract_fns_and_macros(text: &str) -> FileIndex {
    let bytes = text.as_bytes();
    let mut starts: Vec<(usize, String, bool)> = Vec::new();
    let mut line_start = 0;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("macro_rules!") {
            let rest = rest.trim_start();
            let end = rest.bytes().take_while(|&b| is_ident_char(b)).count();
            if end > 0 {
                starts.push((line_start, rest[..end].to_string(), true));
            }
        } else if !trimmed.starts_with("//")
            && line
                .as_bytes()
                .first()
                .is_none_or(|b| !b.is_ascii_whitespace())
        {
            // Top-level function definition (`fn name`, `async fn name`, `pub ... fn name`).
            let mut rest = trimmed;
            if let Some(after_pub) = rest.strip_prefix("pub") {
                if after_pub.starts_with('(') {
                    if let Some(close) = after_pub.find(')') {
                        rest = after_pub[close + 1..].trim_start();
                    }
                } else if after_pub.starts_with(char::is_whitespace) {
                    rest = after_pub.trim_start();
                }
            }
            if let Some(after_async) = rest.strip_prefix("async")
                && after_async.starts_with(char::is_whitespace)
            {
                rest = after_async.trim_start();
            }
            if let Some(after_fn) = rest.strip_prefix("fn")
                && after_fn.starts_with(char::is_whitespace)
            {
                let rest = after_fn.trim_start();
                let end = rest.bytes().take_while(|&b| is_ident_char(b)).count();
                if end > 0 {
                    starts.push((line_start, rest[..end].to_string(), false));
                }
            }
        }
        line_start += line.len();
    }

    let mut fns = BTreeMap::new();
    let mut macros = BTreeMap::new();
    for (idx, (start, name, is_macro)) in starts.iter().enumerate() {
        let end = starts.get(idx + 1).map_or(bytes.len(), |(s, _, _)| *s);
        let body = text[*start..end].to_string();
        if *is_macro {
            macros.insert(name.clone(), body);
        } else {
            fns.insert(name.clone(), body);
        }
    }

    // Match top-level `<macro_name>!(<fn_name>, ...);` invocations to the macro's body.
    let mut macro_generated = BTreeMap::new();
    for (macro_name, macro_body) in &macros {
        let needle = format!("{macro_name}!(");
        let mut from = 0;
        while let Some(pos) = text[from..].find(&needle) {
            let abs = from + pos;
            from = abs + needle.len();
            let args = text[from..].trim_start();
            let end = args.bytes().take_while(|&b| is_ident_char(b)).count();
            if end > 0 {
                macro_generated.insert(args[..end].to_string(), macro_body.clone());
            }
        }
    }

    FileIndex {
        text: text.to_string(),
        fns,
        macro_generated,
    }
}

fn find_mutating_routes(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for method in ["post", "put", "patch", "delete"] {
        let needle = format!("{method}(");
        let bytes = text.as_bytes();
        let mut from = 0;
        while let Some(pos) = text[from..].find(&needle) {
            let abs = from + pos;
            from = abs + needle.len();
            // Skip comments on this line.
            let line_start = text[..abs].rfind('\n').map_or(0, |i| i + 1);
            if text[line_start..abs].contains("//") {
                continue;
            }
            // Must not be part of a longer identifier.
            if abs > 0 && is_ident_char(bytes[abs - 1]) {
                continue;
            }
            // A method call is a route only when it is chained on another call, as `get(list).post(create)` is; `client.post(url)`
            // is not.
            if abs > 0 && bytes[abs - 1] == b'.' && !text[..abs - 1].trim_end().ends_with(')') {
                continue;
            }
            let after = text[from..].trim_start();
            let len = after.bytes().take_while(|&b| is_path_char(b)).count();
            if len == 0 {
                continue;
            }
            let trailing = after[len..].trim_start();
            if trailing.starts_with(')') {
                let handler = after[..len].to_string();
                out.push((method.to_ascii_uppercase(), handler));
            }
        }
    }
    out
}

fn body_calls_audit(body: &str) -> bool {
    for needle in ["db::audit(", "audit_in(", "audit("] {
        let mut from = 0;
        while let Some(pos) = body[from..].find(needle) {
            let abs = from + pos;
            from = abs + needle.len();
            let line_start = body[..abs].rfind('\n').map_or(0, |i| i + 1);
            if body[line_start..abs].contains("//") {
                continue;
            }
            // Reject `foo_audit(` when matching bare `audit(`.
            if needle == "audit(" && abs > 0 && is_ident_char(body.as_bytes()[abs - 1]) {
                continue;
            }
            return true;
        }
    }
    false
}

fn extract_callees(body: &str) -> Vec<String> {
    let bytes = body.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'(' && i > 0 {
            let mut end = i;
            while end > 0 && bytes[end - 1].is_ascii_whitespace() {
                end -= 1;
            }
            let mut start = end;
            while start > 0 && is_path_char(bytes[start - 1]) {
                start -= 1;
            }
            if start < end {
                let candidate = &body[start..end];
                if !matches!(
                    candidate,
                    "if" | "while"
                        | "for"
                        | "match"
                        | "Ok"
                        | "Err"
                        | "Some"
                        | "None"
                        | "Vec"
                        | "String"
                        | "json"
                        | "format"
                        | "vec"
                ) {
                    out.push(candidate.to_string());
                }
            }
        }
        i += 1;
    }
    out
}

fn sub_mod_files(file: &Path, index: &BTreeMap<PathBuf, FileIndex>) -> Vec<PathBuf> {
    let dir = if file.file_name().is_some_and(|n| n == "mod.rs") {
        file.parent().unwrap().to_path_buf()
    } else {
        file.with_extension("")
    };
    if !dir.is_dir() {
        return Vec::new();
    }
    index
        .keys()
        .filter(|p| p.parent() == Some(dir.as_path()) && *p != file)
        .cloned()
        .collect()
}

fn resolve_use_imports(file: &Path, text: &str, name: &str) -> Vec<String> {
    let mut out = Vec::new();
    for stmt in text.split(';') {
        let Some(at) = stmt.find("use ") else {
            continue;
        };
        let rest = stmt[at + 4..].trim();
        if let Some(brace_open) = rest.find("::{")
            && let Some(brace_close) = rest[brace_open + 3..].find('}')
        {
            let prefix = rest[..brace_open].trim();
            let items = &rest[brace_open + 3..brace_open + 3 + brace_close];
            for item in items.split(',') {
                let item = item.trim();
                let (orig, alias) = item
                    .split_once(" as ")
                    .map_or((item, item), |(o, a)| (o.trim(), a.trim()));
                if alias == name {
                    out.push(format!("{prefix}::{orig}"));
                }
            }
        } else if let Some(prefix) = rest.strip_suffix(&format!("::{name}")) {
            out.push(format!("{prefix}::{name}"));
        }
    }
    let _ = file;
    out
}

fn resolve_targets(
    src_root: &Path,
    ctrl_root: &Path,
    file: &Path,
    name: &str,
    index: &BTreeMap<PathBuf, FileIndex>,
) -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();
    if name.contains("::") {
        let parts: Vec<&str> = name.split("::").collect();
        let short = (*parts.last().unwrap()).to_string();
        let mut bases = Vec::new();
        if parts[0] == "super" && parts.len() >= 3 {
            let parent = file.parent().unwrap();
            let mod_name = parts[1];
            bases.push(parent.join(format!("{mod_name}.rs")));
            bases.push(parent.join(mod_name).join("mod.rs"));
        } else if parts[0] == "crate" && parts.len() >= 3 {
            let mut rel = src_root.to_path_buf();
            for p in &parts[1..parts.len() - 1] {
                rel.push(p);
            }
            bases.push(rel.with_extension("rs"));
            bases.push(rel.join("mod.rs"));
        } else if parts.len() >= 2 {
            let mod_name = parts[parts.len() - 2];
            for dir in [file.parent().unwrap(), &file.with_extension(""), ctrl_root] {
                bases.push(dir.join(format!("{mod_name}.rs")));
                bases.push(dir.join(mod_name).join("mod.rs"));
            }
        }
        for candidate in bases {
            if let Some(fi) = index.get(&candidate) {
                if fi.fns.contains_key(&short) || fi.macro_generated.contains_key(&short) {
                    out.push((candidate.clone(), short.clone()));
                }
                for sub in sub_mod_files(&candidate, index) {
                    if let Some(sfi) = index.get(&sub)
                        && (sfi.fns.contains_key(&short)
                            || sfi.macro_generated.contains_key(&short))
                    {
                        out.push((sub, short.clone()));
                    }
                }
            }
        }
        return out;
    }

    if let Some(fi) = index.get(file) {
        if fi.fns.contains_key(name) || fi.macro_generated.contains_key(name) {
            out.push((file.to_path_buf(), name.to_string()));
            return out;
        }
        for sub in sub_mod_files(file, index) {
            if let Some(sfi) = index.get(&sub)
                && (sfi.fns.contains_key(name) || sfi.macro_generated.contains_key(name))
            {
                out.push((sub, name.to_string()));
            }
        }
        if !out.is_empty() {
            return out;
        }
        for imported in resolve_use_imports(file, &fi.text, name) {
            out.extend(resolve_targets(src_root, ctrl_root, file, &imported, index));
        }
    }
    out
}

fn reaches_audit(
    src_root: &Path,
    ctrl_root: &Path,
    file: &Path,
    name: &str,
    index: &BTreeMap<PathBuf, FileIndex>,
    seen: &mut BTreeSet<(PathBuf, String)>,
) -> bool {
    for (tf, tn) in resolve_targets(src_root, ctrl_root, file, name, index) {
        if !seen.insert((tf.clone(), tn.clone())) {
            continue;
        }
        let Some(fi) = index.get(&tf) else {
            continue;
        };
        let Some(body) = fi.fns.get(&tn).or_else(|| fi.macro_generated.get(&tn)) else {
            continue;
        };
        if body_calls_audit(body) {
            return true;
        }
        for callee in extract_callees(body) {
            if callee == tn {
                continue;
            }
            if reaches_audit(src_root, ctrl_root, &tf, &callee, index, seen) {
                return true;
            }
        }
    }
    false
}

#[test]
fn every_mutating_route_reaches_an_audit_write_or_is_exempt() {
    let src_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let ctrl_root = src_root.join("controllers");
    let mut all_files = Vec::new();
    collect_rs(&src_root, &mut all_files);

    let mut index = BTreeMap::new();
    for path in &all_files {
        let text = fs::read_to_string(path).unwrap();
        index.insert(path.clone(), extract_fns_and_macros(&text));
    }

    let mut ctrl_files = Vec::new();
    collect_rs(&ctrl_root, &mut ctrl_files);

    let exempt: BTreeSet<(String, String, String)> = EXEMPT_MUTATING_HANDLERS
        .iter()
        .map(|(f, m, h, _)| ((*f).to_string(), (*m).to_string(), (*h).to_string()))
        .collect();

    let mut checked = 0_usize;
    let mut missing = Vec::new();
    let mut seen_exempt = BTreeSet::new();
    let mut audited_but_exempt = Vec::new();

    for path in &ctrl_files {
        let rel = path
            .strip_prefix(&ctrl_root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let text = &index[path].text;
        for (method, handler) in find_mutating_routes(text) {
            checked += 1;
            let key = (rel.clone(), method.clone(), handler.clone());
            let mut seen = BTreeSet::new();
            let audited = reaches_audit(&src_root, &ctrl_root, path, &handler, &index, &mut seen);
            if exempt.contains(&key) {
                seen_exempt.insert(key.clone());
                if audited {
                    audited_but_exempt.push(format!("{rel}: {method} {handler}"));
                }
            } else if !audited {
                missing.push(format!("{rel}: {method} {handler}"));
            }
        }
    }

    let stale_exempt: Vec<String> = exempt
        .difference(&seen_exempt)
        .map(|(f, m, h)| format!("{f}: {m} {h}"))
        .collect();

    assert!(
        checked > 350,
        "expected >350 mutating route bindings, found only {checked}"
    );
    assert!(
        missing.is_empty(),
        "mutating routes with no reachable db::audit call (add db::audit inside the write transaction or document an explicit exemption):\n  {}",
        missing.join("\n  ")
    );
    assert!(
        audited_but_exempt.is_empty(),
        "exempt routes that now audit — remove them from EXEMPT_MUTATING_HANDLERS:\n  {}",
        audited_but_exempt.join("\n  ")
    );
    assert!(
        stale_exempt.is_empty(),
        "stale EXEMPT_MUTATING_HANDLERS entries matching no route:\n  {}",
        stale_exempt.join("\n  ")
    );
}

#[test]
fn the_audit_check_catches_an_unaudited_handler_and_follows_helpers() {
    let synthetic = r#"
pub fn routes() {
    let _ = post(audited_direct);
    let _ = post(audited_via_helper);
    let _ = post(unaudited);
    let _ = get(list).post(chained_after_get);
    let _ = put(audited_direct)
        .delete(chained_on_the_next_line);
    client.post(address);
}
async fn audited_direct() {
    db::audit(&mut tx, "x", pid, "created", None, None).await;
}
async fn audited_via_helper() {
    helper().await;
}
async fn helper() {
    db::audit(&mut tx, "x", pid, "updated", None, None).await;
}
async fn unaudited() {
    sqlx::query("INSERT INTO t VALUES (1)").execute(&mut *tx).await;
}
"#;
    let fake_root = PathBuf::from("/synthetic/src");
    let fake_ctrl = fake_root.join("controllers");
    let fake_file = fake_ctrl.join("sample.rs");
    let mut index = BTreeMap::new();
    index.insert(fake_file.clone(), extract_fns_and_macros(synthetic));
    assert_eq!(
        find_mutating_routes(synthetic),
        vec![
            ("POST".into(), "audited_direct".into()),
            ("POST".into(), "audited_via_helper".into()),
            ("POST".into(), "unaudited".into()),
            ("POST".into(), "chained_after_get".into()),
            ("PUT".into(), "audited_direct".into()),
            ("DELETE".into(), "chained_on_the_next_line".into()),
        ]
    );
    assert!(reaches_audit(
        &fake_root,
        &fake_ctrl,
        &fake_file,
        "audited_direct",
        &index,
        &mut BTreeSet::new()
    ));
    assert!(reaches_audit(
        &fake_root,
        &fake_ctrl,
        &fake_file,
        "audited_via_helper",
        &index,
        &mut BTreeSet::new()
    ));
    assert!(!reaches_audit(
        &fake_root,
        &fake_ctrl,
        &fake_file,
        "unaudited",
        &index,
        &mut BTreeSet::new()
    ));
}

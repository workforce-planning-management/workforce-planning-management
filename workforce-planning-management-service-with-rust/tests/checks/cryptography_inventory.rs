//! The cryptography inventory cannot go stale unnoticed (WPM-R313): every known cryptographic package in a lock file is named in
//! `spec/governance/cryptography-inventory.md`. The lists below are the names we know of; a package they do not know passes unseen.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Rust packages that do cryptography or choose how it is done.
const RUST: &[&str] = &[
    "aes",
    "aes-gcm",
    "argon2",
    "aws-lc-rs",
    "aws-lc-sys",
    "bcrypt",
    "blake2",
    "blake3",
    "boring",
    "chacha20",
    "chacha20poly1305",
    "curve25519-dalek",
    "ecdsa",
    "ed25519",
    "ed25519-dalek",
    "hmac",
    "jsonwebtoken",
    "libcrux-ml-dsa",
    "libcrux-ml-kem",
    "md-5",
    "ml-dsa",
    "ml-kem",
    "native-tls",
    "openssl",
    "oqs",
    "p256",
    "p384",
    "pbkdf2",
    "ring",
    "rsa",
    "rustls",
    "rustls-webpki",
    "rusty_paseto",
    "scrypt",
    "sha1",
    "sha1_smol",
    "sha2",
    "sha3",
    "x25519-dalek",
];

/// JavaScript packages that do cryptography.
const JAVASCRIPT: &[&str] = &[
    "@noble/ciphers",
    "@noble/curves",
    "@noble/hashes",
    "@noble/post-quantum",
    "argon2",
    "bcrypt",
    "bcryptjs",
    "crypto-js",
    "jose",
    "jsonwebtoken",
    "node-forge",
    "paseto",
    "tweetnacl",
];

fn read(relative: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The names in a `Cargo.lock`.
fn rust_packages(lock: &str) -> BTreeSet<&str> {
    lock.lines()
        .filter_map(|line| line.strip_prefix("name = \"")?.strip_suffix('"'))
        .collect()
}

/// The names in the keys of a `pnpm-lock.yaml`: two spaces, an optional quote, `name@version`.
fn javascript_packages(lock: &str) -> BTreeSet<&str> {
    lock.lines()
        .filter_map(|line| {
            let key = line
                .strip_prefix("  ")?
                .strip_suffix(':')?
                .trim_matches('\'');
            let (name, _version) = key.rsplit_once('@')?;
            (!name.is_empty() && !name.starts_with(' ')).then_some(name)
        })
        .collect()
}

#[test]
fn every_known_cryptographic_package_is_in_the_inventory() {
    let inventory = read("spec/governance/cryptography-inventory.md");
    let named = |name: &str| inventory.contains(&format!("`{name}`"));
    let mut missing: BTreeSet<&str> = BTreeSet::new();
    for lock in [
        "workforce-planning-management-service-with-rust/Cargo.lock",
        "workforce-planning-management-matcher-with-rust/Cargo.lock",
    ] {
        let text = read(lock);
        let packages = rust_packages(&text);
        assert!(packages.len() > 5, "{lock} was not understood");
        missing.extend(
            RUST.iter()
                .filter(|name| packages.contains(*name) && !named(name)),
        );
    }
    let text = read("workforce-planning-management-ui-with-svelte/pnpm-lock.yaml");
    let packages = javascript_packages(&text);
    assert!(packages.len() > 20, "the pnpm lock file was not understood");
    missing.extend(
        JAVASCRIPT
            .iter()
            .filter(|name| packages.contains(*name) && !named(name)),
    );
    assert!(
        missing.is_empty(),
        "name these in spec/governance/cryptography-inventory.md, with their use: {missing:?}"
    );
}

/// The experimental post-quantum packages in a lock file.
fn experimental_post_quantum<'a>(names: &BTreeSet<&'a str>) -> Vec<&'a str> {
    // A name that starts with one of these is a binding to, or an implementation of, a post-quantum scheme.
    const FORBIDDEN_PREFIXES: &[&str] = &[
        "crystals-",
        "dilithium",
        "fips203",
        "fips204",
        "fips205",
        "kyber",
        "libcrux-kem",
        "libcrux-ml-",
        "liboqs",
        "ml-dsa",
        "ml-kem",
        "mldsa",
        "mlkem",
        "oqs",
        "pqc-",
        "pqc_",
        "pqcrypto",
        "slh-dsa",
        "sphincs",
        "@noble/post-quantum",
        "@openquantumsafe/",
    ];
    names
        .iter()
        .copied()
        .filter(|name| FORBIDDEN_PREFIXES.iter().any(|p| name.starts_with(p)))
        .collect()
}

#[test]
fn a_post_quantum_package_is_seen_whatever_its_exact_name() {
    let rust = "name = \"pqcrypto\"\nname = \"pqcrypto-kyber\"\nname = \"pqc_dilithium\"\nname = \"kyber-kem\"\n\
                name = \"fips203\"\nname = \"fips204\"\nname = \"slh-dsa\"\nname = \"liboqs\"\nname = \"oqs-sys\"\n\
                name = \"ml-kem\"\nname = \"libcrux-kem\"\nname = \"sphincsplus\"\n";
    let names = rust_packages(rust);
    assert_eq!(
        experimental_post_quantum(&names).len(),
        names.len(),
        "{names:?}"
    );
    let js = "  '@noble/post-quantum@0.2.0':\n  crystals-kyber@5.0.0:\n  mlkem@2.0.0:\n  '@openquantumsafe/oqs@1.0.0':\n";
    let names = javascript_packages(js);
    assert_eq!(
        experimental_post_quantum(&names).len(),
        names.len(),
        "{names:?}"
    );
    // The audited provider the service uses (WPM-D251) and ordinary neighbours are not.
    let plain = "name = \"aws-lc-rs\"\nname = \"aws-lc-sys\"\nname = \"rustls\"\nname = \"libcrux-intrinsics\"\nname = \"sha3\"\n";
    assert!(experimental_post_quantum(&rust_packages(plain)).is_empty());
}

/// Every `Cargo.lock` and `pnpm-lock.yaml` in the repository, outside build and dependency directories.
fn lock_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("directory") {
        let entry = entry.expect("entry");
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if entry.file_type().expect("type").is_dir() {
            if !(name.starts_with('.') || name == "target" || name == "node_modules") {
                lock_files(&entry.path(), out);
            }
        } else if name == "Cargo.lock" || name == "pnpm-lock.yaml" {
            out.push(entry.path());
        }
    }
}

// WPM-R314: do not adopt unaudited or experimental post-quantum packages in lockfiles.
#[test]
fn no_unaudited_post_quantum_package_is_in_a_lockfile() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut locks = Vec::new();
    lock_files(&root, &mut locks);
    for expected in [
        "workforce-planning-management-service-with-rust/Cargo.lock",
        "workforce-planning-management-service-with-rust/tests/load/Cargo.lock",
        "workforce-planning-management-matcher-with-rust/Cargo.lock",
        "workforce-planning-management-ui-with-svelte/pnpm-lock.yaml",
        "workforce-planning-management.github.io/pnpm-lock.yaml",
    ] {
        assert!(locks.contains(&root.join(expected)), "{expected} not read");
    }
    for lock in locks {
        let text = std::fs::read_to_string(&lock).expect("lock file");
        let packages = if lock.ends_with("Cargo.lock") {
            rust_packages(&text)
        } else {
            javascript_packages(&text)
        };
        assert!(packages.len() > 5, "{} was not understood", lock.display());
        let found = experimental_post_quantum(&packages);
        assert!(
            found.is_empty(),
            "{} carries experimental PQ packages: {found:?}",
            lock.display()
        );
    }
}

//! The cryptography inventory cannot go stale unnoticed (WPM-R313): every known cryptographic package in a lock file is named in
//! `spec/governance/cryptography-inventory.md`. The lists below are the names we know of; a package they do not know passes unseen.

use std::collections::BTreeSet;
use std::path::Path;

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

// WPM-R314: do not adopt unaudited or experimental post-quantum packages in lockfiles.
#[test]
fn no_unaudited_post_quantum_package_is_in_a_lockfile() {
    const FORBIDDEN_RUST: &[&str] = &[
        "libcrux-ml-dsa",
        "libcrux-ml-kem",
        "ml-dsa",
        "ml-kem",
        "oqs",
    ];
    for lock in [
        "workforce-planning-management-service-with-rust/Cargo.lock",
        "workforce-planning-management-matcher-with-rust/Cargo.lock",
    ] {
        let text = read(lock);
        let packages = rust_packages(&text);
        let found: Vec<&str> = FORBIDDEN_RUST
            .iter()
            .copied()
            .filter(|name| packages.contains(*name))
            .collect();
        assert!(
            found.is_empty(),
            "{lock} carries experimental PQ packages: {found:?}"
        );
    }
    let js_text = read("workforce-planning-management-ui-with-svelte/pnpm-lock.yaml");
    let js = javascript_packages(&js_text);
    assert!(
        !js.contains("@noble/post-quantum"),
        "UI lockfile carries experimental PQ package @noble/post-quantum"
    );
}

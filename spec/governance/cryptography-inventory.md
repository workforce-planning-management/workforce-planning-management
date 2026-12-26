# Cryptography inventory (WPM-R313)

> ⚠️ **Demo software, not yet ready for production use.** Written by an AI agent from the code on 2026-12-04. No cryptographer or security
> officer has reviewed it. It is not a claim that WPM is quantum-safe or compliant with anything. The guidance it follows is
> [post-quantum-cryptography](../post-quantum-cryptography/index.md); what WPM requires of itself is in
> [post-quantum-cryptography-in-wpm.md](../post-quantum-cryptography-in-wpm.md).

"At risk" means at risk from a large quantum computer only. "Now" is traffic or data that could be recorded today and read later.

## Uses

| Use | Where | Library | Algorithm | At risk | Other end owned by | State on 2026-12-04 |
|---|---|---|---|---|---|---|
| Browser to the interface | deployer's TLS proxy | the proxy | TLS | **Now** | deployer, browser | Not WPM's code. Set the hybrid at the proxy and measure it |
| Interface to the service | SvelteKit server's `fetch` | Node 26 | TLS, if the address is `https` | **Now** | deployer | Node's default list; WPM pins none. Not measured |
| Service listens | plain HTTP behind the proxy | none | none | **Now**, if the hop leaves the host | deployer | Keep the hop on the host or re-encrypt it |
| Service to identity key URLs (PASETO keys, JWKS), entity lookups, webhooks, SCIM | `reqwest` | `rustls` with `aws-lc-rs` | TLS 1.3 offers `X25519MLKEM768` first | **Now**, if the peer does not take the hybrid | each peer | Offer tested; no real peer measured |
| Service to Redis (`rediss://`) | `src/shared_cache.rs` | `rustls` with `aws-lc-rs` | the same | The same | deployer | Offer tested; no real server measured |
| Service to PostgreSQL | `sqlx` | `rustls` with `aws-lc-rs` | TLS 1.3 offers `X25519MLKEM768` first | **Now**, if the server does not take the hybrid | deployer | Offer tested; negotiated with a local PostgreSQL 18 that accepts only the hybrid (2026-12-06; PostgreSQL 19 has the same `ssl_groups` setting and default). No deployed server measured |
| `pg_dump`, `pg_restore`, `psql` | `scripts/` | the client's OpenSSL | TLS | **Now** | deployer | Depends on the installed OpenSSL and the server. Not measured |
| SSH, VPN, CI, GitHub, package and image registries | outside the repository | theirs | theirs | theirs | deployer, GitHub | Not assessed |
| Backups | `scripts/backup.sh` | `openssl`, Python `hashlib` | AES-256-CBC, HMAC-SHA-256, PBKDF2 from a passphrase | No | deployer | No public-key wrapping in WPM. If the deployer wraps the passphrase with RSA or elliptic curves: **now** |
| Data at rest | database, volumes | deployer's | deployer's | No, unless keys are wrapped with RSA or elliptic curves | deployer | Not WPM's code |
| Audit chain, idempotency fingerprints, link tokens | migrations, `src/idempotency.rs` | PostgreSQL, `sha2` | SHA-256 | No | WPM | |
| List cursors, webhook signatures | `axa`, `src/tasks/webhook_deliver.rs` | `hmac`, `sha2` | HMAC-SHA-256 | No | WPM, webhook receiver | |
| Sign-in tokens, default build | `src/auth/paseto.rs` | `rusty_paseto`, `ed25519-dalek` | PASETO v4.public (Ed25519) | Later | sibling authentication service | PASETO has no post-quantum version |
| Sign-in tokens, `keycloak` build | `src/auth/keycloak.rs` | `jsonwebtoken` on `aws-lc-rs` | RS256, ES256 | Later | the identity provider | Verification only |
| Credentials WPM issues (Open Badges, `vc+jwt`) | `crates/workforce-planning-management-domain/src/credential.rs` | `ed25519-dalek` | EdDSA, named in the header; others refused | Later; a credential may be shown for years | whoever verifies it | Replaceable through `SignatureAlgorithm` / `kid` / `jwks` two-key rotation (WPM-T699); still `EdDSA` until verifiers support `ML-DSA` |
| Release image signature and provenance | `scripts/container-release.sh`, `scripts/container-verify.sh`, `.github/workflows/release.yml` | OpenSSH `ssh-keygen -Y` | Ed25519 (namespace `wpm-container-release`) | Later | Maintainer (`deploy/signing/allowed_signers`) | Independent offline verification (WPM-D280); replaced keyless Sigstore/cosign and GitHub attestations (earlier tags v0.1.2–v0.4.0 kept their original signatures) |
| Passwords | none stored | | | | | WPM holds no password |

## Packages

A check ([`cryptography_inventory.rs`](../../workforce-planning-management-service-with-rust/tests/checks/cryptography_inventory.rs))
fails when a lock file holds a known cryptographic package that this table does not name. It knows a fixed list of names.

| Package | Why it is in the build |
|---|---|
| `rustls`, `rustls-webpki` | TLS for outbound requests, Redis and the database |
| `aws-lc-rs`, `aws-lc-sys` | The TLS provider the service installs (has the hybrid group); token signatures in the `keycloak` build |
| `ring` | Required by `axa`, `authentication-verifier` and `rusty_paseto`; WPM's own connections install or ask for `aws-lc-rs` |
| `ed25519-dalek`, `ed25519`, `curve25519-dalek` | Credential signatures and PASETO verification |
| `rusty_paseto` | PASETO v4.public |
| `jsonwebtoken` | JWT in the `keycloak` build |
| `sha2`, `sha1`, `md-5`, `hmac`, `chacha20` | Hashes and MACs; `md-5` is the database driver's old password method, `chacha20` its random generator |

## Who owns this

The maintainer, until a deployment names a security officer. Review it yearly, and when a standard, a runtime or a contract changes.

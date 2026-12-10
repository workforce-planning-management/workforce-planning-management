# Post-quantum cryptography in WPM

> ⚠️ **Demo software, not yet ready for production use.** No cryptographer, security officer or lawyer has reviewed this. WPM makes **no
> claim** to be quantum-safe, post-quantum compliant or quantum-ready.

How WPM applies the general guidance in [post-quantum-cryptography](post-quantum-cryptography/index.md). What is where, and its state, is
the [cryptography inventory](governance/cryptography-inventory.md).

## Requirements

- **WPM-R312** On every TLS connection the service opens (identity key URLs, entity lookups, webhooks, SCIM, Redis and
  PostgreSQL), it **shall** offer the hybrid group `X25519MLKEM768` first and keep classical groups for older peers. No group or curve is pinned
  in code. Acceptance: a test reads the first handshake message from an HTTPS request, a `rediss://` connection and a
  database connection (WPM-T697).
- **WPM-R313** WPM **shall** keep an inventory of its cryptography: each use, library, algorithm, whether it is at risk, and who owns the
  other end. A check **shall** fail when a lock file holds a known cryptographic package that the inventory does not name.
- **WPM-R314** WPM **shall not** use an unaudited or experimental post-quantum package, and no cryptography of its own. A document **shall
  not** claim that WPM is quantum-safe before the negotiated group is measured on every hop and a qualified person has reviewed it.

## Decisions

- **WPM-D251** The service installs `rustls`'s `aws-lc-rs` provider with `prefer-post-quantum`. This reverses part of WPM-T536
  (2026-11-17, no `aws-lc-rs`), because `ring` has no post-quantum group. `ring` stays linked because dependencies require it, so it cannot
  be banned yet. The database connection moved to `aws-lc-rs` with `axa` 0.25.0 (WPM-T697). The `keycloak` token signatures moved to `aws-lc-rs` (WPM-T698).
- **WPM-D252** Key exchange first, signatures later. Sign-in tokens and credentials keep Ed25519, RS256 or ES256 until the standard, the
  library and every verifier are ready.
- **WPM-D253** The hybrid is preferred, never required: no peer is refused for lacking it.
- **WPM-D254** `cargo deny` bans `ml-kem`, `ml-dsa`, `oqs`, `oqs-sys` and `native-tls`.

## What a deploying organization has to do

WPM's code cannot do these. Measure each hop with OpenSSL 3.5 or later:

```sh
openssl s_client -connect wpm.example:443 -tls1_3 -groups X25519MLKEM768 </dev/null 2>&1 | grep -i group
```

1. **The proxy in front of the interface and the API:** TLS 1.3 with `X25519MLKEM768` preferred.
2. **PostgreSQL 19:** its default `ssl_groups` is `X25519:prime256v1`, so set `ssl_groups = 'X25519MLKEM768:X25519:prime256v1'` (OpenSSL
   3.5 or later). This helps the service's own connection (WPM-T697), `psql`, `pg_dump` and `pg_restore`. The connection must also ask for
   TLS: put `sslmode=require` (or stronger) in the database URL.
3. **Redis, the identity provider, webhook receivers and SCIM:** each decides what is negotiated.
4. **Backups and disks:** check how their keys are wrapped.
5. **The risk register and the privacy assessment:** record that recorded traffic could be read later, and how long each kind of data must
   stay secret.

## Not done

- No negotiated group is recorded as a metric: the service's HTTP client does not report it (WPM-T700).
- No real server, proxy or identity provider was measured.
- The release image was checked only as far as the task entry (WPM-T696) says.

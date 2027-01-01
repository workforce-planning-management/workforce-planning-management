//! **External audit-chain anchoring** (WPM-R271, WPM-D218), DB-free and clock-free.
//!
//! An internal hash chain detects a missing middle row or an un-recomputed edit,
//! but a database owner who disables the immutability trigger can truncate the tail
//! or rewrite history and recompute hashes forward. Publishing a signed chain head
//! (`chain_seq` + `entry_hash`) to an external sink keyed by a secret the database
//! does not hold closes that gap: the verifier reports `truncated` when the chain
//! ends before the anchor and `rewritten` when the hash at the anchored sequence
//! differs.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::webhook::hmac_sha256;

/// Default publishing interval in minutes (WPM-R271).
pub const DEFAULT_ANCHOR_INTERVAL_MINUTES: u32 = 15_u32;
/// Minimum signing key length in bytes (128 bits).
pub const MIN_KEY_BYTES: usize = 16_usize;

/// A signed snapshot of the audit chain head published outside the database (WPM-R271).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChainAnchor {
    /// Anchored `audit_logs.chain_seq` (`>= 1`).
    pub chain_seq: i64,
    /// Anchored `audit_logs.entry_hash` (64 lowercase hex characters).
    pub entry_hash: String,
    /// Instant the anchor was signed (UTC).
    pub anchored_at: Timestamp,
    /// Identifier of the signing key held outside the database.
    pub key_id: String,
    /// Lowercase hex HMAC-SHA256 signature over the canonical payload.
    pub signature_hex: String,
}

/// Result of comparing the database's audit chain against a signed external anchor (WPM-R271).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum AnchorVerdict {
    /// Signature is valid, chain reaches at least `anchored_seq`, and the hash at `anchored_seq` matches.
    Consistent {
        /// Sequence verified against the anchor.
        anchored_seq: i64,
        /// Current chain head sequence in the database.
        head_seq: i64,
    },
    /// Database audit chain is shorter than the anchored sequence (tail was cut).
    Truncated {
        /// Sequence recorded in the anchor.
        anchor_seq: i64,
        /// Current maximum sequence in the database (0 if empty).
        current_head_seq: i64,
    },
    /// Hash at the anchored sequence differs from the anchor (or the row is missing).
    Rewritten {
        /// Anchored sequence whose hash disagreed.
        anchor_seq: i64,
        /// Hash recorded in the signed anchor.
        expected_hash: String,
        /// Hash currently stored in the database (empty if row missing).
        actual_hash: String,
    },
    /// Anchor signature did not verify under the supplied external key.
    InvalidSignature,
}

fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64_usize && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn encode_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len().checked_mul(2_usize).unwrap_or(0_usize));
    for &b in bytes {
        let hi = usize::from(b >> 4_u8);
        let lo = usize::from(b & 0x0f_u8);
        if let Some(&c) = DIGITS.get(hi) {
            out.push(char::from(c));
        }
        if let Some(&c) = DIGITS.get(lo) {
            out.push(char::from(c));
        }
    }
    out
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0_u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0_u8
}

/// Canonical byte payload signed for an anchor.
#[must_use]
pub fn canonical_payload(
    chain_seq: i64,
    entry_hash: &str,
    anchored_at: Timestamp,
    key_id: &str,
) -> String {
    format!("wpm-audit-anchor-v1\n{chain_seq}\n{entry_hash}\n{anchored_at}\n{key_id}")
}

/// Sign an audit chain head into a [`ChainAnchor`] using an external signing key (WPM-R271).
///
/// # Errors
/// Returns an error if any input is malformed or the key is shorter than [`MIN_KEY_BYTES`].
pub fn sign_anchor(
    chain_seq: i64,
    entry_hash: &str,
    anchored_at: Timestamp,
    key_id: &str,
    key: &[u8],
) -> Result<ChainAnchor, String> {
    if chain_seq < 1_i64 {
        return Err("chain_seq must be at least 1".to_string());
    }
    let hash_clean = entry_hash.trim();
    if !is_sha256_hex(hash_clean) {
        return Err("entry_hash must be 64 lowercase hexadecimal characters".to_string());
    }
    let kid = key_id.trim();
    if !(1_usize..=64_usize).contains(&kid.chars().count()) || kid.chars().any(char::is_whitespace)
    {
        return Err("key_id must be 1 to 64 non-whitespace characters".to_string());
    }
    if key.len() < MIN_KEY_BYTES {
        return Err(format!(
            "anchor signing key must be at least {MIN_KEY_BYTES} bytes"
        ));
    }
    let payload = canonical_payload(chain_seq, hash_clean, anchored_at, kid);
    let mac = hmac_sha256(key, payload.as_bytes());
    Ok(ChainAnchor {
        chain_seq,
        entry_hash: hash_clean.to_string(),
        anchored_at,
        key_id: kid.to_string(),
        signature_hex: encode_hex(&mac),
    })
}

/// Verify the HMAC-SHA256 signature on `anchor` in constant time.
#[must_use]
pub fn verify_signature(anchor: &ChainAnchor, key: &[u8]) -> bool {
    if key.len() < MIN_KEY_BYTES || !is_sha256_hex(&anchor.signature_hex) {
        return false;
    }
    let payload = canonical_payload(
        anchor.chain_seq,
        &anchor.entry_hash,
        anchor.anchored_at,
        &anchor.key_id,
    );
    let expected = encode_hex(&hmac_sha256(key, payload.as_bytes()));
    constant_time_eq(expected.as_bytes(), anchor.signature_hex.as_bytes())
}

/// Verify the database's current audit chain state against a signed external anchor (WPM-R271).
///
/// - Fails closed with [`AnchorVerdict::InvalidSignature`] if the anchor's signature is invalid.
/// - Reports [`AnchorVerdict::Truncated`] if `current_head_seq < anchor.chain_seq`.
/// - Reports [`AnchorVerdict::Rewritten`] if the stored hash at `anchor.chain_seq` is missing or differs.
/// - Reports [`AnchorVerdict::Consistent`] when signature, length, and hash all match.
#[must_use]
pub fn verify_against_anchor(
    anchor: &ChainAnchor,
    key: &[u8],
    current_head_seq: i64,
    hash_at_anchor_seq: Option<&str>,
) -> AnchorVerdict {
    if !verify_signature(anchor, key) {
        return AnchorVerdict::InvalidSignature;
    }
    if current_head_seq < anchor.chain_seq {
        return AnchorVerdict::Truncated {
            anchor_seq: anchor.chain_seq,
            current_head_seq,
        };
    }
    match hash_at_anchor_seq {
        Some(actual) if constant_time_eq(actual.as_bytes(), anchor.entry_hash.as_bytes()) => {
            AnchorVerdict::Consistent {
                anchored_seq: anchor.chain_seq,
                head_seq: current_head_seq,
            }
        }
        Some(actual) => AnchorVerdict::Rewritten {
            anchor_seq: anchor.chain_seq,
            expected_hash: anchor.entry_hash.clone(),
            actual_hash: actual.to_string(),
        },
        None => AnchorVerdict::Rewritten {
            anchor_seq: anchor.chain_seq,
            expected_hash: anchor.entry_hash.clone(),
            actual_hash: String::new(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &[u8] = b"external-siem-anchor-key-32bytes";

    fn ts() -> Timestamp {
        crate::dates::utc(2026, 12, 30, 9, 0, 0).unwrap()
    }

    #[test]
    fn signing_and_verifying_consistent_truncated_rewritten_and_tampered_anchors() {
        let h1 = "a".repeat(64);
        let h2 = "b".repeat(64);
        let anchor = sign_anchor(42, &h1, ts(), "siem-k1", KEY).expect("signed anchor");
        assert!(verify_signature(&anchor, KEY));
        assert!(!verify_signature(
            &anchor,
            b"wrong-key-of-sufficient-length!!"
        ));

        // Consistent at head and when chain has grown past anchor.
        assert_eq!(
            verify_against_anchor(&anchor, KEY, 42, Some(&h1)),
            AnchorVerdict::Consistent {
                anchored_seq: 42,
                head_seq: 42
            }
        );
        assert_eq!(
            verify_against_anchor(&anchor, KEY, 99, Some(&h1)),
            AnchorVerdict::Consistent {
                anchored_seq: 42,
                head_seq: 99
            }
        );

        // Tail truncated below anchor_seq.
        assert_eq!(
            verify_against_anchor(&anchor, KEY, 41, None),
            AnchorVerdict::Truncated {
                anchor_seq: 42,
                current_head_seq: 41
            }
        );

        // Hash rewritten at anchor_seq (even with chain >= 42).
        assert_eq!(
            verify_against_anchor(&anchor, KEY, 50, Some(&h2)),
            AnchorVerdict::Rewritten {
                anchor_seq: 42,
                expected_hash: h1.clone(),
                actual_hash: h2,
            }
        );

        // Missing row at anchor_seq while head > anchor_seq.
        assert_eq!(
            verify_against_anchor(&anchor, KEY, 50, None),
            AnchorVerdict::Rewritten {
                anchor_seq: 42,
                expected_hash: h1,
                actual_hash: String::new(),
            }
        );

        // Tampering with anchored sequence invalidates signature.
        let mut tampered = anchor;
        tampered.chain_seq = 41;
        assert_eq!(
            verify_against_anchor(&tampered, KEY, 50, Some(&"a".repeat(64))),
            AnchorVerdict::InvalidSignature
        );
    }

    #[test]
    fn validation_refuses_bad_seq_hash_key_id_and_short_key() {
        let good_hash = "0".repeat(64);
        assert!(sign_anchor(0, &good_hash, ts(), "k1", KEY).is_err());
        assert!(sign_anchor(1, "not-hex", ts(), "k1", KEY).is_err());
        assert!(sign_anchor(1, &good_hash, ts(), "bad key", KEY).is_err());
        assert!(sign_anchor(1, &good_hash, ts(), "k1", b"short").is_err());
    }

    #[test]
    fn the_smallest_key_and_first_sequence_are_accepted_and_a_shorter_key_verifies_nothing() {
        let key = [7_u8; MIN_KEY_BYTES];
        let hash = "a".repeat(64);
        let anchor = sign_anchor(1, &hash, ts(), "k", &key).expect("signed anchor");
        assert!(verify_signature(&anchor, &key));
        // A signature that is right for a key too short to be accepted.
        let short = [7_u8; MIN_KEY_BYTES - 1];
        let mut forged = anchor;
        let payload = canonical_payload(1, &hash, forged.anchored_at, &forged.key_id);
        forged.signature_hex = encode_hex(&hmac_sha256(&short, payload.as_bytes()));
        assert!(!verify_signature(&forged, &short));
    }

    #[test]
    fn a_hash_is_exactly_sixty_four_lowercase_hex_digits() {
        for bad in ["a".repeat(63), "a".repeat(65), "g".repeat(64)] {
            assert!(!is_sha256_hex(&bad), "{bad}");
            assert!(sign_anchor(1, &bad, ts(), "k", KEY).is_err(), "{bad}");
        }
    }
}

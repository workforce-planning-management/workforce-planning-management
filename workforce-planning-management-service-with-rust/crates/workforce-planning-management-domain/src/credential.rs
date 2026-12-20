//! Verifiable credentials out (WPM-R157, WPM-D109). DB-free and clock-free.
//!
//! A completed, verified CPD entry is issued as an **Open Badges 3.0** credential (1EdTech `OpenBadgeCredential`, a W3C Verifiable
//! Credential Data Model 2.0 credential), secured as a **JWT with `EdDSA` (Ed25519)**, the `vc+jwt` form of Verifiable Credentials JOSE
//! (RFC 7515 for the JWS, RFC 8037 for `EdDSA`). Revocation is a **Bitstring Status List** (W3C Recommendation, 15 May 2025):
//! a 131 072-bit list, left-most bit first, GZIP-compressed (RFC 1952) and written as multibase base64url without padding.
//!
//! Pinned: Open Badges context `context-3.0.3.json`, VC Data Model context `https://www.w3.org/ns/credentials/v2`.
//! The credential names **no person**: the worker holds it and shows it; the issuer is the employer.
//!
//! The gzip written here uses *stored* (uncompressed) blocks, which RFC 1952 and RFC 1951 allow; a list that is mostly zeroes is
//! still 16 KiB, which is the minimum the specification asks for, so nothing is gained by compressing it.

use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde_json::{Map, Value, json};
use sha2::Digest;
use uuid::Uuid;

/// Supported signing algorithms for issued credentials (WPM-D252, WPM-T699).
///
/// The verifier chooses which algorithms it allows; the token header cannot select one outside that list.
/// Post-quantum signature algorithms (such as ML-DSA) are added here once standards and verifiers are ready.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignatureAlgorithm {
    /// `EdDSA` over Ed25519 (RFC 8037).
    EdDsa,
}

impl SignatureAlgorithm {
    /// Every algorithm this build supports.
    pub const ALL: &[Self] = &[Self::EdDsa];

    /// Parse a JOSE `alg` header value. Unknown algorithms (including `none`) are refused.
    ///
    /// # Errors
    /// When `name` is not a supported algorithm identifier.
    pub fn parse(name: &str) -> Result<Self, String> {
        match name.trim() {
            "EdDSA" => Ok(Self::EdDsa),
            _ => Err("unsupported signature algorithm".to_string()),
        }
    }

    /// The JOSE `alg` identifier for this algorithm.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::EdDsa => "EdDSA",
        }
    }
}

#[derive(Clone)]
enum SecretKeyInner {
    EdDsa([u8; 32]),
}

/// Algorithm-tagged signing key material with no fixed key or signature size in its public API (WPM-T699).
#[derive(Clone)]
pub struct SigningKeyMaterial {
    kid: String,
    algorithm: SignatureAlgorithm,
    secret: SecretKeyInner,
}

impl fmt::Debug for SigningKeyMaterial {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SigningKeyMaterial")
            .field("kid", &self.kid)
            .field("algorithm", &self.algorithm)
            .field("secret", &"<redacted>")
            .finish()
    }
}

impl SigningKeyMaterial {
    /// Parse base64url-encoded private key material for `algorithm` and associate it with `kid`.
    ///
    /// # Errors
    /// When `kid` is blank, the text is not valid base64url, or the key length is invalid for `algorithm`.
    pub fn from_base64url(
        algorithm: SignatureAlgorithm,
        kid: impl Into<String>,
        text: &str,
    ) -> Result<Self, String> {
        let kid = kid.into();
        let kid = kid.trim().to_string();
        if kid.is_empty() {
            return Err("the key id must not be blank".to_string());
        }
        let secret = match algorithm {
            SignatureAlgorithm::EdDsa => SecretKeyInner::EdDsa(parse_seed(text)?),
        };
        Ok(Self {
            kid,
            algorithm,
            secret,
        })
    }

    /// The key identifier (`kid`).
    #[must_use]
    pub fn kid(&self) -> &str {
        &self.kid
    }

    /// The algorithm this key signs with.
    #[must_use]
    pub const fn algorithm(&self) -> SignatureAlgorithm {
        self.algorithm
    }

    /// The corresponding public verification key.
    #[must_use]
    pub fn public_key(&self) -> VerifyingKeyMaterial {
        let public = match &self.secret {
            SecretKeyInner::EdDsa(seed) => {
                PublicKeyInner::EdDsa(SigningKey::from_bytes(seed).verifying_key())
            }
        };
        VerifyingKeyMaterial {
            kid: self.kid.clone(),
            algorithm: self.algorithm,
            public,
        }
    }

    /// The public key as a JWK.
    #[must_use]
    pub fn jwk(&self) -> Value {
        self.public_key().jwk()
    }

    fn sign_bytes(&self, input: &[u8]) -> Vec<u8> {
        match &self.secret {
            SecretKeyInner::EdDsa(seed) => {
                SigningKey::from_bytes(seed).sign(input).to_bytes().to_vec()
            }
        }
    }
}

#[derive(Debug, Clone)]
enum PublicKeyInner {
    EdDsa(VerifyingKey),
}

/// Algorithm-tagged verification key material with no fixed key or signature size in its public API (WPM-T699).
#[derive(Debug, Clone)]
pub struct VerifyingKeyMaterial {
    kid: String,
    algorithm: SignatureAlgorithm,
    public: PublicKeyInner,
}

impl VerifyingKeyMaterial {
    /// Parse base64url-encoded public key material for `algorithm` and associate it with `kid`.
    ///
    /// # Errors
    /// When `kid` is blank, the text is not valid base64url, or the bytes are invalid for `algorithm`.
    pub fn from_base64url(
        algorithm: SignatureAlgorithm,
        kid: impl Into<String>,
        text: &str,
    ) -> Result<Self, String> {
        let kid = kid.into();
        let kid = kid.trim().to_string();
        if kid.is_empty() {
            return Err("the key id must not be blank".to_string());
        }
        let raw = unb64(text)?;
        let public = match algorithm {
            SignatureAlgorithm::EdDsa => {
                let bytes: [u8; 32] = raw
                    .try_into()
                    .map_err(|_| "the public key must be 32 bytes, base64url".to_string())?;
                PublicKeyInner::EdDsa(
                    VerifyingKey::from_bytes(&bytes).map_err(|_| "bad public key".to_string())?,
                )
            }
        };
        Ok(Self {
            kid,
            algorithm,
            public,
        })
    }

    /// The key identifier (`kid`).
    #[must_use]
    pub fn kid(&self) -> &str {
        &self.kid
    }

    /// The algorithm this key verifies.
    #[must_use]
    pub const fn algorithm(&self) -> SignatureAlgorithm {
        self.algorithm
    }

    /// The public key as a JWK.
    #[must_use]
    pub fn jwk(&self) -> Value {
        match &self.public {
            PublicKeyInner::EdDsa(key) => json!({
                "kty": "OKP",
                "crv": "Ed25519",
                "x": b64(key.as_bytes()),
                "kid": self.kid,
                "use": "sig",
                "alg": self.algorithm.as_str(),
            }),
        }
    }

    fn verify_bytes(&self, input: &[u8], signature: &[u8]) -> Result<(), String> {
        match &self.public {
            PublicKeyInner::EdDsa(key) => {
                let sig = Signature::from_slice(signature).map_err(|_| "bad signature")?;
                key.verify(input, &sig)
                    .map_err(|_| "the signature does not verify".to_string())
            }
        }
    }
}

/// A JWK Set publishing one or more verification keys (for example, an active key and a retiring key during rotation).
#[must_use]
pub fn jwks(keys: &[VerifyingKeyMaterial]) -> Value {
    json!({
        "keys": keys.iter().map(VerifyingKeyMaterial::jwk).collect::<Vec<_>>(),
    })
}

/// Sign `payload` as a compact JWS (`vc+jwt`) using `key`'s algorithm and `kid`.
#[must_use]
pub fn sign_with(key: &SigningKeyMaterial, payload: &Value) -> String {
    let header = json!({
        "alg": key.algorithm().as_str(),
        "kid": key.kid(),
        "typ": "vc+jwt",
        "cty": "vc",
    });
    let input = format!(
        "{}.{}",
        b64(header.to_string().as_bytes()),
        b64(payload.to_string().as_bytes())
    );
    let signature = key.sign_bytes(input.as_bytes());
    format!("{input}.{}", b64(&signature))
}

/// Verify a compact JWS against `keys`, accepting only algorithms listed in `allowed` by the verifier.
///
/// The token's `kid` selects the key from `keys`, and the key's algorithm must match the header's `alg`.
///
/// # Errors
/// When the token is malformed, its algorithm is unknown or not in `allowed`, its `kid` is missing or unknown,
/// its key algorithm disagrees with the header, or the signature does not verify.
pub fn verify_with(
    keys: &[VerifyingKeyMaterial],
    allowed: &[SignatureAlgorithm],
    token: &str,
) -> Result<Value, String> {
    let mut parts = token.split('.');
    let (Some(h), Some(p), Some(s), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err("a compact JWS has three parts".to_string());
    };
    let header: Value = serde_json::from_slice(&unb64(h)?).map_err(|_| "bad header")?;
    let alg_name = header
        .get("alg")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing signature algorithm".to_string())?;
    let alg = SignatureAlgorithm::parse(alg_name)?;
    if !allowed.contains(&alg) {
        return Err("signature algorithm is not allowed".to_string());
    }
    let kid = header
        .get("kid")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing key id".to_string())?;
    let key = keys
        .iter()
        .find(|k| k.kid() == kid)
        .ok_or_else(|| "unknown key id".to_string())?;
    if key.algorithm() != alg {
        return Err("key algorithm does not match token header".to_string());
    }
    let sig_bytes = unb64(s)?;
    key.verify_bytes(format!("{h}.{p}").as_bytes(), &sig_bytes)?;
    serde_json::from_slice(&unb64(p)?).map_err(|_| "bad payload".to_string())
}

/// The Open Badges 3.0 context this module builds to.
pub const OB_CONTEXT: &str = "https://purl.imsglobal.org/spec/ob/v3p0/context-3.0.3.json";
/// The Verifiable Credentials Data Model 2.0 context.
pub const VC_CONTEXT: &str = "https://www.w3.org/ns/credentials/v2";
/// The size of a status list in bits, the minimum the specification asks for.
pub const STATUS_BITS: usize = 131_072;

/// Base64url without padding.
#[must_use]
pub fn b64(data: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(data)
}

fn unb64(text: &str) -> Result<Vec<u8>, String> {
    URL_SAFE_NO_PAD
        .decode(text.trim())
        .map_err(|_| "not base64url".to_string())
}

/// CRC-32 (IEEE, as RFC 1952 uses).
#[must_use]
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0_i32..8_i32 {
            crc = if crc & 1 == 1 {
                (crc >> 1_i32) ^ 0xEDB8_8320
            } else {
                crc >> 1_i32
            };
        }
    }
    !crc
}

/// Wrap `data` in a gzip member made of stored blocks.
#[must_use]
pub fn gzip_stored(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff];
    let mut chunks = data.chunks(65_535).peekable();
    if data.is_empty() {
        out.extend_from_slice(&[1, 0, 0, 0xff, 0xff]);
    }
    while let Some(chunk) = chunks.next() {
        out.push(u8::from(chunks.peek().is_none()));
        // `chunks(65_535)` makes every chunk fit a `u16`, so this is always `Some`.
        let Ok(len) = u16::try_from(chunk.len()) else {
            continue;
        };
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(chunk);
    }
    out.extend_from_slice(&crc32(data).to_le_bytes());
    out.extend_from_slice(
        &u32::try_from(data.len() % (1 << 32_i32))
            .unwrap_or(0)
            .to_le_bytes(),
    );
    out
}

/// Read back a gzip member made of stored blocks (what [`gzip_stored`] writes), checking its CRC and length.
///
/// # Errors
/// When the bytes are not such a member.
pub fn gunzip_stored(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.len() < 18 || !bytes.starts_with(&[0x1f, 0x8b, 8, 0]) {
        return Err("not a gzip member".to_string());
    }
    let mut at = 10;
    let mut out = Vec::new();
    // The byte `offset` on from `at`, or "truncated" when there is none (or the position does not fit).
    let byte = |at: usize, offset: usize| -> Result<u8, &'static str> {
        at.checked_add(offset)
            .and_then(|i| bytes.get(i))
            .copied()
            .ok_or("truncated")
    };
    loop {
        let header = byte(at, 0)?;
        if header & 0b110 != 0 {
            return Err("only stored blocks are read here".to_string());
        }
        let len = usize::from(u16::from_le_bytes([byte(at, 1)?, byte(at, 2)?]));
        let complement = u16::from_le_bytes([byte(at, 3)?, byte(at, 4)?]);
        // `len` came from a `u16` above, so it converts back.
        let checked = u16::try_from(len)
            .map_err(|_| "stored block length check does not match".to_string())?;
        if complement != !checked {
            return Err("stored block length check does not match".to_string());
        }
        let start = at.checked_add(5).ok_or("truncated")?;
        let end = start.checked_add(len).ok_or("truncated")?;
        let body = bytes.get(start..end).ok_or("truncated")?;
        out.extend_from_slice(body);
        at = end;
        if header & 1 == 1 {
            break;
        }
    }
    let tail: [u8; 8] = at
        .checked_add(8)
        .and_then(|end| bytes.get(at..end))
        .and_then(|t| t.try_into().ok())
        .ok_or("truncated")?;
    let [c0, c1, c2, c3, s0, s1, s2, s3] = tail;
    let crc = u32::from_le_bytes([c0, c1, c2, c3]);
    if crc != crc32(&out) {
        return Err("the checksum does not match".to_string());
    }
    let size = u32::from_le_bytes([s0, s1, s2, s3]);
    let length = u64::try_from(out.len())
        .map_err(|_| "the uncompressed length does not match".to_string())?;
    if u64::from(size) != length.rem_euclid(1_u64 << 32_i32) {
        return Err("the uncompressed length does not match".to_string());
    }
    Ok(out)
}

/// The encoded list for these revoked positions (multibase `u` + base64url of the gzip of the bitstring).
///
/// # Errors
/// When a position is outside the list.
pub fn encoded_list(revoked: &[usize]) -> Result<String, String> {
    let mut bits = vec![0_u8; STATUS_BITS.div_euclid(8)];
    for &i in revoked {
        let Some(byte) = bits.get_mut(i.div_euclid(8)) else {
            return Err(format!("position {i} is outside the list of {STATUS_BITS}"));
        };
        *byte |= 0x80 >> (i % 8);
    }
    Ok(format!("u{}", b64(&gzip_stored(&bits))))
}

/// Whether `index` is set in an encoded list written by [`encoded_list`].
///
/// # Errors
/// When the list is malformed, or the index is outside it.
pub fn is_revoked(encoded: &str, index: usize) -> Result<bool, String> {
    let body = encoded
        .strip_prefix('u')
        .ok_or("a multibase base64url list starts with u")?;
    let bits = gunzip_stored(&unb64(body)?)?;
    let byte = bits
        .get(index.div_euclid(8))
        .ok_or("the index is outside the list")?;
    Ok(byte & (0x80 >> (index % 8)) != 0)
}

/// SHA-256 of a text, lower-case hex: what an issuance record keeps to show which credential it was, without the credential.
#[must_use]
pub fn sha256_hex(text: &str) -> String {
    sha2::Sha256::digest(text.as_bytes())
        .iter()
        .flat_map(|b| [b >> 4_i32, b & 15])
        .filter_map(|nibble| char::from_digit(u32::from(nibble), 16))
        .collect()
}

/// The signing key from its text form: 32 bytes, base64url.
///
/// # Errors
/// When the text is not 32 bytes of base64url.
pub fn parse_seed(text: &str) -> Result<[u8; 32], String> {
    unb64(text)?
        .try_into()
        .map_err(|_| "the signing key must be 32 bytes, base64url".to_string())
}

/// The public key as a JWK (RFC 8037), with its `kid`.
#[must_use]
pub fn jwk(seed: &[u8; 32], kid: &str) -> Value {
    let key = SigningKey::from_bytes(seed).verifying_key();
    json!({ "kty": "OKP", "crv": "Ed25519", "x": b64(key.as_bytes()), "kid": kid, "use": "sig", "alg": "EdDSA" })
}

/// Sign `payload` as a compact JWS (`vc+jwt`, `EdDSA`).
#[must_use]
pub fn sign(seed: &[u8; 32], kid: &str, payload: &Value) -> String {
    let header = json!({ "alg": "EdDSA", "kid": kid, "typ": "vc+jwt", "cty": "vc" });
    let input = format!(
        "{}.{}",
        b64(header.to_string().as_bytes()),
        b64(payload.to_string().as_bytes())
    );
    let signature = SigningKey::from_bytes(seed).sign(input.as_bytes());
    format!("{input}.{}", b64(&signature.to_bytes()))
}

/// Check a compact JWS against a public key and return its payload.
///
/// # Errors
/// When it is malformed, not `EdDSA`, or the signature does not verify.
pub fn verify(public: &[u8; 32], token: &str) -> Result<Value, String> {
    let mut parts = token.split('.');
    let (Some(h), Some(p), Some(s), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err("a compact JWS has three parts".to_string());
    };
    let header: Value = serde_json::from_slice(&unb64(h)?).map_err(|_| "bad header")?;
    if header.get("alg") != Some(&json!("EdDSA")) {
        return Err("only EdDSA is accepted".to_string());
    }
    let key = VerifyingKey::from_bytes(public).map_err(|_| "bad public key")?;
    let sig = Signature::from_slice(&unb64(s)?).map_err(|_| "bad signature")?;
    key.verify(format!("{h}.{p}").as_bytes(), &sig)
        .map_err(|_| "the signature does not verify".to_string())?;
    serde_json::from_slice(&unb64(p)?).map_err(|_| "bad payload".to_string())
}

/// What an issued badge says.
#[derive(Debug, Clone)]
pub struct Badge<'a> {
    /// The issuer's URL (also its profile id).
    pub issuer_id: &'a str,
    /// The issuer's name.
    pub issuer_name: &'a str,
    /// The issuance's id.
    pub issuance: Uuid,
    /// What was achieved.
    pub name: &'a str,
    /// A sentence on what the achievement is.
    pub description: &'a str,
    /// How it was earned.
    pub criteria: &'a str,
    /// When it takes effect, `YYYY-MM-DDTHH:MM:SSZ`.
    pub valid_from: &'a str,
    /// Where the revocation list is.
    pub status_list_url: &'a str,
    /// The position in it.
    pub status_index: usize,
    /// The skill's references in other frameworks (ESCO, SFIA), when it has any. None are guessed.
    pub alignments: &'a [Alignment<'a>],
}

/// A reference to a skill in another framework.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alignment<'a> {
    /// The framework as people name it (`ESCO`, `SFIA`).
    pub framework: &'a str,
    /// Its identifier: a URI for ESCO, a code for SFIA.
    pub code: &'a str,
    /// Its label.
    pub label: &'a str,
}

/// The framework's name as it is shown: the slugs WPM stores for the two it knows, else the slug itself.
#[must_use]
pub fn framework_name(slug: &str) -> String {
    match slug {
        "esco" => "ESCO".to_string(),
        "sfia" => "SFIA".to_string(),
        other => other.to_string(),
    }
}

/// The Open Badges 3.0 credential. It carries no name, number, email or id of the worker.
#[must_use]
pub fn badge(b: &Badge<'_>) -> Value {
    let mut achievement = Map::new();
    achievement.insert("id".to_string(), json!(format!("urn:uuid:{}", b.issuance)));
    achievement.insert("type".to_string(), json!(["Achievement"]));
    achievement.insert("achievementType".to_string(), json!("Course"));
    achievement.insert("name".to_string(), json!(b.name));
    achievement.insert("description".to_string(), json!(b.description));
    achievement.insert("criteria".to_string(), json!({ "narrative": b.criteria }));
    if !b.alignments.is_empty() {
        achievement.insert(
            "alignment".to_string(),
            Value::Array(
                b.alignments
                    .iter()
                    .map(|a| {
                        let mut one = Map::new();
                        one.insert("type".to_string(), json!(["Alignment"]));
                        one.insert("targetName".to_string(), json!(a.label));
                        one.insert("targetFramework".to_string(), json!(a.framework));
                        one.insert("targetCode".to_string(), json!(a.code));
                        // An ESCO reference is a URI; Open Badges has a place for a target that is a link.
                        if a.code.starts_with("http://") || a.code.starts_with("https://") {
                            one.insert("targetUrl".to_string(), json!(a.code));
                        }
                        Value::Object(one)
                    })
                    .collect(),
            ),
        );
    }
    json!({
        "@context": [VC_CONTEXT, OB_CONTEXT],
        "id": format!("urn:uuid:{}", b.issuance),
        "type": ["VerifiableCredential", "OpenBadgeCredential"],
        "name": b.name,
        "issuer": { "id": b.issuer_id, "type": ["Profile"], "name": b.issuer_name },
        "validFrom": b.valid_from,
        "credentialSubject": { "type": ["AchievementSubject"], "achievement": Value::Object(achievement) },
        "credentialStatus": {
            "id": format!("{}#{}", b.status_list_url, b.status_index),
            "type": "BitstringStatusListEntry",
            "statusPurpose": "revocation",
            "statusListIndex": b.status_index.to_string(),
            "statusListCredential": b.status_list_url,
        },
    })
}

/// The status list credential.
#[must_use]
pub fn status_list(issuer_id: &str, list_url: &str, valid_from: &str, encoded: &str) -> Value {
    json!({
        "@context": [VC_CONTEXT],
        "id": list_url,
        "type": ["VerifiableCredential", "BitstringStatusListCredential"],
        "issuer": issuer_id,
        "validFrom": valid_from,
        "credentialSubject": {
            "id": format!("{list_url}#list"),
            "type": "BitstringStatusList",
            "statusPurpose": "revocation",
            "encodedList": encoded,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEED: &str = "nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A";

    fn sample<'a>() -> Badge<'a> {
        Badge {
            issuer_id: "https://hr.example.org/",
            issuer_name: "Example Employer",
            issuance: Uuid::nil(),
            name: "Safeguarding refresher",
            description: "A CPD activity.",
            criteria: "Completed and verified.",
            valid_from: "2026-10-25T09:00:00Z",
            status_list_url: "https://hr.example.org/api/credentials/status-list",
            status_index: 7,
            alignments: &[Alignment {
                framework: "ESCO",
                code: "http://data.europa.eu/esco/skill/abc",
                label: "safeguarding",
            }],
        }
    }

    /// RFC 8037 appendix A.4: the example Ed25519 key signs the example input to the published signature.
    #[test]
    fn ed25519_matches_the_rfc_8037_example() {
        let seed = parse_seed(SEED).unwrap();
        let key = SigningKey::from_bytes(&seed);
        assert_eq!(
            b64(key.verifying_key().as_bytes()),
            "11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo"
        );
        let input = "eyJhbGciOiJFZERTQSJ9.RXhhbXBsZSBvZiBFZDI1NTE5IHNpZ25pbmc";
        assert_eq!(
            b64(&key.sign(input.as_bytes()).to_bytes()),
            "hgyY0il_MGCjP0JzlnLWG1PPOt7-09PGcvMg3AIbQR6dWbhijcNR4ki4iylGjg5BhVsPt9g7sVvpAr_MuM0KAg"
        );
    }

    #[test]
    fn sha256_matches_the_fips_180_example() {
        assert_eq!(
            sha256_hex("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn crc32_matches_the_standard_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn gzip_of_stored_blocks_round_trips_and_has_the_gzip_magic() {
        for len in [0_usize, 1, 100, 65_535, 65_536, 131_072 / 8] {
            let data: Vec<u8> = (0..len).map(|i| u8::try_from(i % 251).unwrap()).collect();
            let z = gzip_stored(&data);
            assert_eq!(&z[..3], &[0x1f, 0x8b, 8]);
            assert_eq!(gunzip_stored(&z).unwrap(), data, "{len}");
        }
        let mut z = gzip_stored(b"abc");
        let last = z.len() - 9;
        z[last] ^= 1;
        assert!(
            gunzip_stored(&z).is_err(),
            "a changed byte fails the checksum"
        );
        assert_eq!(
            gunzip_stored(&[0; 17]),
            Err("not a gzip member".to_string())
        );
        let mut short_with_magic = vec![0; 17];
        short_with_magic[..4].copy_from_slice(&[0x1f, 0x8b, 8, 0]);
        assert_eq!(
            gunzip_stored(&short_with_magic),
            Err("not a gzip member".to_string())
        );
        let mut minimum_with_magic = vec![0; 18];
        minimum_with_magic[..4].copy_from_slice(&[0x1f, 0x8b, 8, 0]);
        assert_eq!(
            gunzip_stored(&minimum_with_magic),
            Err("stored block length check does not match".to_string())
        );
        let mut wrong_magic = gzip_stored(b"abc");
        wrong_magic[0] = 0;
        assert_eq!(
            gunzip_stored(&wrong_magic),
            Err("not a gzip member".to_string())
        );
    }

    #[test]
    fn the_list_is_131072_bits_leftmost_first_and_marks_only_what_was_revoked() {
        let encoded = encoded_list(&[0, 7, 8, 131_071]).unwrap();
        assert!(encoded.starts_with('u'));
        let bits = gunzip_stored(&unb64(&encoded[1..]).unwrap()).unwrap();
        assert_eq!(bits.len(), 16_384);
        assert_eq!(bits[0], 0b1000_0001, "positions 0 and 7");
        assert_eq!(bits[1], 0b1000_0000, "position 8");
        assert_eq!(bits[16_383], 0b0000_0001, "the last position");
        for (i, want) in [
            (0, true),
            (1, false),
            (7, true),
            (8, true),
            (9, false),
            (131_071, true),
            (131_070, false),
        ] {
            assert_eq!(is_revoked(&encoded, i).unwrap(), want, "{i}");
        }
        assert!(encoded_list(&[131_072]).is_err());
        assert!(is_revoked(&encoded, 131_072).is_err());
    }

    #[test]
    fn a_signed_credential_verifies_and_a_changed_one_does_not() {
        let seed = parse_seed(SEED).unwrap();
        let public = *SigningKey::from_bytes(&seed).verifying_key().as_bytes();
        let token = sign(&seed, "https://hr.example.org/#key-1", &badge(&sample()));
        let payload = verify(&public, &token).unwrap();
        assert_eq!(payload["type"][1], "OpenBadgeCredential");
        let mut parts: Vec<String> = token.split('.').map(str::to_string).collect();
        parts[1] = b64(json!({ "tampered": true }).to_string().as_bytes());
        assert!(verify(&public, &parts.join(".")).is_err());
        assert!(verify(&[7; 32], &token).is_err(), "another key");
        assert!(verify(&public, "a.b").is_err());
    }

    #[test]
    fn a_token_that_names_another_algorithm_is_refused_even_with_a_good_signature() {
        let seed = parse_seed(SEED).unwrap();
        let public = *SigningKey::from_bytes(&seed).verifying_key().as_bytes();
        let input = format!(
            "{}.{}",
            b64(json!({ "alg": "none" }).to_string().as_bytes()),
            b64(b"{}")
        );
        let signature = SigningKey::from_bytes(&seed).sign(input.as_bytes());
        let token = format!("{input}.{}", b64(&signature.to_bytes()));
        assert_eq!(
            verify(&public, &token),
            Err("only EdDSA is accepted".to_string())
        );
    }

    #[test]
    fn the_header_says_what_it_is() {
        let seed = parse_seed(SEED).unwrap();
        let token = sign(&seed, "k#1", &json!({}));
        let header: Value =
            serde_json::from_slice(&unb64(token.split('.').next().unwrap()).unwrap()).unwrap();
        assert_eq!(
            header,
            json!({ "alg": "EdDSA", "kid": "k#1", "typ": "vc+jwt", "cty": "vc" })
        );
    }

    #[test]
    fn the_badge_follows_the_pinned_shape_and_names_no_person() {
        let v = badge(&sample());
        assert_eq!(v["@context"], json!([VC_CONTEXT, OB_CONTEXT]));
        assert_eq!(
            v["type"],
            json!(["VerifiableCredential", "OpenBadgeCredential"])
        );
        assert_eq!(
            v["credentialSubject"]["type"],
            json!(["AchievementSubject"])
        );
        assert_eq!(
            v["credentialSubject"]["achievement"]["alignment"][0]["targetFramework"],
            "ESCO"
        );
        assert_eq!(v["credentialStatus"]["type"], "BitstringStatusListEntry");
        assert_eq!(v["credentialStatus"]["statusListIndex"], "7");
        assert_eq!(v["credentialStatus"]["statusPurpose"], "revocation");
        assert!(
            v["credentialSubject"].get("id").is_none(),
            "no subject identifier"
        );
        assert!(v["credentialSubject"].get("identifier").is_none());
        assert_eq!(
            v["credentialSubject"]["achievement"]["alignment"][0]["targetUrl"],
            "http://data.europa.eu/esco/skill/abc"
        );
        let mut plain = sample();
        plain.alignments = &[];
        assert!(
            badge(&plain)["credentialSubject"]["achievement"]
                .get("alignment")
                .is_none(),
            "none is not guessed"
        );
        let sfia = [Alignment {
            framework: "SFIA",
            code: "PROG",
            label: "Programming",
        }];
        plain.alignments = &sfia;
        let a = &badge(&plain)["credentialSubject"]["achievement"]["alignment"][0];
        assert_eq!(
            (a["targetFramework"].as_str(), a["targetCode"].as_str()),
            (Some("SFIA"), Some("PROG"))
        );
        assert!(a.get("targetUrl").is_none(), "a code is not a link");
        assert_eq!(
            (
                framework_name("esco"),
                framework_name("sfia"),
                framework_name("x")
            ),
            ("ESCO".to_string(), "SFIA".to_string(), "x".to_string())
        );
    }

    #[test]
    fn the_status_list_credential_has_the_required_properties() {
        let v = status_list(
            "https://hr.example.org/",
            "https://hr.example.org/l",
            "2026-10-25T09:00:00Z",
            "uAAA",
        );
        assert_eq!(
            v["type"],
            json!(["VerifiableCredential", "BitstringStatusListCredential"])
        );
        assert_eq!(v["credentialSubject"]["type"], "BitstringStatusList");
        assert_eq!(v["credentialSubject"]["statusPurpose"], "revocation");
        assert_eq!(v["credentialSubject"]["encodedList"], "uAAA");
    }

    #[test]
    fn a_signing_key_must_be_32_bytes_of_base64url() {
        assert!(parse_seed(SEED).is_ok());
        assert!(parse_seed("AAAA").is_err());
        assert!(parse_seed("not base64!").is_err());
    }

    #[test]
    fn the_jwk_is_the_public_half_only() {
        let seed = parse_seed(SEED).unwrap();
        let key = jwk(&seed, "k");
        assert_eq!(key["x"], "11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo");
        assert!(key.get("d").is_none(), "the private half never leaves");
    }

    #[test]
    fn gunzip_stored_rejects_non_stored_blocks_and_wrong_length_trailer() {
        let mut non_stored = gzip_stored(b"abc");
        // Set deflate block type bits (bits 1..=2) to fixed Huffman (0b010) instead of stored (0b000).
        non_stored[10] |= 0b010;
        assert_eq!(
            gunzip_stored(&non_stored).unwrap_err(),
            "only stored blocks are read here"
        );

        let mut wrong_len = gzip_stored(b"abc");
        let last = wrong_len.len() - 1;
        wrong_len[last] ^= 1;
        assert_eq!(
            gunzip_stored(&wrong_len).unwrap_err(),
            "the uncompressed length does not match"
        );

        // Truncated gzip blocks at each stage (header, length, complement, body, tail).
        let valid = gzip_stored(b"hello");
        assert!(gunzip_stored(&valid[..11]).is_err());
        assert!(gunzip_stored(&valid[..12]).is_err());
        assert!(gunzip_stored(&valid[..14]).is_err());
        assert!(gunzip_stored(&valid[..16]).is_err());
        assert!(gunzip_stored(&valid[..valid.len() - 4]).is_err());
        assert!(is_revoked("no-prefix", 0).is_err());
        assert!(is_revoked("u!!!", 0).is_err());

        // JWS verification malformed base64 header, signature, and non-JSON payload.
        let seed = parse_seed(SEED).unwrap();
        let pub_bytes = SigningKey::from_bytes(&seed).verifying_key().to_bytes();
        assert!(verify(&pub_bytes, "!!!.e30.e30").is_err());
        let h = b64(br#"{"alg":"EdDSA"}"#);
        let p = b64(b"not-json");
        assert!(verify(&pub_bytes, &format!("{h}.{p}.!!!")).is_err());
        let bad_sig = SigningKey::from_bytes(&seed).sign(format!("{h}.{p}").as_bytes());
        assert!(verify(&pub_bytes, &format!("{h}.{p}.{}", b64(&bad_sig.to_bytes()))).is_err());
    }

    #[test]
    fn signature_agility_supports_two_key_rotation_and_verifier_allow_list() {
        let seed_old = SEED;
        let seed_new = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
        let old_key = SigningKeyMaterial::from_base64url(
            SignatureAlgorithm::EdDsa,
            "https://hr.example.org/#key-1",
            seed_old,
        )
        .unwrap();
        let new_key = SigningKeyMaterial::from_base64url(
            SignatureAlgorithm::EdDsa,
            "https://hr.example.org/#key-2",
            seed_new,
        )
        .unwrap();

        // Debug redacts key material.
        let dbg = format!("{new_key:?}");
        assert!(dbg.contains("<redacted>"));
        assert!(!dbg.contains(seed_new));

        let published = vec![new_key.public_key(), old_key.public_key()];
        let set = jwks(&published);
        let keys_arr = set["keys"].as_array().unwrap();
        assert_eq!(keys_arr.len(), 2);
        for entry in keys_arr {
            assert!(entry.get("d").is_none());
            assert_eq!(entry["alg"], "EdDSA");
        }

        // Credentials signed by either active or retiring key verify cleanly.
        let tok_old = sign_with(&old_key, &badge(&sample()));
        let tok_new = sign_with(&new_key, &badge(&sample()));
        assert_eq!(
            verify_with(&published, SignatureAlgorithm::ALL, &tok_old).unwrap()["type"][1],
            "OpenBadgeCredential"
        );
        assert_eq!(
            verify_with(&published, SignatureAlgorithm::ALL, &tok_new).unwrap()["type"][1],
            "OpenBadgeCredential"
        );

        // Once the retiring key is dropped, old tokens fail with unknown key id.
        let active_only = vec![new_key.public_key()];
        assert_eq!(
            verify_with(&active_only, SignatureAlgorithm::ALL, &tok_old),
            Err("unknown key id".to_string())
        );

        // Empty verifier allow-list refuses valid tokens.
        assert_eq!(
            verify_with(&published, &[], &tok_new),
            Err("signature algorithm is not allowed".to_string())
        );

        // Unknown algorithms, including "none" and unimplemented ML-DSA, are refused.
        assert!(SignatureAlgorithm::parse("none").is_err());
        assert!(SignatureAlgorithm::parse("ML-DSA-65").is_err());
        assert_eq!(
            SignatureAlgorithm::parse("EdDSA"),
            Ok(SignatureAlgorithm::EdDsa)
        );

        // Blank key id or bad public/private key material is refused.
        assert!(
            SigningKeyMaterial::from_base64url(SignatureAlgorithm::EdDsa, "  ", seed_old).is_err()
        );
        assert!(
            VerifyingKeyMaterial::from_base64url(SignatureAlgorithm::EdDsa, "k", "AAAA").is_err()
        );
        let pub_b64 = b64(SigningKey::from_bytes(&parse_seed(seed_old).unwrap())
            .verifying_key()
            .as_bytes());
        let parsed_pub =
            VerifyingKeyMaterial::from_base64url(SignatureAlgorithm::EdDsa, "k-pub", &pub_b64)
                .unwrap();
        assert_eq!(parsed_pub.kid(), "k-pub");
        assert_eq!(parsed_pub.algorithm(), SignatureAlgorithm::EdDsa);
        assert_eq!(new_key.jwk()["kid"], "https://hr.example.org/#key-2");
    }

    #[test]
    fn verify_with_refuses_missing_kid_missing_alg_and_bad_signature() {
        let key = SigningKeyMaterial::from_base64url(
            SignatureAlgorithm::EdDsa,
            "https://hr.example.org/#key-1",
            SEED,
        )
        .unwrap();
        let pub_keys = vec![key.public_key()];

        // Missing kid
        let no_kid = sign(&parse_seed(SEED).unwrap(), "other", &json!({}));
        assert_eq!(
            verify_with(&pub_keys, SignatureAlgorithm::ALL, &no_kid),
            Err("unknown key id".to_string())
        );

        let h_no_kid = b64(json!({ "alg": "EdDSA" }).to_string().as_bytes());
        let p = b64(b"{}");
        let sig = b64(&SigningKey::from_bytes(&parse_seed(SEED).unwrap())
            .sign(format!("{h_no_kid}.{p}").as_bytes())
            .to_bytes());
        assert_eq!(
            verify_with(
                &pub_keys,
                SignatureAlgorithm::ALL,
                &format!("{h_no_kid}.{p}.{sig}")
            ),
            Err("missing key id".to_string())
        );

        // Missing alg
        let h_no_alg = b64(json!({ "kid": "https://hr.example.org/#key-1" })
            .to_string()
            .as_bytes());
        assert_eq!(
            verify_with(
                &pub_keys,
                SignatureAlgorithm::ALL,
                &format!("{h_no_alg}.{p}.{sig}")
            ),
            Err("missing signature algorithm".to_string())
        );

        // Wrong signature length or wrong key
        assert!(verify_with(&pub_keys, SignatureAlgorithm::ALL, "a.b").is_err());
        let h_ok = b64(
            json!({ "alg": "EdDSA", "kid": "https://hr.example.org/#key-1" })
                .to_string()
                .as_bytes(),
        );
        assert_eq!(
            verify_with(
                &pub_keys,
                SignatureAlgorithm::ALL,
                &format!("{h_ok}.{p}.AAAA")
            ),
            Err("bad signature".to_string())
        );
        let bad_sig = b64(&[0_u8; 64]);
        assert_eq!(
            verify_with(
                &pub_keys,
                SignatureAlgorithm::ALL,
                &format!("{h_ok}.{p}.{bad_sig}")
            ),
            Err("the signature does not verify".to_string())
        );
    }
}

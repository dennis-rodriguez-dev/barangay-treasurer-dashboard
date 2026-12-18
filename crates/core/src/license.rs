//! Development licenses: the text format, the Ed25519 check and the license
//! built into the app (M1-07, decision 0007).
//!
//! This is **development licensing only**. A license here can only be a
//! development license, checked against a development public key; a license
//! that says it is commercial is refused. Commercial licensing (production
//! keys, activation codes, PC fingerprint, PSGC binding, installing a license,
//! the read-only fallback) is Milestone 9 and replaces the built-in
//! development key and license before any release.
//!
//! # Format (version 1)
//!
//! ```text
//! BTD-LICENSE 1
//! kind=development
//! edition=standard
//! licensee=Development build (not for real barangay data)
//! issued=2026-12-18
//! expires=2027-12-31            (optional)
//! signature=<128 lowercase hex characters>
//! ```
//!
//! The lines are in this fixed order, with no other lines. The signature is
//! Ed25519 over every line before it, each ended by `\n` (a `\r` before the
//! `\n` is ignored, so a Windows checkout cannot break it).

use std::fmt;

use chrono::NaiveDate;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use zeroize::Zeroizing;

use crate::dates::{format_iso_date, parse_iso_date};
use crate::error::{CoreError, CoreResult};
use crate::features::{Edition, Entitlements};

/// The first line of every version 1 license.
pub const FORMAT_HEADER: &str = "BTD-LICENSE 1";

/// Most characters in the licensee name.
pub const MAX_LICENSEE_CHARS: usize = 100;

/// The development public key built into this version of the app (hex).
/// Its private key is not in the repository. Milestone 9 replaces it.
pub const DEVELOPMENT_PUBLIC_KEY_HEX: &str =
    "996d1cef7eb99f4ffe96145b0789c178898ae4ad493b56d332b7b8910dbdbdf1";

/// The development license built into this version of the app, signed with
/// the development key above.
pub const BUILT_IN_DEVELOPMENT_LICENSE: &str =
    include_str!("../dev-license/standard-development.license");

/// The kind of license. Only development licenses exist before Milestone 9.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LicenseKind {
    /// Signed with a development key, for building and testing the app.
    /// Never a commercial license, and never sold or issued to a barangay.
    Development,
}

impl LicenseKind {
    /// The value of the `kind` line.
    pub const fn key(self) -> &'static str {
        match self {
            LicenseKind::Development => "development",
        }
    }
}

/// A license whose signature and contents have been checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct License {
    /// Always [`LicenseKind::Development`] in this version.
    pub kind: LicenseKind,
    /// The edition, which decides the features.
    pub edition: Edition,
    /// Who the license is for.
    pub licensee: String,
    /// The day it was issued.
    pub issued: NaiveDate,
    /// The last day it is valid, if it expires.
    pub expires: Option<NaiveDate>,
}

impl License {
    /// The features this license grants, with optional features off.
    pub fn entitlements(&self) -> Entitlements {
        Entitlements::for_edition(self.edition)
    }

    /// `true` for a commercial license. Always `false` before Milestone 9:
    /// a development license is never treated as a commercial one.
    pub const fn is_commercial(&self) -> bool {
        match self.kind {
            LicenseKind::Development => false,
        }
    }
}

/// A development public key: the only kind of key licenses are checked
/// against before Milestone 9.
#[derive(Clone, PartialEq, Eq)]
pub struct DevelopmentPublicKey(VerifyingKey);

impl DevelopmentPublicKey {
    /// The key built into this version of the app.
    pub fn built_in() -> CoreResult<Self> {
        Self::from_hex(DEVELOPMENT_PUBLIC_KEY_HEX)
    }

    /// A key from 64 hex characters.
    pub fn from_hex(text: &str) -> CoreResult<Self> {
        let bytes = decode_hex::<32>(text.trim()).ok_or(CoreError::LicenseInvalid {
            reason: "the public key is not valid",
        })?;
        VerifyingKey::from_bytes(&bytes)
            .map(Self)
            .map_err(|_| CoreError::LicenseInvalid {
                reason: "the public key is not valid",
            })
    }

    /// The key as 64 lowercase hex characters.
    pub fn to_hex(&self) -> String {
        encode_hex(self.0.as_bytes())
    }
}

impl fmt::Debug for DevelopmentPublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DevelopmentPublicKey({})", self.to_hex())
    }
}

/// A development signing key, for the development issuer and tests. Kept in
/// memory only and wiped when dropped. Never written into the repository.
pub struct DevelopmentSigningKey(SigningKey);

impl DevelopmentSigningKey {
    /// A new random key.
    pub fn generate() -> CoreResult<Self> {
        let mut secret = Zeroizing::new([0u8; 32]);
        getrandom::fill(secret.as_mut()).map_err(|_| CoreError::RandomUnavailable)?;
        Ok(Self(SigningKey::from_bytes(&secret)))
    }

    /// A key from its 64 hex character secret.
    pub fn from_secret_hex(text: &str) -> CoreResult<Self> {
        let secret = Zeroizing::new(decode_hex::<32>(text.trim()).ok_or(
            CoreError::LicenseInvalid {
                reason: "the signing key is not valid",
            },
        )?);
        Ok(Self(SigningKey::from_bytes(&secret)))
    }

    /// The secret as 64 hex characters, to save outside the repository.
    pub fn secret_hex(&self) -> Zeroizing<String> {
        let secret = Zeroizing::new(self.0.to_bytes());
        Zeroizing::new(encode_hex(secret.as_ref()))
    }

    /// The matching public key.
    pub fn public_key(&self) -> DevelopmentPublicKey {
        DevelopmentPublicKey(self.0.verifying_key())
    }

    /// Signs a development license and returns its text.
    pub fn sign(&self, draft: &LicenseDraft<'_>) -> CoreResult<String> {
        check_licensee(draft.licensee)?;
        let mut lines = vec![
            FORMAT_HEADER.to_owned(),
            format!("kind={}", LicenseKind::Development.key()),
            format!("edition={}", draft.edition.key()),
            format!("licensee={}", draft.licensee),
            format!("issued={}", format_iso_date(draft.issued)),
        ];
        if let Some(expires) = draft.expires {
            lines.push(format!("expires={}", format_iso_date(expires)));
        }
        Ok(self.sign_lines(&lines))
    }

    /// Signs any lines as a license, valid or not. For tests of the check.
    #[doc(hidden)]
    pub fn sign_lines(&self, lines: &[String]) -> String {
        let message = signed_message(lines.iter().map(String::as_str));
        let signature = self.0.sign(message.as_bytes());
        format!("{message}signature={}\n", encode_hex(&signature.to_bytes()))
    }
}

impl fmt::Debug for DevelopmentSigningKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DevelopmentSigningKey([redacted])")
    }
}

/// What to put in a new development license.
#[derive(Debug, Clone, Copy)]
pub struct LicenseDraft<'a> {
    /// The edition.
    pub edition: Edition,
    /// Who it is for.
    pub licensee: &'a str,
    /// The issue date.
    pub issued: NaiveDate,
    /// The last valid day, if any.
    pub expires: Option<NaiveDate>,
}

/// Checks a development license against `key` on `today` (Philippine date)
/// and returns what it grants.
pub fn verify(text: &str, key: &DevelopmentPublicKey, today: NaiveDate) -> CoreResult<License> {
    let invalid = |reason| CoreError::LicenseInvalid { reason };
    let lines: Vec<&str> = text
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect();
    let lines: &[&str] = match lines.split_last() {
        Some((&"", rest)) => rest,
        _ => &lines,
    };
    let Some((signature_line, signed)) = lines.split_last() else {
        return Err(invalid("it is empty"));
    };
    if signed.first() != Some(&FORMAT_HEADER) {
        return Err(invalid("it is not a version 1 license"));
    }
    let signature_hex = signature_line
        .strip_prefix("signature=")
        .ok_or(invalid("the signature is missing"))?;
    let signature = decode_hex::<64>(signature_hex).ok_or(invalid("the signature is missing"))?;
    let message = signed_message(signed.iter().copied());
    key.0
        .verify_strict(message.as_bytes(), &Signature::from_bytes(&signature))
        .map_err(|_| CoreError::LicenseSignatureInvalid)?;

    // Signed by the key: now read the fields, in their fixed order.
    let mut fields = signed[1..].iter().map(|line| line.split_once('='));
    let mut next = |name: &str| match fields.next() {
        Some(Some((key, value))) if key == name => Ok(Some(value)),
        None => Ok(None),
        _ => Err(invalid("its lines are not in the expected order")),
    };
    let kind = next("kind")?.ok_or(invalid("the kind is missing"))?;
    if kind != LicenseKind::Development.key() {
        return Err(CoreError::LicenseKindNotAccepted);
    }
    let edition = next("edition")?
        .and_then(Edition::from_key)
        .ok_or(invalid("the edition is unknown"))?;
    let licensee = next("licensee")?.ok_or(invalid("the licensee is missing"))?;
    check_licensee(licensee)?;
    let issued = next("issued")?.ok_or(invalid("the issue date is missing"))?;
    let issued = parse_iso_date(issued).map_err(|_| invalid("the issue date is not valid"))?;
    let expires = next("expires")?
        .map(parse_iso_date)
        .transpose()
        .map_err(|_| invalid("the expiry date is not valid"))?;
    if fields.next().is_some() {
        return Err(invalid("it has unexpected lines"));
    }
    if expires.is_some_and(|expires| today > expires) {
        return Err(CoreError::LicenseExpired);
    }
    Ok(License {
        kind: LicenseKind::Development,
        edition,
        licensee: licensee.to_owned(),
        issued,
        expires,
    })
}

/// Checks the development license built into this version of the app.
pub fn built_in_development_license(today: NaiveDate) -> CoreResult<License> {
    verify(
        BUILT_IN_DEVELOPMENT_LICENSE,
        &DevelopmentPublicKey::built_in()?,
        today,
    )
}

fn signed_message<'a>(lines: impl Iterator<Item = &'a str>) -> String {
    lines.fold(String::new(), |mut message, line| {
        message.push_str(line);
        message.push('\n');
        message
    })
}

fn check_licensee(licensee: &str) -> CoreResult<()> {
    let invalid = |reason| Err(CoreError::LicenseInvalid { reason });
    if licensee.is_empty() || licensee.trim() != licensee {
        return invalid("the licensee name is empty or has spaces at its ends");
    }
    if licensee.chars().count() > MAX_LICENSEE_CHARS {
        return invalid("the licensee name is too long");
    }
    if licensee.chars().any(char::is_control) {
        return invalid("the licensee name has a control character");
    }
    Ok(())
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut hex = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        hex.push(char::from(HEX[usize::from(byte >> 4)]));
        hex.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    hex
}

/// Exactly `N` bytes from `2 * N` lowercase hex characters.
fn decode_hex<const N: usize>(text: &str) -> Option<[u8; N]> {
    let digits = text.as_bytes();
    if digits.len() != N * 2 {
        return None;
    }
    let value = |digit: u8| match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        _ => None,
    };
    let mut bytes = [0u8; N];
    let (pairs, _) = digits.as_chunks::<2>();
    for (byte, [high, low]) in bytes.iter_mut().zip(pairs) {
        *byte = (value(*high)? << 4) | value(*low)?;
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::features::{Feature, VERSION_1_FEATURES};

    fn date(text: &str) -> NaiveDate {
        parse_iso_date(text).unwrap()
    }

    fn draft(expires: Option<&str>) -> LicenseDraft<'static> {
        LicenseDraft {
            edition: Edition::Standard,
            licensee: "Synthetic test barangay",
            issued: date("2026-12-18"),
            expires: expires.map(date),
        }
    }

    #[test]
    fn a_signed_license_verifies() {
        let key = DevelopmentSigningKey::generate().unwrap();
        let text = key.sign(&draft(Some("2027-12-31"))).unwrap();
        let license = verify(&text, &key.public_key(), date("2027-01-01")).unwrap();
        assert_eq!(license.kind, LicenseKind::Development);
        assert!(!license.is_commercial());
        assert_eq!(license.edition, Edition::Standard);
        assert_eq!(license.licensee, "Synthetic test barangay");
        assert_eq!(license.expires, Some(date("2027-12-31")));
        for feature in VERSION_1_FEATURES {
            assert!(license.entitlements().is_enabled(feature), "{feature}");
        }
    }

    #[test]
    fn windows_line_endings_do_not_break_the_signature() {
        let key = DevelopmentSigningKey::generate().unwrap();
        let text = key.sign(&draft(None)).unwrap().replace('\n', "\r\n");
        assert!(verify(&text, &key.public_key(), date("2030-01-01")).is_ok());
    }

    #[test]
    fn any_changed_byte_is_refused() {
        let key = DevelopmentSigningKey::generate().unwrap();
        let text = key.sign(&draft(None)).unwrap();
        let signature_start = text.find("signature=").unwrap();
        for index in 0..signature_start {
            let mut bytes = text.clone().into_bytes();
            if bytes[index] == b'\n' {
                continue;
            }
            bytes[index] ^= 0x01;
            let changed = String::from_utf8(bytes).unwrap();
            assert!(
                verify(&changed, &key.public_key(), date("2027-01-01")).is_err(),
                "byte {index}"
            );
        }
    }

    #[test]
    fn a_different_key_is_refused() {
        let key = DevelopmentSigningKey::generate().unwrap();
        let other = DevelopmentSigningKey::generate().unwrap();
        let text = key.sign(&draft(None)).unwrap();
        assert_eq!(
            verify(&text, &other.public_key(), date("2027-01-01")),
            Err(CoreError::LicenseSignatureInvalid)
        );
    }

    #[test]
    fn a_missing_or_damaged_signature_is_refused() {
        let key = DevelopmentSigningKey::generate().unwrap();
        let text = key.sign(&draft(None)).unwrap();
        let unsigned = &text[..text.find("signature=").unwrap()];
        assert!(verify(unsigned, &key.public_key(), date("2027-01-01")).is_err());
        let zeroed = format!("{unsigned}signature={}\n", "0".repeat(128));
        assert!(verify(&zeroed, &key.public_key(), date("2027-01-01")).is_err());
        assert!(verify("", &key.public_key(), date("2027-01-01")).is_err());
    }

    #[test]
    fn an_expired_license_is_refused() {
        let key = DevelopmentSigningKey::generate().unwrap();
        let text = key.sign(&draft(Some("2027-12-31"))).unwrap();
        assert!(verify(&text, &key.public_key(), date("2027-12-31")).is_ok());
        assert_eq!(
            verify(&text, &key.public_key(), date("2028-01-01")),
            Err(CoreError::LicenseExpired)
        );
    }

    #[test]
    fn a_commercial_license_is_never_accepted() {
        let key = DevelopmentSigningKey::generate().unwrap();
        let text = key.sign_lines(&[
            FORMAT_HEADER.into(),
            "kind=commercial".into(),
            "edition=standard".into(),
            "licensee=Synthetic test barangay".into(),
            "issued=2026-12-18".into(),
        ]);
        assert_eq!(
            verify(&text, &key.public_key(), date("2027-01-01")),
            Err(CoreError::LicenseKindNotAccepted)
        );
    }

    #[test]
    fn unknown_versions_editions_and_extra_lines_are_refused() {
        let key = DevelopmentSigningKey::generate().unwrap();
        let base = |header: &str, edition: &str, extra: Option<&str>| {
            let mut lines: Vec<String> = vec![
                header.into(),
                "kind=development".into(),
                format!("edition={edition}"),
                "licensee=Synthetic test barangay".into(),
                "issued=2026-12-18".into(),
            ];
            lines.extend(extra.map(String::from));
            key.sign_lines(&lines)
        };
        let today = date("2027-01-01");
        let public = key.public_key();
        assert!(verify(&base(FORMAT_HEADER, "standard", None), &public, today).is_ok());
        assert!(verify(&base("BTD-LICENSE 2", "standard", None), &public, today).is_err());
        assert!(verify(&base(FORMAT_HEADER, "enterprise", None), &public, today).is_err());
        let extra = Some("features=collections.receipts");
        assert!(verify(&base(FORMAT_HEADER, "standard", extra), &public, today).is_err());
    }

    #[test]
    fn licensee_names_are_checked_when_signing() {
        let key = DevelopmentSigningKey::generate().unwrap();
        for bad in ["", " padded", "line\nbreak", &"x".repeat(101)] {
            let draft = LicenseDraft {
                licensee: bad,
                ..draft(None)
            };
            assert!(key.sign(&draft).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn keys_round_trip_through_hex_and_debug_hides_the_secret() {
        let key = DevelopmentSigningKey::generate().unwrap();
        let again = DevelopmentSigningKey::from_secret_hex(&key.secret_hex()).unwrap();
        assert_eq!(key.public_key(), again.public_key());
        let public = DevelopmentPublicKey::from_hex(&key.public_key().to_hex()).unwrap();
        assert_eq!(public, key.public_key());
        assert!(!format!("{key:?}").contains(key.secret_hex().as_str()));
        assert!(DevelopmentPublicKey::from_hex("not hex").is_err());
    }

    #[test]
    fn the_built_in_development_license_verifies_with_the_built_in_key() {
        let license = built_in_development_license(date("2026-12-18")).unwrap();
        assert_eq!(license.kind, LicenseKind::Development);
        assert!(!license.is_commercial());
        assert_eq!(license.edition, Edition::Standard);
        assert_eq!(license.expires, None);
        let entitlements = license.entitlements();
        for feature in VERSION_1_FEATURES {
            assert!(entitlements.is_enabled(feature), "{feature}");
        }
        if cfg!(debug_assertions) {
            assert_eq!(entitlements.enabled().len(), Feature::ALL.len() - 1);
        }
    }
}

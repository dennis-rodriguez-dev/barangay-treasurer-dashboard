//! Administrator recovery codes (M1-05, decision 0006).
//!
//! A recovery code is 20 random characters from an alphabet without letters
//! that are easy to confuse (no I, L, O or U), about 100 bits. It is shown
//! once, printed as `XXXXX-XXXXX-XXXXX-XXXXX`, kept sealed by the Punong
//! Barangay, and stored only as an Argon2id hash. Typing it back ignores
//! spaces, dashes and letter case, and reads O as 0 and I or L as 1.

use std::fmt;

use zeroize::Zeroizing;

use crate::error::{CoreError, CoreResult};

/// The characters a code is made of (Crockford's Base32).
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// `count` random characters from [`ALPHABET`], about 5 bits each. Also
/// used for temporary passwords.
pub(crate) fn random_characters(count: usize) -> CoreResult<Zeroizing<String>> {
    let mut bytes = Zeroizing::new(vec![0u8; count]);
    getrandom::fill(bytes.as_mut_slice()).map_err(|_| CoreError::RandomUnavailable)?;
    // 256 is a multiple of 32, so taking the low 5 bits is unbiased.
    let text: String = bytes
        .iter()
        .map(|byte| char::from(ALPHABET[usize::from(byte & 0x1f)]))
        .collect();
    Ok(Zeroizing::new(text))
}

/// Characters in a code.
pub const RECOVERY_CODE_CHARS: usize = 20;

/// A recovery code in its normal form (20 characters, upper case). Wiped from
/// memory when dropped, and never shown by `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct RecoveryCode(Zeroizing<String>);

impl RecoveryCode {
    /// A new random code.
    pub fn generate() -> CoreResult<Self> {
        random_characters(RECOVERY_CODE_CHARS).map(Self)
    }

    /// Reads a code as typed by a person.
    pub fn parse(typed: &str) -> CoreResult<Self> {
        let mut code = Zeroizing::new(String::with_capacity(RECOVERY_CODE_CHARS));
        for c in typed.chars() {
            let c = match c.to_ascii_uppercase() {
                ' ' | '-' => continue,
                'O' => '0',
                'I' | 'L' => '1',
                c => c,
            };
            if !c.is_ascii() || !ALPHABET.contains(&(c as u8)) {
                return Err(CoreError::InvalidRecoveryCode);
            }
            code.push(c);
        }
        if code.len() != RECOVERY_CODE_CHARS {
            return Err(CoreError::InvalidRecoveryCode);
        }
        Ok(Self(code))
    }

    /// The normal form, which is what gets hashed.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The code as printed: four groups of five, joined by dashes.
    pub fn for_printing(&self) -> Zeroizing<String> {
        let mut printed = Zeroizing::new(String::with_capacity(RECOVERY_CODE_CHARS + 3));
        for (i, c) in self.0.chars().enumerate() {
            if i > 0 && i % 5 == 0 {
                printed.push('-');
            }
            printed.push(c);
        }
        printed
    }
}

impl fmt::Debug for RecoveryCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RecoveryCode(<hidden>)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_codes_have_20_characters_from_the_alphabet() {
        let code = RecoveryCode::generate().unwrap();
        assert_eq!(code.as_str().len(), RECOVERY_CODE_CHARS);
        assert!(code.as_str().bytes().all(|b| ALPHABET.contains(&b)));
        assert_ne!(code, RecoveryCode::generate().unwrap());
    }

    #[test]
    fn printing_uses_four_groups_of_five() {
        let code = RecoveryCode::parse("ABCDE12345FGHJK67890").unwrap();
        assert_eq!(code.for_printing().as_str(), "ABCDE-12345-FGHJK-67890");
    }

    #[test]
    fn typing_ignores_spaces_dashes_case_and_look_alikes() {
        let code = RecoveryCode::parse("ABCDE-10000-FGHJK-67890").unwrap();
        for typed in [
            "abcde-10000-fghjk-67890",
            "ABCDE 1OOOO FGHJK 67890",
            "abcdeloooofghjk67890",
            "abcde-iOOOO-fghjk-67890",
        ] {
            assert_eq!(RecoveryCode::parse(typed).unwrap(), code, "{typed}");
        }
    }

    #[test]
    fn wrong_length_or_characters_are_refused() {
        for typed in [
            "",
            "ABCDE-12345-FGHJK-6789",
            "ABCDE-12345-FGHJK-678901",
            "ABCDE-12345-FGHJK-6789U",
            "ABCDE-12345-FGHJK-6789!",
            "ABCDE-12345-FGHJK-6789ñ",
        ] {
            assert_eq!(
                RecoveryCode::parse(typed),
                Err(CoreError::InvalidRecoveryCode),
                "{typed}"
            );
        }
    }

    #[test]
    fn debug_never_shows_the_code() {
        let code = RecoveryCode::parse("ABCDE12345FGHJK67890").unwrap();
        assert_eq!(format!("{code:?}"), "RecoveryCode(<hidden>)");
    }
}

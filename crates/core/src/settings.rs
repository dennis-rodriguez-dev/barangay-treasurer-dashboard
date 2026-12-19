//! Settings the Administrator can change, and the barangay profile rules
//! (M1-10, decision 0010).
//!
//! Every editable setting is a [`SettingKey`], fixed in code like
//! [`Feature`](crate::Feature) and [`Permission`](crate::Permission), with
//! its own validator. The settings service refuses any other key, so a
//! reserved key such as the audit service's `audit.chain_head` can never be
//! shown or written through Settings, and a typo cannot compile.
//!
//! A stored value that is missing or no longer valid reads as the default,
//! so a damaged setting can never switch a protection off (the auto-lock,
//! decision 0006, rule 11).
//!
//! **Numbering is provisional.** The report of collections and deposits
//! (RCD) and disbursement voucher (DV) number patterns are placeholders
//! until a pilot accountant reviews them. They make no claim of compliance
//! with COA or DBM requirements. Numbers are generated in later milestones
//! (M2 for RCDs, M4 for DVs); this module only validates the patterns and
//! shows a preview.

use std::fmt;

use crate::auth::{
    AUTO_LOCK_SETTING, DEFAULT_AUTO_LOCK_MINUTES, MAX_AUTO_LOCK_MINUTES, MIN_AUTO_LOCK_MINUTES,
};
use crate::error::{CoreError, CoreResult};

/// A setting the Administrator can change in Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SettingKey {
    /// Minutes of inactivity before the auto-lock (Security tab).
    AutoLockMinutes,
    /// Pattern of report of collections and deposits numbers (Numbering
    /// tab, provisional).
    RcdNumberPattern,
    /// Digits in the serial of RCD numbers.
    RcdSerialDigits,
    /// Pattern of disbursement voucher numbers (Numbering tab,
    /// provisional).
    DvNumberPattern,
    /// Digits in the serial of DV numbers.
    DvSerialDigits,
    /// Text size of the whole app (Display tab).
    TextSize,
}

impl SettingKey {
    /// Every editable setting.
    pub const ALL: [SettingKey; 6] = [
        SettingKey::AutoLockMinutes,
        SettingKey::RcdNumberPattern,
        SettingKey::RcdSerialDigits,
        SettingKey::DvNumberPattern,
        SettingKey::DvSerialDigits,
        SettingKey::TextSize,
    ];

    /// The key stored in the `settings` table.
    pub const fn key(self) -> &'static str {
        match self {
            SettingKey::AutoLockMinutes => AUTO_LOCK_SETTING,
            SettingKey::RcdNumberPattern => "numbering.rcd_pattern",
            SettingKey::RcdSerialDigits => "numbering.rcd_serial_digits",
            SettingKey::DvNumberPattern => "numbering.dv_pattern",
            SettingKey::DvSerialDigits => "numbering.dv_serial_digits",
            SettingKey::TextSize => "display.text_size",
        }
    }

    /// The setting with this key, if it is editable. `None` for every other
    /// key, including reserved ones such as `audit.chain_head`.
    pub fn from_key(key: &str) -> Option<SettingKey> {
        SettingKey::ALL
            .into_iter()
            .find(|setting| setting.key() == key)
    }

    /// The setting's name in messages.
    pub const fn label(self) -> &'static str {
        match self {
            SettingKey::AutoLockMinutes => "auto-lock time",
            SettingKey::RcdNumberPattern => "RCD number pattern",
            SettingKey::RcdSerialDigits => "number of RCD serial digits",
            SettingKey::DvNumberPattern => "DV number pattern",
            SettingKey::DvSerialDigits => "number of DV serial digits",
            SettingKey::TextSize => "text size",
        }
    }

    /// The value used while none is stored, or the stored one is invalid.
    pub fn default_value(self) -> String {
        match self {
            SettingKey::AutoLockMinutes => DEFAULT_AUTO_LOCK_MINUTES.to_string(),
            SettingKey::RcdNumberPattern | SettingKey::DvNumberPattern => {
                DEFAULT_NUMBER_PATTERN.to_owned()
            }
            SettingKey::RcdSerialDigits | SettingKey::DvSerialDigits => {
                DEFAULT_SERIAL_DIGITS.to_string()
            }
            SettingKey::TextSize => TextSize::Normal.key().to_owned(),
        }
    }

    /// Checks a typed value and returns it as it will be stored (trimmed,
    /// and normalised where the setting has one spelling).
    ///
    /// # Errors
    /// [`CoreError::InvalidSetting`] with the reason.
    pub fn validate(self, value: &str) -> CoreResult<String> {
        let value = value.trim();
        let invalid = |reason| {
            Err(CoreError::InvalidSetting {
                setting: self.label(),
                reason,
            })
        };
        match self {
            SettingKey::AutoLockMinutes => match value.parse::<u32>() {
                Ok(minutes)
                    if (MIN_AUTO_LOCK_MINUTES..=MAX_AUTO_LOCK_MINUTES).contains(&minutes) =>
                {
                    Ok(minutes.to_string())
                }
                _ => invalid("enter whole minutes from 1 to 60"),
            },
            SettingKey::RcdNumberPattern | SettingKey::DvNumberPattern => {
                NumberPattern::parse(value)
                    .map(|pattern| pattern.to_string())
                    .map_err(|reason| CoreError::InvalidSetting {
                        setting: self.label(),
                        reason,
                    })
            }
            SettingKey::RcdSerialDigits | SettingKey::DvSerialDigits => {
                match value.parse::<u32>() {
                    Ok(digits) if (MIN_SERIAL_DIGITS..=MAX_SERIAL_DIGITS).contains(&digits) => {
                        Ok(digits.to_string())
                    }
                    _ => invalid("enter a whole number of digits from 3 to 6"),
                }
            }
            SettingKey::TextSize => match TextSize::from_key(value) {
                Some(size) => Ok(size.key().to_owned()),
                None => invalid("choose Normal or Larger"),
            },
        }
    }

    /// The value in effect: the stored one if it is valid, otherwise the
    /// default. A damaged value never switches anything off.
    pub fn effective_value(self, stored: Option<&str>) -> String {
        stored
            .and_then(|value| self.validate(value).ok())
            .unwrap_or_else(|| self.default_value())
    }
}

impl fmt::Display for SettingKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.key())
    }
}

/// The text size of the whole app (Display tab, decision 0010).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextSize {
    /// The standard size.
    Normal,
    /// Larger text, for readability on small or distant screens.
    Larger,
}

impl TextSize {
    /// The stored value.
    pub const fn key(self) -> &'static str {
        match self {
            TextSize::Normal => "normal",
            TextSize::Larger => "larger",
        }
    }

    /// The size with this stored value.
    pub fn from_key(key: &str) -> Option<TextSize> {
        [TextSize::Normal, TextSize::Larger]
            .into_iter()
            .find(|size| size.key() == key)
    }
}

// ----- Numbering (provisional) ------------------------------------------------

/// The provisional default pattern for RCD and DV numbers.
pub const DEFAULT_NUMBER_PATTERN: &str = "{YYYY}-{MM}-{SERIAL}";

/// The default number of serial digits.
pub const DEFAULT_SERIAL_DIGITS: u32 = 4;

/// Fewest serial digits accepted.
pub const MIN_SERIAL_DIGITS: u32 = 3;

/// Most serial digits accepted.
pub const MAX_SERIAL_DIGITS: u32 = 6;

/// Longest pattern accepted, in characters.
pub const MAX_PATTERN_CHARS: usize = 40;

/// One part of a number pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    /// The fiscal year, four digits.
    Year,
    /// The month, two digits.
    Month,
    /// The serial, zero-padded to the configured digits. It restarts each
    /// fiscal year.
    Serial,
    /// Literal letters, digits, `-` or `/`.
    Text(String),
}

/// A validated document number pattern, such as `{YYYY}-{MM}-{SERIAL}`
/// (provisional, decision 0010). `{YYYY}` and `{SERIAL}` are required, once
/// each; `{MM}` is optional, at most once. Literal text may use letters,
/// digits, `-` and `/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumberPattern {
    parts: Vec<Part>,
}

impl NumberPattern {
    /// Reads a pattern.
    ///
    /// # Errors
    /// The reason, in plain language, if the pattern is not valid.
    pub fn parse(text: &str) -> Result<Self, &'static str> {
        let text = text.trim();
        if text.is_empty() {
            return Err("it is empty");
        }
        if text.chars().count() > MAX_PATTERN_CHARS {
            return Err("use at most 40 characters");
        }
        let mut parts = Vec::new();
        let mut literal = String::new();
        let mut rest = text;
        while let Some(first) = rest.chars().next() {
            if first == '{' {
                let end = rest.find('}').ok_or("a { has no matching }")?;
                let part = match &rest[..=end] {
                    "{YYYY}" => Part::Year,
                    "{MM}" => Part::Month,
                    "{SERIAL}" => Part::Serial,
                    _ => return Err("use only {YYYY}, {MM} and {SERIAL} in braces"),
                };
                if !literal.is_empty() {
                    parts.push(Part::Text(std::mem::take(&mut literal)));
                }
                parts.push(part);
                rest = &rest[end + 1..];
            } else if first.is_ascii_alphanumeric() || first == '-' || first == '/' {
                literal.push(first);
                rest = &rest[first.len_utf8()..];
            } else {
                return Err("use only letters, digits, - and / outside the braces");
            }
        }
        if !literal.is_empty() {
            parts.push(Part::Text(literal));
        }
        let count = |wanted: &Part| parts.iter().filter(|part| *part == wanted).count();
        if count(&Part::Year) != 1 {
            return Err("include {YYYY} exactly once");
        }
        if count(&Part::Serial) != 1 {
            return Err("include {SERIAL} exactly once");
        }
        if count(&Part::Month) > 1 {
            return Err("include {MM} at most once");
        }
        Ok(Self { parts })
    }

    /// The number for this fiscal year, month and serial, with the serial
    /// zero-padded to `digits`.
    pub fn format(&self, year: i32, month: u32, serial: u32, digits: u32) -> String {
        let width = usize::try_from(digits).unwrap_or(0);
        self.parts
            .iter()
            .map(|part| match part {
                Part::Year => format!("{year:04}"),
                Part::Month => format!("{month:02}"),
                Part::Serial => format!("{serial:0width$}"),
                Part::Text(text) => text.clone(),
            })
            .collect()
    }

    /// An example number for the Numbering tab: serial 45 of March 2027.
    pub fn preview(&self, digits: u32) -> String {
        self.format(2027, 3, 45, digits)
    }
}

impl fmt::Display for NumberPattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for part in &self.parts {
            match part {
                Part::Year => f.write_str("{YYYY}")?,
                Part::Month => f.write_str("{MM}")?,
                Part::Serial => f.write_str("{SERIAL}")?,
                Part::Text(text) => f.write_str(text)?,
            }
        }
        Ok(())
    }
}

/// The preview for a stored pattern and digits, or for the defaults if
/// either is not valid.
pub fn number_preview(pattern: &str, digits: &str) -> String {
    let pattern = NumberPattern::parse(pattern)
        .or_else(|_| NumberPattern::parse(DEFAULT_NUMBER_PATTERN))
        .unwrap_or(NumberPattern { parts: Vec::new() });
    let digits = digits
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|digits| (MIN_SERIAL_DIGITS..=MAX_SERIAL_DIGITS).contains(digits))
        .unwrap_or(DEFAULT_SERIAL_DIGITS);
    pattern.preview(digits)
}

// ----- Barangay profile ---------------------------------------------------------

/// Most characters in a name or place field of the profile.
pub const MAX_PROFILE_NAME_CHARS: usize = 100;

/// Most characters in the address.
pub const MAX_ADDRESS_CHARS: usize = 200;

/// The barangay profile (one row, `barangay_profile`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BarangayDetails {
    /// The barangay's name, for example `Barangay San Isidro`.
    pub barangay_name: String,
    /// City or municipality.
    pub municipality: String,
    /// Province.
    pub province: String,
    /// Region, as free text.
    pub region: String,
    /// Address of the barangay hall (optional).
    pub address: String,
    /// Telephone, mobile or email (optional).
    pub contact: String,
}

impl BarangayDetails {
    /// Checks every field and returns the details trimmed. Name,
    /// municipality, province and region are required.
    ///
    /// # Errors
    /// [`CoreError::InvalidProfileField`] for the first field that fails.
    pub fn validated(&self) -> CoreResult<Self> {
        Ok(Self {
            barangay_name: profile_field(
                "barangay name",
                &self.barangay_name,
                true,
                MAX_PROFILE_NAME_CHARS,
            )?,
            municipality: profile_field(
                "city or municipality",
                &self.municipality,
                true,
                MAX_PROFILE_NAME_CHARS,
            )?,
            province: profile_field("province", &self.province, true, MAX_PROFILE_NAME_CHARS)?,
            region: profile_field("region", &self.region, true, MAX_PROFILE_NAME_CHARS)?,
            address: profile_field("address", &self.address, false, MAX_ADDRESS_CHARS)?,
            contact: profile_field("contact", &self.contact, false, MAX_PROFILE_NAME_CHARS)?,
        })
    }
}

/// The two signatories kept in the profile (decision 0010; more are added
/// by the milestone whose form needs them).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Signatories {
    /// The Punong Barangay's full name.
    pub punong_barangay_name: String,
    /// The Barangay Treasurer's full name.
    pub treasurer_name: String,
}

impl Signatories {
    /// Checks both names and returns them trimmed. Either may be empty
    /// until it is known.
    ///
    /// # Errors
    /// [`CoreError::InvalidProfileField`] for a name that fails.
    pub fn validated(&self) -> CoreResult<Self> {
        Ok(Self {
            punong_barangay_name: profile_field(
                "Punong Barangay's name",
                &self.punong_barangay_name,
                false,
                MAX_PROFILE_NAME_CHARS,
            )?,
            treasurer_name: profile_field(
                "Barangay Treasurer's name",
                &self.treasurer_name,
                false,
                MAX_PROFILE_NAME_CHARS,
            )?,
        })
    }
}

fn profile_field(
    field: &'static str,
    value: &str,
    required: bool,
    max_chars: usize,
) -> CoreResult<String> {
    let invalid = |reason| Err(CoreError::InvalidProfileField { field, reason });
    let value = value.trim();
    if required && value.is_empty() {
        return invalid("it is required");
    }
    if value.chars().count() > max_chars {
        return invalid(if max_chars == MAX_ADDRESS_CHARS {
            "use at most 200 characters"
        } else {
            "use at most 100 characters"
        });
    }
    if value.chars().any(char::is_control) {
        return invalid("it contains a control character");
    }
    Ok(value.to_owned())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn keys_are_unique_round_trip_and_exclude_reserved_ones() {
        let mut keys: Vec<&str> = SettingKey::ALL.iter().map(|s| s.key()).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), SettingKey::ALL.len());
        for setting in SettingKey::ALL {
            assert_eq!(SettingKey::from_key(setting.key()), Some(setting));
        }
        // The audit service's reserved key is never an editable setting.
        assert_eq!(SettingKey::from_key("audit.chain_head"), None);
        assert!(keys.iter().all(|key| !key.starts_with("audit.")));
        assert_eq!(SettingKey::from_key("security.unknown"), None);
    }

    #[test]
    fn every_default_is_valid() {
        for setting in SettingKey::ALL {
            let default = setting.default_value();
            assert_eq!(setting.validate(&default).unwrap(), default, "{setting}");
            assert_eq!(setting.effective_value(None), default);
        }
        assert_eq!(SettingKey::AutoLockMinutes.default_value(), "10");
        assert_eq!(SettingKey::TextSize.default_value(), "normal");
    }

    #[test]
    fn the_auto_lock_time_is_1_to_60_minutes() {
        let lock = SettingKey::AutoLockMinutes;
        assert_eq!(lock.validate(" 15 ").unwrap(), "15");
        assert_eq!(lock.validate("1").unwrap(), "1");
        assert_eq!(lock.validate("60").unwrap(), "60");
        for bad in ["0", "61", "-5", "ten", "", "1.5"] {
            assert!(
                matches!(lock.validate(bad), Err(CoreError::InvalidSetting { .. })),
                "{bad}"
            );
        }
        // A damaged stored value reads as the default, never as "off".
        assert_eq!(lock.effective_value(Some("0")), "10");
        assert_eq!(lock.effective_value(Some("25")), "25");
    }

    #[test]
    fn text_size_is_normal_or_larger() {
        let size = SettingKey::TextSize;
        assert_eq!(size.validate("larger").unwrap(), "larger");
        assert_eq!(size.validate(" normal ").unwrap(), "normal");
        assert!(size.validate("huge").is_err());
        assert!(size.validate("Larger").is_err());
        assert_eq!(size.effective_value(Some("huge")), "normal");
    }

    #[test]
    fn serial_digits_are_3_to_6() {
        for setting in [SettingKey::RcdSerialDigits, SettingKey::DvSerialDigits] {
            assert_eq!(setting.validate("3").unwrap(), "3");
            assert_eq!(setting.validate("6").unwrap(), "6");
            for bad in ["2", "7", "", "four"] {
                assert!(setting.validate(bad).is_err(), "{bad}");
            }
        }
    }

    #[test]
    fn number_patterns_need_the_year_and_the_serial() {
        let good = NumberPattern::parse("{YYYY}-{MM}-{SERIAL}").unwrap();
        assert_eq!(good.format(2027, 3, 45, 4), "2027-03-0045");
        assert_eq!(good.preview(4), "2027-03-0045");
        assert_eq!(good.preview(6), "2027-03-000045");
        let prefixed = NumberPattern::parse(" DV/{YYYY}/{SERIAL} ").unwrap();
        assert_eq!(prefixed.to_string(), "DV/{YYYY}/{SERIAL}");
        assert_eq!(prefixed.format(2027, 12, 7, 3), "DV/2027/007");
        // A serial larger than the digits is never cut.
        assert_eq!(good.format(2027, 1, 12_345, 3), "2027-01-12345");

        for (bad, reason) in [
            ("", "it is empty"),
            ("{MM}-{SERIAL}", "include {YYYY} exactly once"),
            ("{YYYY}-{MM}", "include {SERIAL} exactly once"),
            ("{YYYY}{YYYY}-{SERIAL}", "include {YYYY} exactly once"),
            ("{YYYY}-{SERIAL}-{SERIAL}", "include {SERIAL} exactly once"),
            ("{YYYY}{MM}{MM}{SERIAL}", "include {MM} at most once"),
            (
                "{YYYY}-{DD}-{SERIAL}",
                "use only {YYYY}, {MM} and {SERIAL} in braces",
            ),
            ("{YYYY}-{SERIAL", "a { has no matching }"),
            (
                "{YYYY} {SERIAL}",
                "use only letters, digits, - and / outside the braces",
            ),
            (
                "{YYYY}_{SERIAL}",
                "use only letters, digits, - and / outside the braces",
            ),
            (
                "Ñ{YYYY}{SERIAL}",
                "use only letters, digits, - and / outside the braces",
            ),
            (
                "ABCDEFGHIJKLMNOPQRSTUVWXYZ-{YYYY}-{SERIAL}",
                "use at most 40 characters",
            ),
        ] {
            assert_eq!(NumberPattern::parse(bad), Err(reason), "{bad}");
        }
    }

    #[test]
    fn number_pattern_settings_validate_and_preview() {
        let rcd = SettingKey::RcdNumberPattern;
        assert_eq!(
            rcd.validate("RCD-{YYYY}-{SERIAL}").unwrap(),
            "RCD-{YYYY}-{SERIAL}"
        );
        let error = rcd.validate("{SERIAL}").unwrap_err();
        assert_eq!(
            error.to_string(),
            "The RCD number pattern is not valid: include {YYYY} exactly once."
        );
        assert_eq!(number_preview("RCD-{YYYY}-{SERIAL}", "3"), "RCD-2027-045");
        // Damaged values preview the defaults.
        assert_eq!(number_preview("{oops", "99"), "2027-03-0045");
    }

    #[test]
    fn the_profile_requires_name_and_location() {
        let details = BarangayDetails {
            barangay_name: "  Barangay Synthetic  ".into(),
            municipality: "Sample City".into(),
            province: "Sample Province".into(),
            region: "Region Sample".into(),
            address: String::new(),
            contact: String::new(),
        };
        let checked = details.validated().unwrap();
        assert_eq!(checked.barangay_name, "Barangay Synthetic");
        for (field, change) in [
            ("barangay name", 0),
            ("city or municipality", 1),
            ("province", 2),
            ("region", 3),
        ] {
            let mut missing = details.clone();
            match change {
                0 => missing.barangay_name = " ".into(),
                1 => missing.municipality = String::new(),
                2 => missing.province = String::new(),
                _ => missing.region = String::new(),
            }
            assert_eq!(
                missing.validated(),
                Err(CoreError::InvalidProfileField {
                    field,
                    reason: "it is required"
                })
            );
        }
        let mut long = details.clone();
        long.address = "a".repeat(201);
        assert!(long.validated().is_err());
        long.address = "a".repeat(200);
        assert!(long.validated().is_ok());
        let mut control = details;
        control.contact = "0917\u{7}".into();
        assert!(control.validated().is_err());
    }

    #[test]
    fn signatories_may_be_empty_but_not_too_long() {
        assert!(Signatories::default().validated().is_ok());
        let long = Signatories {
            punong_barangay_name: "a".repeat(101),
            treasurer_name: String::new(),
        };
        assert!(long.validated().is_err());
        let trimmed = Signatories {
            punong_barangay_name: " Juan Synthetic ".into(),
            treasurer_name: "Maria Sample".into(),
        }
        .validated()
        .unwrap();
        assert_eq!(trimmed.punong_barangay_name, "Juan Synthetic");
    }
}

//! Funds and the standard fund template (M1-11, decision 0013).
//!
//! A fund is a **monitoring category**, not a bank account: in M1 it has
//! a code, a name and a set-aside percentage, and nothing else. The
//! percentage is configurable and **never enforced**: no minimum is
//! checked, nothing is blocked or warned about, and percentages with
//! different calculation bases are never added or compared.
//!
//! The template ([`FUND_TEMPLATE`]) records what the DBM *Barangay
//! Budgeting Manual, 2026 Edition* (Local Budget Circular No. 170) says
//! about each set-aside: its calculation base, its kind and its legal
//! reference. That text is descriptive only; it is shown to the user and
//! never used in a computation. Every default is provisional and editable.

use crate::error::{CoreError, CoreResult};
use crate::money::parse_percent;

/// Most characters in a fund code.
pub const MAX_FUND_CODE_CHARS: usize = 12;

/// Most characters in a fund name.
pub const MAX_FUND_NAME_CHARS: usize = 100;

/// One fund of the standard template.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TemplateFund {
    /// The fund code, for example `DF`.
    pub code: &'static str,
    /// The fund name.
    pub name: &'static str,
    /// The provisional default set-aside, in basis points.
    pub set_aside_bp: u32,
    /// What the percentage is taken from, as the manual says (text only).
    pub calculation_base: &'static str,
    /// The kind of rule in the manual, for example a minimum (text only).
    pub kind: &'static str,
    /// The legal reference as cited in the manual (text only).
    pub legal_reference: &'static str,
}

/// The standard fund template, in menu order (approved D8, verified
/// against the 2026 manual, pages 39 to 42).
pub const FUND_TEMPLATE: [TemplateFund; 7] = [
    TemplateFund {
        code: "GF",
        name: "General Fund",
        set_aside_bp: 0,
        calculation_base: "",
        kind: "",
        legal_reference: "",
    },
    TemplateFund {
        code: "DF",
        name: "20% Development Fund",
        set_aside_bp: 2_000,
        calculation_base: "Annual NTA",
        kind: "Minimum (\"no less than\")",
        legal_reference: "LGC s. 287; DBM-DOF-DILG JMC No. 1 s. 2020, supplemented by JMC No. 1 s. 2023",
    },
    TemplateFund {
        code: "SK",
        name: "Sangguniang Kabataan",
        set_aside_bp: 1_000,
        calculation_base: "General funds of the barangay",
        kind: "Fixed (\"shall set aside\")",
        legal_reference: "LGC s. 329; RA 10742 s. 20(a), as amended by RA 11768",
    },
    TemplateFund {
        code: "BDRRMF",
        name: "Barangay Disaster Risk Reduction and Management Fund",
        set_aside_bp: 500,
        calculation_base: "Estimated revenue from regular sources",
        kind: "Minimum (\"no less than\"); 30% Quick Response Fund, 70% other DRRM",
        legal_reference: "RA 10121 s. 21; NDRRMC-DBM-DILG JMC No. 2013-1",
    },
    TemplateFund {
        code: "GAD",
        name: "Gender and Development",
        set_aside_bp: 500,
        calculation_base: "LGU's total budget appropriations",
        kind: "Minimum (\"at least\"); may be met by attribution",
        legal_reference: "RA 7192; RA 9710; PCW-DILG-DBM-NEDA JMC No. 2016-01",
    },
    TemplateFund {
        code: "SCPWD",
        name: "Senior Citizens and PWD",
        set_aside_bp: 0,
        calculation_base: "None set",
        kind: "Programmes required; no percentage in the manual",
        legal_reference: "RA 7432 as amended by RA 9257 and RA 9994; RA 7277 as amended by RA 9442 and RA 10524",
    },
    TemplateFund {
        code: "BCPC",
        name: "Barangay Council for the Protection of Children",
        set_aside_bp: 100,
        calculation_base: "NTA of the barangay",
        kind: "Required (\"shall be allocated\"); may be met by attribution",
        legal_reference: "RA 9344 s. 15, as amended by RA 10630",
    },
];

/// The template fund with this code, if any.
pub fn template_fund(code: &str) -> Option<&'static TemplateFund> {
    FUND_TEMPLATE.iter().find(|fund| fund.code == code)
}

/// A fund as typed in the form.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FundDetails {
    /// The code, for example `DF`. Stored in capitals.
    pub code: String,
    /// The name.
    pub name: String,
    /// The set-aside percentage as typed, for example `20` or `12.5`.
    pub set_aside: String,
}

/// A checked fund, ready to save.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidFund {
    /// The code in capitals.
    pub code: String,
    /// The name, trimmed.
    pub name: String,
    /// The set-aside in basis points (0 to 10,000). Never enforced.
    pub set_aside_bp: u32,
}

impl FundDetails {
    /// Checks every field.
    ///
    /// # Errors
    /// [`CoreError::InvalidField`] for the first field that fails.
    pub fn validated(&self) -> CoreResult<ValidFund> {
        Ok(ValidFund {
            code: fund_code(&self.code)?,
            name: name_field("fund name", &self.name, MAX_FUND_NAME_CHARS)?,
            set_aside_bp: parse_percent(&self.set_aside).map_err(|_| CoreError::InvalidField {
                field: "set-aside percentage",
                reason: "use a number from 0 to 100 with at most two decimals",
            })?,
        })
    }
}

/// Checks a fund code: 1 to 12 letters, digits or `-`, stored in capitals.
fn fund_code(code: &str) -> CoreResult<String> {
    let invalid = |reason| {
        Err(CoreError::InvalidField {
            field: "fund code",
            reason,
        })
    };
    let code = code.trim().to_ascii_uppercase();
    if code.is_empty() {
        return invalid("it is required");
    }
    if code.chars().count() > MAX_FUND_CODE_CHARS {
        return invalid("use at most 12 characters");
    }
    if !code
        .bytes()
        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-')
    {
        return invalid("use only letters, digits and -");
    }
    Ok(code)
}

/// Checks a required name or title: trimmed, not empty, no control
/// characters, at most `max_chars`.
pub(crate) fn name_field(field: &'static str, value: &str, max_chars: usize) -> CoreResult<String> {
    let invalid = |reason| Err(CoreError::InvalidField { field, reason });
    let value = value.trim();
    if value.is_empty() {
        return invalid("it is required");
    }
    if value.chars().count() > max_chars {
        return invalid(if max_chars == MAX_FUND_NAME_CHARS {
            "use at most 100 characters"
        } else {
            "use at most 150 characters"
        });
    }
    if value.chars().any(char::is_control) {
        return invalid("it contains a control character");
    }
    Ok(value.to_owned())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]

    use super::*;
    use crate::money::{FULL_PERCENT_BASIS_POINTS, percent_number};

    fn details(code: &str, name: &str, set_aside: &str) -> FundDetails {
        FundDetails {
            code: code.into(),
            name: name.into(),
            set_aside: set_aside.into(),
        }
    }

    #[test]
    fn the_template_has_the_seven_approved_funds() {
        let codes: Vec<&str> = FUND_TEMPLATE.iter().map(|fund| fund.code).collect();
        assert_eq!(codes, ["GF", "DF", "SK", "BDRRMF", "GAD", "SCPWD", "BCPC"]);
        for fund in &FUND_TEMPLATE {
            assert!(
                fund.set_aside_bp <= FULL_PERCENT_BASIS_POINTS,
                "{}",
                fund.code
            );
            let valid = details(fund.code, fund.name, &percent_number(fund.set_aside_bp))
                .validated()
                .unwrap();
            assert_eq!(valid.code, fund.code);
            if fund.code != "GF" {
                assert!(
                    !fund.calculation_base.is_empty()
                        && !fund.kind.is_empty()
                        && !fund.legal_reference.is_empty(),
                    "{} needs its base, kind and reference",
                    fund.code
                );
            }
        }
        assert_eq!(template_fund("SCPWD").unwrap().set_aside_bp, 0);
        assert_eq!(template_fund("DF").unwrap().set_aside_bp, 2_000);
        assert_eq!(template_fund("XX"), None);
    }

    #[test]
    fn a_fund_is_checked_and_trimmed() {
        let valid = details(" df-2 ", "  Trust Fund ", "12.5")
            .validated()
            .unwrap();
        assert_eq!(valid.code, "DF-2");
        assert_eq!(valid.name, "Trust Fund");
        assert_eq!(valid.set_aside_bp, 1_250);
        // Any percentage from 0 to 100 is accepted; no minimum is checked.
        assert_eq!(details("DF", "x", "0").validated().unwrap().set_aside_bp, 0);
        assert_eq!(
            details("DF", "x", "100").validated().unwrap().set_aside_bp,
            10_000
        );
    }

    #[test]
    fn invalid_funds_are_refused_with_the_field_name() {
        let field_of = |d: FundDetails| match d.validated() {
            Err(CoreError::InvalidField { field, .. }) => field,
            other => panic!("{other:?}"),
        };
        assert_eq!(field_of(details("", "Name", "0")), "fund code");
        assert_eq!(field_of(details("G F", "Name", "0")), "fund code");
        assert_eq!(field_of(details("ABCDEFGHIJKLM", "Name", "0")), "fund code");
        assert_eq!(field_of(details("Ñ", "Name", "0")), "fund code");
        assert_eq!(field_of(details("GF", " ", "0")), "fund name");
        assert_eq!(field_of(details("GF", &"n".repeat(101), "0")), "fund name");
        assert_eq!(field_of(details("GF", "a\u{7}b", "0")), "fund name");
        for percent in ["100.01", "-1", "1.234", "abc", ""] {
            assert_eq!(
                field_of(details("GF", "Name", percent)),
                "set-aside percentage"
            );
        }
    }
}

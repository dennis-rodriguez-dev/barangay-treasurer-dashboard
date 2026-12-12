//! Disposable development profiles.
//!
//! A development profile is a throwaway database folder and a throwaway
//! encryption key, so a developer can run the app for a manual check without
//! touching the real development database or its key in Windows Credential
//! Manager.
//!
//! The app reads the profile name from [`DEV_PROFILE_ENV`] **only in debug
//! builds** (`npx tauri dev`). Release builds and installers never read the
//! variable: the code that reads it is compiled out of them, and the Windows
//! smoke test in CI checks that a release build ignores it.
//!
//! A profile never shares a file or a key with the real app:
//! - its database lives in `<temp>\btd-dev-profiles\<name>\`, outside the
//!   app's data folder;
//! - its key is the credential `ph.dennisrodriguez.barangaytreasurer/dev-profile-<name>`,
//!   which can never equal the real key's name
//!   ([`crate::key::WINDOWS_CREDENTIAL_TARGET`]).

use std::path::{Path, PathBuf};

use crate::error::{StorageError, StorageResult};
use crate::key::KEY_SERVICE;

/// Environment variable that selects a disposable profile in debug builds.
pub const DEV_PROFILE_ENV: &str = "BTD_DEV_PROFILE";

/// Folder under the system temporary folder that holds every profile.
pub const DEV_PROFILE_FOLDER: &str = "btd-dev-profiles";

/// Prefix of a profile's credential name, after the app identifier and `/`.
pub const DEV_PROFILE_CREDENTIAL_PREFIX: &str = "dev-profile-";

/// Longest accepted profile name.
pub const DEV_PROFILE_MAX_LEN: usize = 32;

/// A validated disposable development profile name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevProfile {
    name: String,
}

impl DevProfile {
    /// Accepts 1 to 32 characters: lowercase letters, digits and `-`, not
    /// starting or ending with `-`. Anything else is refused rather than
    /// cleaned up, so a typo can never quietly select a different folder or
    /// key, or reach outside the profiles folder.
    pub fn parse(value: &str) -> StorageResult<Self> {
        let valid_chars = value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        let valid = !value.is_empty()
            && value.len() <= DEV_PROFILE_MAX_LEN
            && valid_chars
            && !value.starts_with('-')
            && !value.ends_with('-');
        if valid {
            Ok(Self {
                name: value.to_owned(),
            })
        } else {
            Err(StorageError::InvalidDevProfile)
        }
    }

    /// The profile name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The profile's database folder: `<temp_root>\btd-dev-profiles\<name>`.
    pub fn data_folder(&self, temp_root: &Path) -> PathBuf {
        temp_root.join(DEV_PROFILE_FOLDER).join(&self.name)
    }

    /// The profile's credential name in Windows Credential Manager.
    pub fn credential_target(&self) -> String {
        format!("{KEY_SERVICE}/{DEV_PROFILE_CREDENTIAL_PREFIX}{}", self.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key::WINDOWS_CREDENTIAL_TARGET;

    #[test]
    fn accepts_simple_names() {
        for name in [
            "check",
            "m1-05",
            "a",
            "x1-y2-z3",
            &"a".repeat(DEV_PROFILE_MAX_LEN),
        ] {
            let profile = DevProfile::parse(name).unwrap();
            assert_eq!(profile.name(), name);
        }
    }

    #[test]
    fn refuses_anything_else() {
        let too_long = "a".repeat(DEV_PROFILE_MAX_LEN + 1);
        for name in [
            "",
            " ",
            "Check",
            "check ",
            "-check",
            "check-",
            "..",
            "../real",
            "a/b",
            "a\\b",
            "C:",
            "a.b",
            "a_b",
            "dátos",
            too_long.as_str(),
        ] {
            assert!(
                matches!(
                    DevProfile::parse(name),
                    Err(StorageError::InvalidDevProfile)
                ),
                "{name:?} should be refused"
            );
        }
    }

    #[test]
    fn data_folder_stays_inside_the_profiles_folder() {
        let root = Path::new("temp-root");
        let profile = DevProfile::parse("check").unwrap();
        let folder = profile.data_folder(root);
        assert_eq!(folder, root.join(DEV_PROFILE_FOLDER).join("check"));
        assert_eq!(
            folder.parent(),
            Some(root.join(DEV_PROFILE_FOLDER).as_path())
        );
    }

    #[test]
    fn credential_never_names_the_real_key() {
        // "database-key" itself is a valid name; its credential must still
        // differ from the real one.
        for name in ["database-key", "check", "key"] {
            let target = DevProfile::parse(name).unwrap().credential_target();
            assert_ne!(target, WINDOWS_CREDENTIAL_TARGET);
            assert!(
                target.starts_with(&format!("{KEY_SERVICE}/{DEV_PROFILE_CREDENTIAL_PREFIX}")),
                "{target}"
            );
        }
        assert_eq!(
            DevProfile::parse("check").unwrap().credential_target(),
            "ph.dennisrodriguez.barangaytreasurer/dev-profile-check"
        );
    }
}

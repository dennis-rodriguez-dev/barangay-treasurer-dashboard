//! Request, response and error types of the app's commands (M1-08). They
//! are what the UI sends and receives; the TypeScript copies in
//! `src/lib/api/generated/commands.ts` are generated from them by a test,
//! so the two cannot drift apart.
//!
//! No response holds a password, a hash, a session token or a key. The one
//! secret ever returned is a new recovery code after a reset, which the
//! Administrator must print (decision 0006, rule 5).

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize};
use zeroize::Zeroizing;

use crate::error::StorageError;

/// A password or recovery code typed by the user. Wiped from memory when
/// dropped, never shown by `Debug`, and never sent back to the UI (it has
/// no `Serialize`).
pub struct Secret(Zeroizing<String>);

impl Secret {
    /// Wraps typed text.
    pub fn new(text: impl Into<String>) -> Self {
        Self(Zeroizing::new(text.into()))
    }

    /// The text.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret([redacted])")
    }
}

impl<'de> Deserialize<'de> for Secret {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(Secret::new)
    }
}

/// `login`: username and password.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct LoginRequest {
    /// The username (not case-sensitive).
    pub username: String,
    /// The password.
    #[cfg_attr(test, ts(type = "string"))]
    pub password: Secret,
}

/// `change_password`: the current and the new password.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ChangePasswordRequest {
    /// The current password.
    #[cfg_attr(test, ts(type = "string"))]
    pub current_password: Secret,
    /// The new password.
    #[cfg_attr(test, ts(type = "string"))]
    pub new_password: Secret,
}

/// `reset_password_with_recovery_code`: an Administrator who forgot the
/// password sets a new one with the printed recovery code.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RecoveryResetRequest {
    /// The Administrator's username.
    pub username: String,
    /// The printed recovery code.
    #[cfg_attr(test, ts(type = "string"))]
    pub recovery_code: Secret,
    /// The new password.
    #[cfg_attr(test, ts(type = "string"))]
    pub new_password: Secret,
}

/// The result of a recovery reset: the new recovery code, shown once to
/// print, because the old one is used up. It does not log in.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RecoveryResetResponse {
    /// The new code as printed, `XXXXX-XXXXX-XXXXX-XXXXX`.
    pub new_recovery_code: String,
}

impl fmt::Debug for RecoveryResetResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RecoveryResetResponse { new_recovery_code: [redacted] }")
    }
}

/// `set_feature_enabled`: turn an optional feature on or off.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SetFeatureEnabledRequest {
    /// The feature key, `module.feature`.
    pub feature_key: String,
    /// `true` to turn it on.
    pub enabled: bool,
}

/// The signed-in user, without any password, hash or token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct UserSummary {
    /// The user's id.
    pub id: i64,
    /// The username.
    pub username: String,
    /// The full name.
    pub full_name: String,
    /// The role key, for example `treasurer`.
    pub role: String,
    /// The role's name, for example `Treasurer`.
    pub role_name: String,
}

/// A feature that is on, for the sidebar and the About screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct FeatureSummary {
    /// The key, `module.feature`.
    pub key: String,
    /// The requirement's name.
    pub name: String,
    /// `true` if it can be switched off locally.
    pub switchable: bool,
}

/// A page the signed-in user may open, in sidebar order (M1-09). Decided
/// in Rust by `treasurer_core::menu_for`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct MenuEntry {
    /// The page's route key, for example `dashboard`.
    pub key: String,
    /// The label shown in the sidebar.
    pub label: String,
}

/// The signed-in session, as `login` and `get_session` return it. The UI
/// uses it to decide what to show; every command is still checked in Rust.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SessionInfo {
    /// Who is signed in.
    pub user: UserSummary,
    /// The role's permission keys, `module.action`.
    pub permissions: Vec<String>,
    /// The features that are on.
    pub features: Vec<FeatureSummary>,
    /// `true` while the audit log failed its tamper check: records can be
    /// viewed, nothing can be changed.
    pub read_only: bool,
    /// `true` if the password must be changed before anything else.
    pub must_change_password: bool,
    /// Minutes of inactivity before the auto-lock.
    pub auto_lock_minutes: u32,
    /// The barangay's name for the header, or `null` until the barangay
    /// profile is set up.
    pub barangay_name: Option<String>,
    /// The pages this user may open, in sidebar order.
    pub menu: Vec<MenuEntry>,
}

/// A widget on the dashboard (M1-15). Decided in Rust by
/// `treasurer_core::widgets_for`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct WidgetEntry {
    /// The widget's key, which picks its component in the UI.
    pub key: String,
    /// The title shown above the widget.
    pub title: String,
}

/// The dashboard, as `get_dashboard` returns it (M1-15). It holds no
/// money and no records yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DashboardInfo {
    /// Today's date in the Philippines, `YYYY-MM-DD`.
    pub today: String,
    /// Today's date in words, for example `Friday, 18 December 2026`.
    pub today_label: String,
    /// The widgets this user sees, in dashboard order. Empty until later
    /// milestones add widgets.
    pub widgets: Vec<WidgetEntry>,
}

/// Why a command was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum CommandErrorKind {
    /// The database could not be opened at startup.
    DatabaseUnavailable,
    /// Nobody is signed in.
    NotSignedIn,
    /// The session ended (logged out, locked, timed out, replaced or
    /// deactivated). Log in again.
    SessionEnded,
    /// The password must be changed first.
    PasswordChangeRequired,
    /// The feature is off or not licensed.
    FeatureUnavailable,
    /// The role does not allow this.
    PermissionDenied,
    /// The audit log failed its tamper check, so nothing can be changed.
    ReadOnly,
    /// Anything else; the message says what.
    Failed,
}

/// A refused or failed command. The message is plain language for the
/// user and never holds a secret, a path or an internal detail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[error("{message}")]
pub struct CommandError {
    /// Why.
    pub kind: CommandErrorKind,
    /// What to tell the user.
    pub message: String,
}

impl CommandError {
    /// A refusal of `kind` with its standard message.
    pub fn new(kind: CommandErrorKind) -> Self {
        let message = match kind {
            CommandErrorKind::DatabaseUnavailable => {
                "The database is not open. Restart the app; if this continues, ask for help."
            }
            CommandErrorKind::NotSignedIn => "Log in first.",
            CommandErrorKind::SessionEnded => "Your session has ended. Log in again.",
            CommandErrorKind::PasswordChangeRequired => "Change your password first.",
            CommandErrorKind::FeatureUnavailable => {
                "This feature is not available with the current license and settings."
            }
            CommandErrorKind::PermissionDenied => "Your role does not allow this.",
            CommandErrorKind::ReadOnly => {
                "The audit log did not pass its tamper check, so nothing can be changed. \
                 Ask for help."
            }
            CommandErrorKind::Failed => "Something went wrong. Nothing was changed.",
        };
        Self {
            kind,
            message: message.to_owned(),
        }
    }
}

impl From<StorageError> for CommandError {
    fn from(error: StorageError) -> Self {
        let kind = match error {
            StorageError::PermissionDenied => CommandErrorKind::PermissionDenied,
            StorageError::SessionEnded => CommandErrorKind::SessionEnded,
            StorageError::AuditChainBroken => CommandErrorKind::ReadOnly,
            _ => CommandErrorKind::Failed,
        };
        // Storage messages are plain language and hold no secrets
        // (see error.rs).
        Self {
            kind,
            message: error.to_string(),
        }
    }
}

#[cfg(test)]
mod typescript {
    #![allow(clippy::unwrap_used, clippy::panic)]

    use std::path::PathBuf;

    use ts_rs::{Config, TS};

    use super::*;

    /// Set to 1 to rewrite the generated file instead of checking it.
    const UPDATE_ENV: &str = "BTD_UPDATE_TYPESCRIPT";

    fn generated() -> String {
        let config = Config::new().with_large_int("number");
        let declarations = [
            LoginRequest::decl(&config),
            ChangePasswordRequest::decl(&config),
            RecoveryResetRequest::decl(&config),
            RecoveryResetResponse::decl(&config),
            SetFeatureEnabledRequest::decl(&config),
            UserSummary::decl(&config),
            FeatureSummary::decl(&config),
            MenuEntry::decl(&config),
            SessionInfo::decl(&config),
            WidgetEntry::decl(&config),
            DashboardInfo::decl(&config),
            CommandErrorKind::decl(&config),
            CommandError::decl(&config),
        ];
        let mut text = String::from(
            "// Generated from crates/storage/src/commands/types.rs by a test. Do not edit.\n\
             // To update: BTD_UPDATE_TYPESCRIPT=1 cargo test -p treasurer-storage --lib typescript\n",
        );
        for declaration in declarations {
            text.push_str("\nexport ");
            text.push_str(&declaration);
            text.push('\n');
        }
        text
    }

    #[test]
    fn generated_typescript_is_up_to_date() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../src/lib/api/generated/commands.ts");
        let expected = generated();
        if std::env::var_os(UPDATE_ENV).is_some_and(|value| value == "1") {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, &expected).unwrap();
            return;
        }
        let committed = std::fs::read_to_string(&path)
            .unwrap_or_default()
            .replace("\r\n", "\n");
        if committed != expected {
            panic!(
                "src/lib/api/generated/commands.ts is out of date. Run: \
                 {UPDATE_ENV}=1 cargo test -p treasurer-storage --lib typescript"
            );
        }
    }
}

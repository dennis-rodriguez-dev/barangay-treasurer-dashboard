//! The command table (M1-08): every command the UI can call, with what it
//! needs. A command's access is written here only. A test checks that the
//! Tauri shell registers exactly these commands, and that the public list
//! does not grow without a test change.

use treasurer_core::{Feature, Permission};

use super::guard::{Access, CommandSpec};

/// Startup database status. Public: it is shown before anyone logs in, and
/// holds no records.
pub const GET_DATABASE_STATUS: CommandSpec = CommandSpec {
    name: "get_database_status",
    access: Access::Public,
    counts_as_activity: false,
    allowed_before_password_change: true,
};

/// Log in. Public by nature.
pub const LOGIN: CommandSpec = CommandSpec {
    name: "login",
    access: Access::Public,
    counts_as_activity: false,
    allowed_before_password_change: true,
};

/// Reset a forgotten Administrator password with the recovery code. Public
/// by nature: the Administrator cannot log in.
pub const RESET_PASSWORD_WITH_RECOVERY_CODE: CommandSpec = CommandSpec {
    name: "reset_password_with_recovery_code",
    access: Access::Public,
    counts_as_activity: false,
    allowed_before_password_change: true,
};

/// The signed-in session: user, permissions, features. Reading it is not
/// activity.
pub const GET_SESSION: CommandSpec = CommandSpec {
    name: "get_session",
    access: Access::SignedIn {
        feature: Feature::LocalPasswordSecurity,
    },
    counts_as_activity: false,
    allowed_before_password_change: true,
};

/// Log out.
pub const LOGOUT: CommandSpec = CommandSpec {
    name: "logout",
    access: Access::SignedIn {
        feature: Feature::LocalPasswordSecurity,
    },
    counts_as_activity: true,
    allowed_before_password_change: true,
};

/// Lock the screen (the lock button).
pub const LOCK: CommandSpec = CommandSpec {
    name: "lock",
    access: Access::SignedIn {
        feature: Feature::LocalPasswordSecurity,
    },
    counts_as_activity: true,
    allowed_before_password_change: true,
};

/// Change one's own password.
pub const CHANGE_PASSWORD: CommandSpec = CommandSpec {
    name: "change_password",
    access: Access::SignedIn {
        feature: Feature::LocalPasswordSecurity,
    },
    counts_as_activity: true,
    allowed_before_password_change: true,
};

/// Record real keyboard or mouse input in the UI, postponing the auto-lock
/// (M1-09, decision 0008). The UI calls it at most once a minute and never
/// from a timer. It reads and changes no data, so a user who must change
/// the password may run it while typing the new one.
pub const RECORD_ACTIVITY: CommandSpec = CommandSpec {
    name: "record_activity",
    access: Access::SignedIn {
        feature: Feature::LocalPasswordSecurity,
    },
    counts_as_activity: true,
    allowed_before_password_change: true,
};

/// The dashboard: today's date and the widgets this user sees (M1-15,
/// decision 0009). Opening or refreshing it is not activity, so a dashboard
/// left open still locks. It changes nothing, so it works in a read-only
/// session.
pub const GET_DASHBOARD: CommandSpec = CommandSpec {
    name: "get_dashboard",
    access: Access::Permitted {
        feature: Feature::DashboardOverview,
        permission: Permission::DashboardView,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Turn an optional feature on or off (system configuration).
pub const SET_FEATURE_ENABLED: CommandSpec = CommandSpec {
    name: "set_feature_enabled",
    access: Access::Permitted {
        feature: Feature::LicenseActivation,
        permission: Permission::SettingsManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Every command, in the order the shell registers them.
pub const COMMANDS: &[CommandSpec] = &[
    GET_DATABASE_STATUS,
    LOGIN,
    RESET_PASSWORD_WITH_RECOVERY_CODE,
    GET_SESSION,
    LOGOUT,
    LOCK,
    CHANGE_PASSWORD,
    RECORD_ACTIVITY,
    GET_DASHBOARD,
    SET_FEATURE_ENABLED,
];

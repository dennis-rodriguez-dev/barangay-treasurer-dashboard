//! The app's commands (M1-08, decision 0007): the only way the UI reaches
//! the services. Each function here is what one Tauri command calls, in one
//! line, so the rules are tested here by CI rather than in the shell.
//!
//! Every command is in the [`table`] and runs through the [`guard`]: session,
//! then feature, then permission, then the service. Calling these functions
//! directly, without the UI, is refused in exactly the same way.

pub mod guard;
pub mod table;
pub mod types;

use rusqlite::{Connection, OptionalExtension};
use treasurer_core::auth::Moment;
use treasurer_core::{
    Entitlements, Feature, format_iso_date, format_long_date, menu_for, ph_date_of, widgets_for,
};

pub use guard::{Access, CommandContext, CommandSpec, Guarded, PublicAccess};
pub use types::{
    ChangePasswordRequest, CommandError, CommandErrorKind, DashboardInfo, FeatureSummary,
    LoginRequest, MenuEntry, RecoveryResetRequest, RecoveryResetResponse, Secret, SessionInfo,
    SetFeatureEnabledRequest, UserSummary, WidgetEntry,
};

use crate::auth::{EndReason, Session};
use crate::features::load_entitlements;
use crate::users::User;

/// `login`: logs in and returns the session. Any open session is replaced.
pub fn login(
    context: &mut CommandContext,
    request: LoginRequest,
    now: Moment,
) -> Result<SessionInfo, CommandError> {
    context.run_public(&table::LOGIN, |access| {
        let database = access
            .database
            .ok_or_else(|| CommandError::new(CommandErrorKind::DatabaseUnavailable))?;
        let session = access.authenticator.login(
            database,
            &request.username,
            request.password.expose(),
            now,
        )?;
        let entitlements = load_entitlements(database.connection(), access.licensed)?;
        let info = session_info(
            database.connection(),
            &session,
            session.user(),
            &entitlements,
        )?;
        *access.session = Some(session);
        Ok(info)
    })
}

/// `reset_password_with_recovery_code`: sets a new password for an
/// Administrator with the printed recovery code, and returns the new code
/// to print. Does not log in.
pub fn reset_password_with_recovery_code(
    context: &mut CommandContext,
    request: RecoveryResetRequest,
    now: Moment,
) -> Result<RecoveryResetResponse, CommandError> {
    context.run_public(&table::RESET_PASSWORD_WITH_RECOVERY_CODE, |access| {
        let database = access
            .database
            .ok_or_else(|| CommandError::new(CommandErrorKind::DatabaseUnavailable))?;
        let code = access.authenticator.reset_with_recovery_code(
            database,
            &request.username,
            request.recovery_code.expose(),
            request.new_password.expose(),
            now,
        )?;
        Ok(RecoveryResetResponse {
            new_recovery_code: code.for_printing().to_string(),
        })
    })
}

/// `get_session`: who is signed in, their permissions and the features that
/// are on. Does not postpone the auto-lock.
pub fn get_session(context: &mut CommandContext, now: Moment) -> Result<SessionInfo, CommandError> {
    context.run(&table::GET_SESSION, now, |guarded| {
        session_info(
            guarded.database.connection(),
            guarded.session,
            &guarded.user,
            &guarded.entitlements,
        )
    })
}

/// `logout`: ends the session.
pub fn logout(context: &mut CommandContext, now: Moment) -> Result<(), CommandError> {
    context.run(&table::LOGOUT, now, |_| Ok(()))?;
    context.end_session(EndReason::Logout, now)
}

/// `lock`: ends the session as locked. Unlocking is a new login.
pub fn lock(context: &mut CommandContext, now: Moment) -> Result<(), CommandError> {
    context.run(&table::LOCK, now, |_| Ok(()))?;
    context.end_session(EndReason::Locked, now)
}

/// `change_password`: changes the signed-in user's own password.
pub fn change_password(
    context: &mut CommandContext,
    request: ChangePasswordRequest,
    now: Moment,
) -> Result<(), CommandError> {
    context.run(&table::CHANGE_PASSWORD, now, |guarded| {
        Ok(guarded.authenticator.change_password(
            guarded.database,
            guarded.session,
            request.current_password.expose(),
            request.new_password.expose(),
            now,
        )?)
    })
}

/// `record_activity`: real keyboard or mouse input in the UI. The guard
/// records it as activity, postponing the auto-lock; nothing else happens.
pub fn record_activity(context: &mut CommandContext, now: Moment) -> Result<(), CommandError> {
    context.run(&table::RECORD_ACTIVITY, now, |_| Ok(()))
}

/// `get_dashboard`: today's date in Philippine time and the widgets this
/// user sees (`dashboard.view`). Reads and changes no data, writes no audit
/// entry and does not postpone the auto-lock.
pub fn get_dashboard(
    context: &mut CommandContext,
    now: Moment,
) -> Result<DashboardInfo, CommandError> {
    context.run(&table::GET_DASHBOARD, now, |guarded| {
        let today = ph_date_of(now.utc);
        Ok(DashboardInfo {
            today: format_iso_date(today),
            today_label: format_long_date(today),
            widgets: widgets_for(guarded.user.role, &guarded.entitlements)
                .into_iter()
                .map(|widget| WidgetEntry {
                    key: widget.key().to_owned(),
                    title: widget.title().to_owned(),
                })
                .collect(),
        })
    })
}

/// `set_feature_enabled`: turns an optional feature on or off
/// (`settings.manage`).
pub fn set_feature_enabled(
    context: &mut CommandContext,
    request: SetFeatureEnabledRequest,
    now: Moment,
) -> Result<(), CommandError> {
    context.run(&table::SET_FEATURE_ENABLED, now, |guarded| {
        let feature = Feature::from_key(&request.feature_key).ok_or_else(|| CommandError {
            kind: CommandErrorKind::Failed,
            message: "This feature does not exist in this version of the app. Nothing was changed."
                .to_owned(),
        })?;
        Ok(crate::features::set_feature_enabled(
            guarded.database,
            &guarded.actor,
            guarded.licensed,
            feature,
            request.enabled,
            now.utc,
        )?)
    })
}

fn session_info(
    connection: &Connection,
    session: &Session,
    user: &User,
    entitlements: &Entitlements,
) -> Result<SessionInfo, CommandError> {
    let minutes = session.idle_timer().timeout().as_secs() / 60;
    Ok(SessionInfo {
        user: UserSummary {
            id: user.id,
            username: user.username.clone(),
            full_name: user.full_name.clone(),
            role: user.role.key().to_owned(),
            role_name: user.role.name().to_owned(),
        },
        permissions: user
            .role
            .permissions()
            .into_iter()
            .map(|permission| permission.key().to_owned())
            .collect(),
        features: entitlements
            .enabled()
            .into_iter()
            .map(|feature| FeatureSummary {
                key: feature.key().to_owned(),
                name: feature.name().to_owned(),
                switchable: feature.is_switchable(),
            })
            .collect(),
        read_only: session.is_read_only(),
        must_change_password: user.must_change_password,
        auto_lock_minutes: u32::try_from(minutes).unwrap_or(u32::MAX),
        barangay_name: barangay_name(connection)?,
        menu: menu_for(user.role, entitlements)
            .into_iter()
            .map(|page| MenuEntry {
                key: page.key().to_owned(),
                label: page.label().to_owned(),
            })
            .collect(),
    })
}

/// The barangay's name from the profile, or `None` before it is set up.
fn barangay_name(connection: &Connection) -> Result<Option<String>, CommandError> {
    let name: Option<String> = connection
        .query_row(
            "SELECT barangay_name FROM barangay_profile WHERE id = 1",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(crate::error::StorageError::from)?;
    Ok(name)
}

// Generated from crates/storage/src/commands/types.rs by a test. Do not edit.
// To update: BTD_UPDATE_TYPESCRIPT=1 cargo test -p treasurer-storage --lib typescript

export type LoginRequest = { 
/**
 * The username (not case-sensitive).
 */
username: string, 
/**
 * The password.
 */
password: string, };

export type ChangePasswordRequest = { 
/**
 * The current password.
 */
currentPassword: string, 
/**
 * The new password.
 */
newPassword: string, };

export type RecoveryResetRequest = { 
/**
 * The Administrator's username.
 */
username: string, 
/**
 * The printed recovery code.
 */
recoveryCode: string, 
/**
 * The new password.
 */
newPassword: string, };

export type RecoveryResetResponse = { 
/**
 * The new code as printed, `XXXXX-XXXXX-XXXXX-XXXXX`.
 */
newRecoveryCode: string, };

export type SetFeatureEnabledRequest = { 
/**
 * The feature key, `module.feature`.
 */
featureKey: string, 
/**
 * `true` to turn it on.
 */
enabled: boolean, };

export type UserSummary = { 
/**
 * The user's id.
 */
id: number, 
/**
 * The username.
 */
username: string, 
/**
 * The full name.
 */
fullName: string, 
/**
 * The role key, for example `treasurer`.
 */
role: string, 
/**
 * The role's name, for example `Treasurer`.
 */
roleName: string, };

export type FeatureSummary = { 
/**
 * The key, `module.feature`.
 */
key: string, 
/**
 * The requirement's name.
 */
name: string, 
/**
 * `true` if it can be switched off locally.
 */
switchable: boolean, };

export type MenuEntry = { 
/**
 * The page's route key, for example `dashboard`.
 */
key: string, 
/**
 * The label shown in the sidebar.
 */
label: string, };

export type SessionInfo = { 
/**
 * Who is signed in.
 */
user: UserSummary, 
/**
 * The role's permission keys, `module.action`.
 */
permissions: Array<string>, 
/**
 * The features that are on.
 */
features: Array<FeatureSummary>, 
/**
 * `true` while the audit log failed its tamper check: records can be
 * viewed, nothing can be changed.
 */
readOnly: boolean, 
/**
 * `true` if the password must be changed before anything else.
 */
mustChangePassword: boolean, 
/**
 * Minutes of inactivity before the auto-lock.
 */
autoLockMinutes: number, 
/**
 * The barangay's name for the header, or `null` until the barangay
 * profile is set up.
 */
barangayName: string | null, 
/**
 * The pages this user may open, in sidebar order.
 */
menu: Array<MenuEntry>, };

export type WidgetEntry = { 
/**
 * The widget's key, which picks its component in the UI.
 */
key: string, 
/**
 * The title shown above the widget.
 */
title: string, };

export type DashboardInfo = { 
/**
 * Today's date in the Philippines, `YYYY-MM-DD`.
 */
today: string, 
/**
 * Today's date in words, for example `Friday, 18 December 2026`.
 */
todayLabel: string, 
/**
 * The widgets this user sees, in dashboard order. Empty until later
 * milestones add widgets.
 */
widgets: Array<WidgetEntry>, };

export type CommandErrorKind = "databaseUnavailable" | "notSignedIn" | "sessionEnded" | "passwordChangeRequired" | "featureUnavailable" | "permissionDenied" | "readOnly" | "failed";

export type CommandError = { 
/**
 * Why.
 */
kind: CommandErrorKind, 
/**
 * What to tell the user.
 */
message: string, };

//! Lockout after failed logins (M1-05, decision 0006).
//!
//! Five failures in a row lock the account for five minutes. A successful
//! login resets the count. While locked, the password is not checked at all.
//! These are fixed rules from the approved plan, not settings.
//!
//! The functions take the current time as an argument, so tests never sleep
//! and the rules do not depend on where the time comes from.

use chrono::{DateTime, TimeDelta, Utc};

/// Failures in a row that lock an account.
pub const MAX_FAILED_ATTEMPTS: u32 = 5;

/// How long a locked account stays locked, in minutes.
pub const LOCKOUT_MINUTES: i64 = 5;

/// How long a locked account stays locked.
pub const LOCKOUT_DURATION: TimeDelta = TimeDelta::minutes(LOCKOUT_MINUTES);

/// Whether an account can try to log in now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockState {
    /// Not locked: the password is checked.
    Open,
    /// Locked until this time: the password is not checked.
    LockedUntil(DateTime<Utc>),
}

/// The lock state at `now` for an account whose stored lock ends at
/// `locked_until`.
///
/// A lock is never honoured for longer than [`LOCKOUT_DURATION`] from `now`,
/// so a PC clock that was wrong (or set forward) when the lock was written
/// cannot keep an account locked for days.
pub fn lock_state(locked_until: Option<DateTime<Utc>>, now: DateTime<Utc>) -> LockState {
    match locked_until {
        Some(until) if until > now => LockState::LockedUntil(until.min(now + LOCKOUT_DURATION)),
        _ => LockState::Open,
    }
}

/// What to store after a failed attempt on an account that was [`LockState::Open`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FailureOutcome {
    /// Which failure in a row this was, 1 to [`MAX_FAILED_ATTEMPTS`]. For
    /// the audit entry.
    pub attempt: u32,
    /// The value to store in `users.failed_attempts`. Back to 0 when the
    /// account locks, so it gets five fresh attempts after the lock ends.
    pub stored_failed_attempts: u32,
    /// Set when this failure locks the account.
    pub locked_until: Option<DateTime<Utc>>,
}

/// The outcome of a failed attempt, given the failures stored before it.
pub fn record_failure(stored_failed_attempts: u32, now: DateTime<Utc>) -> FailureOutcome {
    let attempt = stored_failed_attempts
        .saturating_add(1)
        .min(MAX_FAILED_ATTEMPTS);
    if attempt >= MAX_FAILED_ATTEMPTS {
        FailureOutcome {
            attempt,
            stored_failed_attempts: 0,
            locked_until: Some(now + LOCKOUT_DURATION),
        }
    } else {
        FailureOutcome {
            attempt,
            stored_failed_attempts: attempt,
            locked_until: None,
        }
    }
}

/// Whole minutes left on a lock, rounded up, at least 1. For the message
/// shown to the user.
pub fn minutes_left(until: DateTime<Utc>, now: DateTime<Utc>) -> i64 {
    let seconds = (until - now).num_seconds().max(1);
    (seconds + 59) / 60
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(minute: u32, second: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 12, 1, minute, second)
            .single()
            .unwrap_or_default()
    }

    #[test]
    fn four_failures_do_not_lock_and_the_fifth_does() {
        let now = at(0, 0);
        let mut stored = 0;
        for expected in 1..=4 {
            let outcome = record_failure(stored, now);
            assert_eq!(outcome.attempt, expected);
            assert_eq!(outcome.locked_until, None);
            stored = outcome.stored_failed_attempts;
        }
        let fifth = record_failure(stored, now);
        assert_eq!(fifth.attempt, 5);
        assert_eq!(fifth.locked_until, Some(at(5, 0)));
        assert_eq!(
            fifth.stored_failed_attempts, 0,
            "fresh attempts after the lock"
        );
    }

    #[test]
    fn locked_for_five_minutes_then_open() {
        let until = Some(at(5, 0));
        assert_eq!(
            lock_state(until, at(0, 0)),
            LockState::LockedUntil(at(5, 0))
        );
        assert_eq!(
            lock_state(until, at(4, 59)),
            LockState::LockedUntil(at(5, 0))
        );
        assert_eq!(lock_state(until, at(5, 0)), LockState::Open);
        assert_eq!(lock_state(None, at(0, 0)), LockState::Open);
    }

    #[test]
    fn a_lock_set_far_ahead_is_capped_at_five_minutes() {
        let far = Utc.with_ymd_and_hms(2027, 6, 1, 0, 0, 0).single();
        assert_eq!(lock_state(far, at(0, 0)), LockState::LockedUntil(at(5, 0)));
    }

    #[test]
    fn minutes_left_rounds_up() {
        assert_eq!(minutes_left(at(5, 0), at(0, 0)), 5);
        assert_eq!(minutes_left(at(5, 0), at(0, 1)), 5);
        assert_eq!(minutes_left(at(5, 0), at(4, 1)), 1);
        assert_eq!(minutes_left(at(5, 0), at(5, 0)), 1);
    }

    #[test]
    fn an_impossible_stored_count_still_locks() {
        let outcome = record_failure(u32::MAX, at(0, 0));
        assert_eq!(outcome.attempt, MAX_FAILED_ATTEMPTS);
        assert!(outcome.locked_until.is_some());
    }
}

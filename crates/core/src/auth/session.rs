//! Session tokens and inactivity auto-lock (M1-05, decision 0006).
//!
//! A session is identified by 32 random bytes. Only the SHA-256 hash of the
//! token is stored (`sessions.id`); the token itself stays in the app's
//! memory and is wiped when dropped. Idle time is measured with a monotonic
//! clock ([`Instant`]), so changing the PC's clock cannot keep a session open.

use std::fmt;
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::error::{CoreError, CoreResult};

/// `settings` key for the auto-lock time in minutes (edited in M1-10).
pub const AUTO_LOCK_SETTING: &str = "security.auto_lock_minutes";

/// Auto-lock after this many idle minutes unless the setting says otherwise.
pub const DEFAULT_AUTO_LOCK_MINUTES: u32 = 10;

/// Shortest auto-lock time the setting accepts.
pub const MIN_AUTO_LOCK_MINUTES: u32 = 1;

/// Longest auto-lock time the setting accepts.
pub const MAX_AUTO_LOCK_MINUTES: u32 = 60;

/// Reads the auto-lock setting. A missing or invalid value gives the
/// default, so a damaged setting can never switch auto-lock off.
pub fn auto_lock_minutes(setting: Option<&str>) -> u32 {
    setting
        .and_then(|text| text.trim().parse::<u32>().ok())
        .filter(|minutes| (MIN_AUTO_LOCK_MINUTES..=MAX_AUTO_LOCK_MINUTES).contains(minutes))
        .unwrap_or(DEFAULT_AUTO_LOCK_MINUTES)
}

/// One point in time, on both clocks: UTC for what is stored, monotonic for
/// idle time. Passed in so tests can control time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    /// Wall-clock time, stored in the database and the audit log.
    pub utc: DateTime<Utc>,
    /// Monotonic time, for idle time only.
    pub instant: Instant,
}

impl Moment {
    /// The current time.
    pub fn now() -> Self {
        Self {
            utc: Utc::now(),
            instant: Instant::now(),
        }
    }

    /// This moment plus `elapsed`, on both clocks. For tests.
    pub fn later(self, elapsed: Duration) -> Self {
        Self {
            utc: self.utc + chrono::TimeDelta::from_std(elapsed).unwrap_or(chrono::TimeDelta::MAX),
            instant: self.instant + elapsed,
        }
    }
}

/// A random session token. Wiped from memory when dropped; never shown by
/// `Debug`.
pub struct SessionToken(Zeroizing<[u8; 32]>);

impl SessionToken {
    /// A new random token.
    pub fn generate() -> CoreResult<Self> {
        let mut bytes = Zeroizing::new([0u8; 32]);
        getrandom::fill(bytes.as_mut()).map_err(|_| CoreError::RandomUnavailable)?;
        Ok(Self(bytes))
    }

    /// SHA-256 of the token as 64 lowercase hex characters: the session id
    /// stored in the database.
    pub fn id(&self) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        Sha256::digest(self.0.as_ref())
            .iter()
            .flat_map(|byte| {
                [
                    char::from(HEX[usize::from(byte >> 4)]),
                    char::from(HEX[usize::from(byte & 0x0f)]),
                ]
            })
            .collect()
    }
}

impl fmt::Debug for SessionToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SessionToken(<hidden>)")
    }
}

/// Tracks idle time for the auto-lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdleTimer {
    last_activity: Moment,
    timeout: Duration,
}

impl IdleTimer {
    /// Starts at `now` with an auto-lock of `minutes`.
    pub fn new(now: Moment, minutes: u32) -> Self {
        Self {
            last_activity: now,
            timeout: Duration::from_secs(u64::from(minutes) * 60),
        }
    }

    /// Records activity (a command, a key press, a click) at `now`, unless
    /// the session already timed out: an expired session cannot be revived.
    pub fn touch(&mut self, now: Moment) {
        if !self.is_expired(now) && now.instant > self.last_activity.instant {
            self.last_activity = now;
        }
    }

    /// `true` once the session has been idle for the auto-lock time.
    pub fn is_expired(&self, now: Moment) -> bool {
        now.instant
            .saturating_duration_since(self.last_activity.instant)
            >= self.timeout
    }

    /// The last recorded activity.
    pub fn last_activity(&self) -> Moment {
        self.last_activity
    }

    /// The auto-lock time.
    pub fn timeout(&self) -> Duration {
        self.timeout
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setting_defaults_to_10_minutes_and_rejects_bad_values() {
        assert_eq!(auto_lock_minutes(None), 10);
        assert_eq!(auto_lock_minutes(Some("15")), 15);
        assert_eq!(auto_lock_minutes(Some(" 1 ")), 1);
        assert_eq!(auto_lock_minutes(Some("60")), 60);
        for bad in ["0", "61", "-5", "ten", "", "9999999999"] {
            assert_eq!(auto_lock_minutes(Some(bad)), 10, "{bad}");
        }
    }

    #[test]
    fn tokens_are_random_and_only_their_hash_is_the_id() {
        let a = SessionToken::generate().unwrap();
        let b = SessionToken::generate().unwrap();
        let id = a.id();
        assert_eq!(id.len(), 64);
        assert!(
            id.bytes()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );
        assert_eq!(a.id(), id, "the same token gives the same id");
        assert_ne!(b.id(), id);
        assert_eq!(format!("{a:?}"), "SessionToken(<hidden>)");
    }

    #[test]
    fn idle_for_the_timeout_expires_and_activity_postpones_it() {
        let start = Moment::now();
        let mut timer = IdleTimer::new(start, 10);
        assert!(!timer.is_expired(start.later(Duration::from_secs(599))));
        timer.touch(start.later(Duration::from_secs(300)));
        assert!(!timer.is_expired(start.later(Duration::from_secs(899))));
        assert!(timer.is_expired(start.later(Duration::from_secs(900))));
    }

    #[test]
    fn an_expired_session_cannot_be_touched_back_to_life() {
        let start = Moment::now();
        let mut timer = IdleTimer::new(start, 1);
        let late = start.later(Duration::from_secs(61));
        timer.touch(late);
        assert!(timer.is_expired(late));
        assert_eq!(timer.last_activity(), start);
    }

    #[test]
    fn the_wall_clock_does_not_matter_for_idle_time() {
        let start = Moment::now();
        let timer = IdleTimer::new(start, 10);
        // Clock moved back a day, but only one second really passed.
        let now = Moment {
            utc: start.utc - chrono::TimeDelta::days(1),
            instant: start.instant + Duration::from_secs(1),
        };
        assert!(!timer.is_expired(now));
    }
}

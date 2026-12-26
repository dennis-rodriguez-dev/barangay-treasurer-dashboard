//! Argon2id hashing of passwords and recovery codes (M1-05, decision 0006).
//!
//! Every hash is a standard PHC string,
//! `$argon2id$v=19$m=<KiB>,t=<passes>,p=<lanes>$<salt>$<hash>`, with a random
//! 16-byte salt. The parameters travel with the hash, so they can be raised
//! later: old hashes still verify, and [`CredentialHasher::needs_upgrade`]
//! tells the login service to re-hash with the current cost.

use argon2::password_hash::phc::PasswordHash;
use argon2::{ARGON2ID_IDENT, Algorithm, Argon2, Params, PasswordHasher, Version};

use crate::error::{CoreError, CoreResult};

/// Fewest characters in a password (approved planning document).
pub const MIN_PASSWORD_CHARS: usize = 8;

/// Most characters in a password. Only a technical limit, so a huge input
/// cannot be used to keep the PC busy.
pub const MAX_PASSWORD_CHARS: usize = 128;

/// Bytes of random salt per hash.
const SALT_BYTES: usize = 16;

/// Bytes of hash output.
const OUTPUT_BYTES: usize = 32;

/// Largest cost accepted from a stored hash, so a hash edited outside the
/// app cannot make a login use gigabytes of memory or run for minutes.
const MAX_STORED_MEMORY_KIB: u32 = 1024 * 1024;
const MAX_STORED_ITERATIONS: u32 = 64;
const MAX_STORED_PARALLELISM: u32 = 8;

/// The Argon2id cost: memory, passes and lanes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HashCost {
    /// Memory in KiB.
    pub memory_kib: u32,
    /// Number of passes over the memory.
    pub iterations: u32,
    /// Number of lanes. Kept at 1 so the time is predictable on any PC.
    pub parallelism: u32,
}

impl HashCost {
    /// The cost used by the app: 64 MiB, 1 pass, 1 lane. Measured at about
    /// 0.46 s on the developer's Windows PC (decision 0006). Above the OWASP
    /// minimum for Argon2id (46 MiB, 1 pass, 1 lane). 64 MiB is safe on a
    /// 4 GB office PC because only one hash runs at a time.
    pub const STANDARD: HashCost = HashCost {
        memory_kib: 64 * 1024,
        iterations: 1,
        parallelism: 1,
    };

    /// The cost of a backup key: 64 MiB, 3 passes, 1 lane, about three times
    /// a login (decision 0019). Paid once per backup.
    pub const BACKUP: HashCost = HashCost {
        memory_kib: 64 * 1024,
        iterations: 3,
        parallelism: 1,
    };

    /// The OWASP Password Storage Cheat Sheet's minimum Argon2id cost with
    /// one pass: 46 MiB. [`Self::STANDARD`] must never go below it.
    pub const OWASP_MINIMUM_ONE_PASS: HashCost = HashCost {
        memory_kib: 47_104,
        iterations: 1,
        parallelism: 1,
    };

    /// A deliberately weak cost for automated tests only, so the test suite
    /// stays fast. Never used by the app.
    pub const FAST_FOR_TESTS: HashCost = HashCost {
        memory_kib: 256,
        iterations: 1,
        parallelism: 1,
    };

    pub(super) fn params(self) -> CoreResult<Params> {
        Params::new(
            self.memory_kib,
            self.iterations,
            self.parallelism,
            Some(OUTPUT_BYTES),
        )
        .map_err(|_| CoreError::CredentialHashUnusable)
    }
}

/// Hashes and verifies passwords and recovery codes with Argon2id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CredentialHasher {
    cost: HashCost,
}

impl CredentialHasher {
    /// The hasher the app uses ([`HashCost::STANDARD`]).
    pub const fn standard() -> Self {
        Self::with_cost(HashCost::STANDARD)
    }

    /// A hasher with another cost: for tests and the timing example.
    pub const fn with_cost(cost: HashCost) -> Self {
        Self { cost }
    }

    /// The cost new hashes are made with.
    pub const fn cost(&self) -> HashCost {
        self.cost
    }

    /// Hashes `secret` with a new random salt and returns the PHC string.
    pub fn hash(&self, secret: &str) -> CoreResult<String> {
        let mut salt = [0u8; SALT_BYTES];
        getrandom::fill(&mut salt).map_err(|_| CoreError::RandomUnavailable)?;
        let hash = argon2(self.cost.params()?)
            .hash_password_with_salt(secret.as_bytes(), &salt)
            .map_err(|_| CoreError::CredentialHashUnusable)?;
        Ok(hash.to_string())
    }

    /// `Ok(true)` if `secret` matches the stored hash, `Ok(false)` if it
    /// does not. The comparison is constant-time. An unreadable stored hash,
    /// or one whose cost is beyond the app's limits, is an error.
    pub fn verify(&self, secret: &str, stored: &str) -> CoreResult<bool> {
        let parsed = parse(stored)?;
        let params = Params::try_from(&parsed).map_err(|_| CoreError::CredentialHashUnusable)?;
        if params.m_cost() > MAX_STORED_MEMORY_KIB
            || params.t_cost() > MAX_STORED_ITERATIONS
            || params.p_cost() > MAX_STORED_PARALLELISM
        {
            return Err(CoreError::CredentialHashUnusable);
        }
        use argon2::PasswordVerifier;
        match argon2(params).verify_password(secret.as_bytes(), &parsed) {
            Ok(()) => Ok(true),
            Err(argon2::password_hash::Error::PasswordInvalid) => Ok(false),
            Err(_) => Err(CoreError::CredentialHashUnusable),
        }
    }

    /// Does the same work as a verification and throws the result away.
    /// Used for an unknown username, so its answer takes as long as a wrong
    /// password and nobody can learn which usernames exist from the timing.
    pub fn spend_equal_time(&self, secret: &str) {
        let _ = self.hash(secret);
    }

    /// `true` if `stored` was made with a different algorithm or cost than
    /// this hasher uses now, so it should be re-hashed after a successful
    /// verification.
    pub fn needs_upgrade(&self, stored: &str) -> bool {
        let Ok(parsed) = parse(stored) else {
            return true;
        };
        let Ok(params) = Params::try_from(&parsed) else {
            return true;
        };
        parsed.algorithm.as_str() != ARGON2ID_IDENT.as_str()
            || params.m_cost() != self.cost.memory_kib
            || params.t_cost() != self.cost.iterations
            || params.p_cost() != self.cost.parallelism
    }
}

pub(super) fn argon2(params: Params) -> Argon2<'static> {
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
}

fn parse(stored: &str) -> CoreResult<PasswordHash> {
    let parsed = PasswordHash::new(stored).map_err(|_| CoreError::CredentialHashUnusable)?;
    if parsed.algorithm.as_str() != ARGON2ID_IDENT.as_str() {
        return Err(CoreError::CredentialHashUnusable);
    }
    Ok(parsed)
}

/// Checks a new password against the rules: at least
/// [`MIN_PASSWORD_CHARS`] and at most [`MAX_PASSWORD_CHARS`] characters. No
/// complexity rules (approved planning document); the strength meter is in
/// the UI.
pub fn check_new_password(password: &str) -> CoreResult<()> {
    let chars = password.chars().count();
    if chars < MIN_PASSWORD_CHARS {
        return Err(CoreError::PasswordTooShort {
            min: MIN_PASSWORD_CHARS,
        });
    }
    if chars > MAX_PASSWORD_CHARS {
        return Err(CoreError::PasswordTooLong {
            max: MAX_PASSWORD_CHARS,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAST: CredentialHasher = CredentialHasher::with_cost(HashCost::FAST_FOR_TESTS);

    #[test]
    fn a_hash_verifies_only_its_own_password() {
        let hash = FAST.hash("correct horse battery").unwrap();
        assert_eq!(FAST.verify("correct horse battery", &hash), Ok(true));
        assert_eq!(FAST.verify("correct horse batterY", &hash), Ok(false));
        assert_eq!(FAST.verify("", &hash), Ok(false));
    }

    #[test]
    fn the_salt_differs_every_time() {
        let a = FAST.hash("same password").unwrap();
        let b = FAST.hash("same password").unwrap();
        assert_ne!(a, b);
        assert_eq!(FAST.verify("same password", &a), Ok(true));
        assert_eq!(FAST.verify("same password", &b), Ok(true));
    }

    #[test]
    fn the_hash_is_a_phc_string_with_its_parameters() {
        let hash = FAST.hash("synthetic password").unwrap();
        assert!(hash.starts_with("$argon2id$v=19$m=256,t=1,p=1$"), "{hash}");
        assert!(!hash.contains("synthetic"));
    }

    #[test]
    fn the_standard_cost_is_argon2id_64_mib_1_pass_1_lane() {
        let hash = CredentialHasher::standard()
            .hash("synthetic password")
            .unwrap();
        assert!(
            hash.starts_with("$argon2id$v=19$m=65536,t=1,p=1$"),
            "{hash}"
        );
        assert_eq!(
            CredentialHasher::standard().verify("synthetic password", &hash),
            Ok(true)
        );
    }

    #[test]
    fn the_standard_cost_is_at_least_the_owasp_minimum() {
        let standard = HashCost::STANDARD;
        let minimum = HashCost::OWASP_MINIMUM_ONE_PASS;
        assert!(standard.memory_kib >= minimum.memory_kib);
        assert!(standard.iterations >= minimum.iterations);
        assert_eq!(standard.parallelism, 1);
    }

    #[test]
    fn a_hash_with_an_older_cost_still_verifies_and_needs_an_upgrade() {
        let old = FAST.hash("synthetic password").unwrap();
        let current = CredentialHasher::with_cost(HashCost {
            memory_kib: 512,
            iterations: 2,
            parallelism: 1,
        });
        assert_eq!(current.verify("synthetic password", &old), Ok(true));
        assert!(current.needs_upgrade(&old));
        assert!(!FAST.needs_upgrade(&old));
    }

    #[test]
    fn unreadable_or_foreign_hashes_are_errors_not_matches() {
        for stored in [
            "",
            "not a hash",
            "$argon2i$v=19$m=256,t=1,p=1$c29tZXNhbHQ$aGFzaGhhc2hoYXNoaGFzaA",
            "$argon2id$v=19$m=99999999,t=1,p=1$c29tZXNhbHRzYWx0$aGFzaGhhc2hoYXNoaGFzaGhhc2hoYXNoaGFzaGhhc2g",
        ] {
            assert_eq!(
                FAST.verify("anything", stored),
                Err(CoreError::CredentialHashUnusable),
                "{stored}"
            );
        }
    }

    #[test]
    fn password_length_rules() {
        assert_eq!(
            check_new_password("1234567"),
            Err(CoreError::PasswordTooShort { min: 8 })
        );
        assert_eq!(check_new_password("12345678"), Ok(()));
        // Characters, not bytes: eight letters with tildes are enough.
        assert_eq!(check_new_password("ññññññññ"), Ok(()));
        assert_eq!(check_new_password(&"x".repeat(128)), Ok(()));
        assert_eq!(
            check_new_password(&"x".repeat(129)),
            Err(CoreError::PasswordTooLong { max: 128 })
        );
        // No complexity rules.
        assert_eq!(check_new_password("aaaaaaaa"), Ok(()));
    }
}

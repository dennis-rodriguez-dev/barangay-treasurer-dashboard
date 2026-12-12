//! Measures how long the app's Argon2id password hash takes on this PC
//! (M1-05, the one manual check for PR group 1).
//!
//! ```powershell
//! cargo run --release -p treasurer-core --example argon2_timing
//! ```
//!
//! It hashes a made-up password in memory and prints the times. It does not
//! open any database, does not read Windows Credential Manager and does not
//! start the app, so the real development database and key cannot be
//! affected. Paste the output into the pull request.

use std::time::{Duration, Instant};

use treasurer_core::auth::{CredentialHasher, HashCost};

const RUNS: u32 = 5;
const TARGET: Duration = Duration::from_millis(500);
const ACCEPTED_LOW: Duration = Duration::from_millis(400);
const ACCEPTED_HIGH: Duration = Duration::from_millis(700);

fn main() {
    if cfg!(debug_assertions) {
        println!("Note: this is a debug build. Run with --release for a real measurement.\n");
    }
    let hasher = CredentialHasher::standard();
    let HashCost {
        memory_kib,
        iterations,
        parallelism,
    } = hasher.cost();
    println!(
        "Argon2id parameters: memory {} MiB, {iterations} passes, {parallelism} lane(s)",
        memory_kib / 1024
    );
    println!(
        "Logical processors: {}",
        std::thread::available_parallelism().map_or(0, usize::from)
    );

    let password = "synthetic-timing-password";
    let stored = match hasher.hash(password) {
        Ok(stored) => stored,
        Err(error) => {
            println!("FAIL: hashing failed: {error}");
            std::process::exit(1);
        }
    };

    let mut times = Vec::new();
    for run in 1..=RUNS {
        let started = Instant::now();
        let matched = hasher.verify(password, &stored);
        let elapsed = started.elapsed();
        if matched != Ok(true) {
            println!("FAIL: verification did not match");
            std::process::exit(1);
        }
        println!("Run {run}: {} ms", elapsed.as_millis());
        times.push(elapsed);
    }
    times.sort();
    let median = times[times.len() / 2];
    println!(
        "Median: {} ms (target about {} ms, accepted {} to {} ms)",
        median.as_millis(),
        TARGET.as_millis(),
        ACCEPTED_LOW.as_millis(),
        ACCEPTED_HIGH.as_millis()
    );
    // Time grows in proportion to the number of passes at a fixed memory
    // size, so this gives the passes that land nearest the target.
    let per_pass = median.as_micros() / u128::from(iterations.max(1));
    let suggested = (TARGET.as_micros() + per_pass / 2)
        .checked_div(per_pass)
        .unwrap_or(1)
        .max(1);
    println!(
        "Suggested passes at {} MiB for about {} ms: {suggested} (about {} ms)",
        memory_kib / 1024,
        TARGET.as_millis(),
        per_pass * suggested / 1000
    );
    if (ACCEPTED_LOW..=ACCEPTED_HIGH).contains(&median) {
        println!("RESULT: PASS");
    } else {
        println!(
            "RESULT: OUTSIDE RANGE. The passes will be set from the suggestion above; \
             nothing is wrong with your PC."
        );
    }
}

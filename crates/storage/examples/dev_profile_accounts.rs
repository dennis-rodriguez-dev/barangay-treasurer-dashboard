//! Synthetic accounts for a disposable development profile (M1-09,
//! decision 0008). For manual checks only, before the setup wizard (M1-14)
//! and the users screen (M1-13) exist.
//!
//! ```powershell
//! cargo run -p treasurer-storage --example dev_profile_accounts -- check
//! ```
//!
//! It creates four accounts, one per role, in the profile's throwaway
//! database (`%TEMP%\btd-dev-profiles\<name>\treasurer.db`, key
//! `ph.dennisrodriguez.barangaytreasurer/dev-profile-<name>`), and prints
//! their random passwords and the Administrator's recovery code. The data is
//! synthetic and lives only in the profile.
//!
//! Safety:
//! - It takes only a profile name. The folder and key come from
//!   [`DevProfile`], so it can never reach the real database or its key.
//! - It opens the database only through `Database::open_or_create`, runs the
//!   shipped migrations with their safety copy, and writes through the
//!   normal audited services.
//! - It refuses if the profile already has an Administrator, so it never
//!   adds accounts to a database that has some.
//! - It is a Cargo example: it is not part of the app or the installer.
//!   Windows only, because the profile's key is in Credential Manager.

use std::process::ExitCode;

use treasurer_core::Role;
use treasurer_core::auth::CredentialHasher;
use treasurer_storage::users::{create_first_administrator, create_user};
use treasurer_storage::{
    Actor, CredentialStoreKeyProvider, DATABASE_FILE_NAME, Database, DevProfile, Migrator, NewUser,
    SAFETY_COPY_FOLDER,
};
use zeroize::Zeroizing;

/// Letters and digits that are hard to confuse when read off a screen.
const ALPHABET: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
const PASSWORD_CHARS: usize = 14;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.as_slice() {
        [name] => run(name),
        _ => Err("usage: dev_profile_accounts <profile name>".into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("FAIL: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(name: &str) -> Result<(), String> {
    let profile = DevProfile::parse(name).map_err(|error| error.to_string())?;
    let keys = CredentialStoreKeyProvider::windows_with_target(&profile.credential_target())
        .map_err(|error| error.to_string())?;
    let folder = profile.data_folder(&std::env::temp_dir());
    std::fs::create_dir_all(&folder).map_err(|error| format!("profile folder: {error}"))?;

    let mut database = Database::open_or_create(&folder.join(DATABASE_FILE_NAME), &keys)
        .map_err(|error| error.to_string())?
        .database;
    Migrator::shipped()
        .run(&mut database, &folder.join(SAFETY_COPY_FOLDER))
        .map_err(|error| error.to_string())?;
    database
        .verify_audit_chain()
        .map_err(|error| error.to_string())?;

    let hasher = CredentialHasher::standard();
    let admin_password = password()?;
    let created = create_first_administrator(
        &mut database,
        &hasher,
        "admin",
        "Synthetic Administrator",
        &admin_password,
    )
    .map_err(|error| {
        format!("{error} This profile already has accounts; run windows-check.ps1 without -Keep.")
    })?;
    let admin = Actor {
        user_id: created.user.id,
        role: Role::Administrator,
    };

    println!(
        "Disposable profile '{}': synthetic accounts",
        profile.name()
    );
    println!();
    println!("  {:<10} {:<15} password", "username", "role");
    println!(
        "  {:<10} {:<15} {}",
        "admin", "Administrator", *admin_password
    );
    for (username, full_name, role) in [
        ("treasurer", "Synthetic Treasurer", Role::Treasurer),
        ("encoder", "Synthetic Encoder", Role::Encoder),
        ("viewer", "Synthetic Viewer", Role::Viewer),
    ] {
        let typed = password()?;
        create_user(
            &mut database,
            &hasher,
            &admin,
            &NewUser {
                username,
                full_name,
                role,
                password: &typed,
            },
        )
        .map_err(|error| error.to_string())?;
        println!("  {:<10} {:<15} {}", username, role.name(), *typed);
    }
    println!();
    if let Some(code) = created.recovery_code {
        println!("  Administrator recovery code: {}", *code.for_printing());
    }
    println!();
    println!("  The treasurer, encoder and viewer must change their password at first login.");
    Ok(())
}

/// A random synthetic password.
fn password() -> Result<Zeroizing<String>, String> {
    let mut bytes = Zeroizing::new([0_u8; PASSWORD_CHARS]);
    getrandom::fill(bytes.as_mut()).map_err(|_| "no random numbers available".to_owned())?;
    let text: String = bytes
        .iter()
        .map(|byte| {
            let index = usize::from(*byte) % ALPHABET.len();
            char::from(ALPHABET.get(index).copied().unwrap_or(b'a'))
        })
        .collect();
    Ok(Zeroizing::new(text))
}

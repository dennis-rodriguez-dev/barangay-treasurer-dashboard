//! Development license issuer (M1-07, decision 0007). Development only: it
//! never makes a commercial license, and commercial issuing is Milestone 9.
//!
//! ```powershell
//! # 1. Make a development key pair in a folder OUTSIDE the repository.
//! cargo run -p treasurer-core --example dev_license -- new-key $env:USERPROFILE\.barangay-treasurer-dev
//! # 2. Sign a development license with it (printed to the screen).
//! cargo run -p treasurer-core --example dev_license -- sign $env:USERPROFILE\.barangay-treasurer-dev "Synthetic test barangay" [YYYY-MM-DD expiry]
//! ```
//!
//! The key folder must be outside the repository, so the private key can
//! never be committed. An existing key is never overwritten. The app only
//! accepts licenses signed with the development key built into it
//! (`DEVELOPMENT_PUBLIC_KEY_HEX`); a new key pair needs that constant and
//! the built-in license replaced in a pull request.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use treasurer_core::Edition;
use treasurer_core::dates::{parse_iso_date, today_ph};
use treasurer_core::license::{DevelopmentSigningKey, LicenseDraft};
use zeroize::Zeroizing;

const KEY_FILE: &str = "development-signing.key";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["new-key", folder] => new_key(Path::new(folder)),
        ["sign", folder, licensee] => sign(Path::new(folder), licensee, None),
        ["sign", folder, licensee, expires] => sign(Path::new(folder), licensee, Some(expires)),
        _ => Err("usage: dev_license new-key <folder> | sign <folder> <licensee> [expiry]".into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("FAIL: {message}");
            ExitCode::FAILURE
        }
    }
}

/// The folder as an absolute path, refused if it is inside the repository.
fn outside_repository(folder: &Path) -> Result<PathBuf, String> {
    let absolute = std::path::absolute(folder).map_err(|e| format!("bad folder: {e}"))?;
    let resolved = absolute.canonicalize().unwrap_or_else(|_| absolute.clone());
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| format!("repository folder not found: {e}"))?;
    if resolved.starts_with(&repository) || absolute.starts_with(&repository) {
        return Err(format!(
            "{} is inside the repository. Keep development keys outside it.",
            absolute.display()
        ));
    }
    Ok(absolute)
}

fn new_key(folder: &Path) -> Result<(), String> {
    let folder = outside_repository(folder)?;
    std::fs::create_dir_all(&folder).map_err(|e| format!("cannot create the folder: {e}"))?;
    let path = folder.join(KEY_FILE);
    let key = DevelopmentSigningKey::generate().map_err(|e| e.to_string())?;
    // create_new: an existing key is never overwritten.
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| {
            format!(
                "{} was not written ({e}); an existing key is kept",
                path.display()
            )
        })?;
    file.write_all(key.secret_hex().as_bytes())
        .map_err(|e| format!("cannot write the key: {e}"))?;
    println!("Development signing key saved to {}", path.display());
    println!("Development public key: {}", key.public_key().to_hex());
    Ok(())
}

fn sign(folder: &Path, licensee: &str, expires: Option<&str>) -> Result<(), String> {
    let path = outside_repository(folder)?.join(KEY_FILE);
    let secret = zeroizing_read(&path)?;
    let key = DevelopmentSigningKey::from_secret_hex(&secret).map_err(|e| e.to_string())?;
    let expires = expires
        .map(parse_iso_date)
        .transpose()
        .map_err(|e| e.to_string())?;
    let text = key
        .sign(&LicenseDraft {
            edition: Edition::Standard,
            licensee,
            issued: today_ph(),
            expires,
        })
        .map_err(|e| e.to_string())?;
    eprintln!("Signed with public key {}", key.public_key().to_hex());
    print!("{text}");
    Ok(())
}

/// Reads the key file; the text is wiped from memory when dropped.
fn zeroizing_read(path: &Path) -> Result<Zeroizing<String>, String> {
    std::fs::read_to_string(path)
        .map(Zeroizing::new)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))
}

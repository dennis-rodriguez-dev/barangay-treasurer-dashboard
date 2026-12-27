//! The Windows folder and file windows for backups (M4-02, M4-05, decision
//! 0019). They are opened from Rust, so the web view needs no file access of its own.

use std::path::PathBuf;

use tauri::WebviewWindow;

/// Asks where to save the backup. `None` if the user cancels.
#[cfg(windows)]
pub fn pick_backup_folder(window: &WebviewWindow) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Choose where to save the backup")
        .set_parent(window)
        .pick_folder()
}

/// The app runs on Windows only; other systems have no folder window.
#[cfg(not(windows))]
pub fn pick_backup_folder(_window: &WebviewWindow) -> Option<PathBuf> {
    None
}

/// Asks which backup file to restore. `None` if the user cancels.
#[cfg(windows)]
pub fn pick_backup_file(window: &WebviewWindow) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Choose the backup file to restore")
        .add_filter(
            "Barangay Treasurer backup",
            &[treasurer_storage::backup::BACKUP_EXTENSION],
        )
        .set_parent(window)
        .pick_file()
}

/// The app runs on Windows only; other systems have no file window.
#[cfg(not(windows))]
pub fn pick_backup_file(_window: &WebviewWindow) -> Option<PathBuf> {
    None
}

//! The Windows folder window for backups (M4-02, decision 0019). It is
//! opened from Rust, so the web view needs no file access of its own.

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

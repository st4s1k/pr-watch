//! The folder a server works in. A server the old one restarted after an update inherits the folder of the bundle
//! the update deleted; it moves to its own (`<bundle>/Resources/pr-watch`, the parent of the folder of `bin/prw`),
//! so what it starts there has a folder that exists.
use std::path::PathBuf;

/// Moves to the program's own folder when the current one is gone. Any other folder stays.
pub fn settle() {
    if std::env::current_dir().is_ok() {
        return;
    }
    let own: Option<PathBuf> = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.parent()?.to_path_buf()));
    if let Some(own) = own {
        let _ = std::env::set_current_dir(own);
    }
}

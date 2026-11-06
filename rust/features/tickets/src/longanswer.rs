//! Your answer in a message to a session. A short one is in the message itself; one longer than `INLINE` characters is
//! written to a file in the ticket's folder and the message names it, as the session reads a file whole but may copy a
//! long message by hand.
use std::path::Path;

use prw_core::paths;

/// Characters an answer may have to go in the message itself.
pub const INLINE: usize = 2000;

/// `text` as the message carries it: itself when it fits, else written to `file` in `key`'s folder and named.
pub fn carried(state_dir: &Path, key: &str, file: &str, text: &str) -> Result<String, String> {
    if text.chars().count() <= INLINE {
        return Ok(text.to_string());
    }
    let folder = paths::ticket_work(state_dir, key);
    let path = folder.join(file);
    std::fs::create_dir_all(&folder)
        .and_then(|()| std::fs::write(&path, text))
        .map_err(|why| format!("{} cannot be written: {why}", path.display()))?;
    Ok(format!(
        "their answer is long, so it is in {}: read all of it.",
        path.display()
    ))
}

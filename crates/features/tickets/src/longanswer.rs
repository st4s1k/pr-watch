//! Your answer in a message to a session. A short one is in the message itself; one longer than `INLINE` characters is
//! written to a file in the ticket's folder and the message names it, as the session reads a file whole but may copy a
//! long message by hand.
use crate::{Error, InstructionsError};
use prw_core::statedir::StateDir;

/// Characters an answer may have to go in the message itself.
pub const INLINE: usize = 2000;

/// `text` as the message carries it: itself when it fits, else written to `file` in `key`'s folder and named.
pub fn carried(state_dir: &StateDir, key: &str, file: &str, text: &str) -> Result<String, Error> {
    if text.chars().count() <= INLINE {
        return Ok(text.to_string());
    }
    let folder = state_dir.ticket_work(key);
    let path = folder.join(file);
    std::fs::create_dir_all(&folder)
        .and_then(|()| std::fs::write(&path, text))
        .map_err(|why| InstructionsError::NotWritten {
            path: path.to_path_buf(),
            why,
        })?;
    Ok(format!(
        "their answer is long, so it is in {}: read all of it.",
        path.display()
    ))
}

use std::io;
use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum HookError {
    #[error("your home folder is not known")]
    NoHome,
    #[error("prw's own place is not known: {0}")]
    OwnPlace(#[source] io::Error),
    #[error("{} has hooks that are not shaped as Claude Code's settings", .0.display())]
    Misshaped(PathBuf),
    #[error("refused: ~/.claude/settings.json is yours, and {} is not your PR Watch folder (~/{})", .0.display(), prw_types::statedir::StateDir::FOLDER)]
    NotYours(PathBuf),
    #[error(transparent)]
    Claude(#[from] prw_core::ClaudeError),
}

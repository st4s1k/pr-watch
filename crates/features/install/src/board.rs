//! The ticket board as an extra: a Claude Code plugin listed in the release's own marketplace (named "pr-watch").
//! On installs the plugin for you with `claude plugin`; off removes it. PR Watch never depends on it.
//! A developer's live copy (`~/.claude/skills/ticketboard`, a link) counts as installed and is never touched.
use std::fs;
use std::process::Command;
use std::time::Duration;

use prw_core::process::{self, Failed};
use prw_core::session::env;
use prw_core::{claude, programs};
use serde_json::Value;

use crate::release::Release;
use crate::BoardError;

const PLUGIN: &str = "ticketboard@pr-watch";
const LINKED: &str = "ticket board: linked from your copy";
const LIMIT: Duration = Duration::from_secs(120);

#[derive(Clone, Copy, PartialEq)]
pub enum Board {
    /// `~/.claude/skills/ticketboard` is a link: a developer's copy.
    Linked,
    On,
    Off,
}

impl Board {
    pub fn now() -> Board {
        let Some(folder) = claude::folder() else {
            return Board::Off;
        };
        if fs::symlink_metadata(folder.join("skills").join("ticketboard"))
            .is_ok_and(|meta| meta.file_type().is_symlink())
        {
            return Board::Linked;
        }
        let plugins = fs::read_to_string(folder.join("plugins").join("installed_plugins.json"))
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok());
        if plugins.is_some_and(|plugins| plugins["plugins"].get(PLUGIN).is_some()) {
            Board::On
        } else {
            Board::Off
        }
    }

    /// `claude plugin ...`: Ok when it ended well, else the last line it said.
    #[allow(clippy::disallowed_methods)] // stray: no owner item yet
    fn plugin(arguments: &[&str]) -> Result<(), BoardError> {
        let claude = programs::find("claude").ok_or(BoardError::NoClaude)?;
        let mut command = Command::new(claude);
        env::quiet(&mut command).arg("plugin").args(arguments);
        match process::run(command, "claude", LIMIT) {
            Ok(_) => Ok(()),
            Err(Failed::TimedOut) => Err(BoardError::TimedOut),
            Err(Failed::Said(why)) => Err(BoardError::Said(why)),
        }
    }

    /// The marketplace of this release added and the plugin installed for you.
    pub fn install(dry: bool) -> Result<String, BoardError> {
        match Board::now() {
            Board::Linked => return Ok(LINKED.into()),
            Board::On => return Ok("ticket board: already installed".into()),
            Board::Off => {}
        }
        if dry {
            return Ok("ticket board: would install the Claude Code plugin".into());
        }
        let release = Release::folder()?;
        let adding = ["marketplace", "add", &release.to_string_lossy()];
        Board::plugin(&adding)
            .and_then(|()| Board::plugin(&["install", PLUGIN, "--scope", "user"]))
            .map(|()| "ticket board: installed as a Claude Code plugin".into())
            .map_err(|why| BoardError::NotInstalled(Box::new(why)))
    }

    pub fn remove(dry: bool) -> Result<String, BoardError> {
        match Board::now() {
            Board::Linked => return Ok(LINKED.into()),
            Board::Off => return Ok("ticket board: not installed".into()),
            Board::On => {}
        }
        if dry {
            return Ok("ticket board: would remove the Claude Code plugin".into());
        }
        Board::plugin(&["uninstall", PLUGIN, "--scope", "user"])
            .map(|()| "ticket board: removed".into())
            .map_err(|why| BoardError::NotRemoved(Box::new(why)))
    }
}

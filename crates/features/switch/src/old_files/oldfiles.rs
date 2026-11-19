use std::fs;
use std::path::{Path, PathBuf};

use prw_core::computer::Computer;
use prw_core::here::Here;
use prw_core::memory::Memory;
use prw_core::statedir::StateDir;
use prw_core::store::{self, Connection};
use prw_core::version::Version;
use prw_core::{clock, log};

use super::names::{KINDS, SKILLS_PATH};
use super::remove::Remove;
use super::tally::Tally;
use super::worktrees::Worktrees;
use crate::agent::Agent;
use crate::claude::Claude;
use crate::switch::{TMUX, VERSION};
use crate::{tmux, Error};

/// Kept with the version that deleted the files and the time.
const DONE: &str = "old-files-deleted";

/// A Claude-settings copy in `backups/` is kept this long, then deleted.
const KEPT_SECS: i64 = 7 * 24 * 3600;

/// The clean-up of the old app's files in one state folder.
pub struct OldFiles<'a> {
    state_dir: &'a StateDir,
}

impl<'a> OldFiles<'a> {
    pub fn new(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    /// True when this start is the first one after the switch: the switch was made by an older release and the
    /// clean-up has not run.
    fn due(conn: &Connection) -> bool {
        let switched = Memory::on(conn).get(VERSION).ok().flatten();
        let done = Memory::on(conn).get(DONE).ok().flatten();
        switched.is_some_and(|was| Version::newer(&Here::running_version(), &was)) && done.is_none()
    }

    /// What `prw serve` does once it listens: the backups a week old go at every start; the rest of the clean-up, when
    /// this start is the first after the switch. Never stops
    /// the server: what it could not do is in the actions log.
    pub fn on_listen(&self) {
        let due_now = store::open(&self.state_dir.db()).is_ok_and(|conn| Self::due(&conn));
        if !due_now {
            self.clear_backups(false);
            return;
        }
        match self.run(false) {
            Ok(_) => {}
            Err(why) => log::action(&format!("old files: not deleted: {why}")),
        }
    }

    /// The state folder must be a folder of prw's own: never your home folder, never the root.
    fn refuse_wide(&self) -> Result<(), Error> {
        let same = |a: &Path, b: &Path| match (a.canonicalize(), b.canonicalize()) {
            (Ok(a), Ok(b)) => a == b,
            _ => a == b,
        };
        if self.state_dir.parent().is_none()
            || Computer::user_dir().is_some_and(|dir| same(self.state_dir, &dir))
        {
            return Err(Error::TooWide(self.state_dir.to_path_buf()));
        }
        Ok(())
    }

    /// The Claude-settings copies in `backups/` that are a week old or older at `now`.
    fn old_backups(&self, now: i64) -> Vec<PathBuf> {
        let mut found: Vec<_> = fs::read_dir(self.state_dir.join("backups"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| {
                entry
                    .metadata()
                    .ok()
                    .filter(|meta| meta.is_file())
                    .and_then(|meta| meta.modified().ok())
                    .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                    .is_some_and(|age| now - age.as_secs() as i64 >= KEPT_SECS)
            })
            .map(|entry| entry.path())
            .collect();
        found.sort();
        found
    }

    /// Delete the backups a week old, naming each in the log. `dry` deletes nothing and lists them. One line each.
    fn clear_backups(&self, dry: bool) -> Vec<String> {
        let mut tally = Tally::default();
        let mut lines = Vec::new();
        for path in self.old_backups(clock::now()) {
            if dry {
                lines.push(format!("old backup: {}", path.display()));
            } else if tally.file(&path) {
                tally.deleted += 1;
                log::action(&format!("old files: old backup {} deleted", path.display()));
            }
        }
        if !dry {
            tally.said("old backups");
            lines.push(format!("old backups: {}", tally.words()));
        }
        lines
    }

    /// The steps, one line each. `dry` deletes nothing and lists what would go. Err is why it did not start.
    pub fn run(&self, dry: bool) -> Result<Vec<String>, Error> {
        self.refuse_wide()?;
        let none = || vec!["no switch was made here, so there are no old app's files".into()];
        if !self.state_dir.db().is_file() {
            return Ok(none());
        }
        let conn = store::open(&self.state_dir.db())?;
        if Memory::on(&conn).get(VERSION)?.is_none() {
            return Ok(none());
        }
        let mut lines = Vec::new();
        let remove = Remove::new(self.state_dir);

        for kind in &KINDS {
            let (tally, listed) = remove.kind(kind.names, dry);
            if dry {
                lines.push(format!("{}: {}", kind.label, listed.join(", ")));
            } else {
                tally.said(kind.label);
                lines.push(format!("{}: {}", kind.label, tally.words()));
            }
        }

        let (tally, listed) = remove.kind(&[SKILLS_PATH], dry);
        if dry {
            lines.push(format!("skills path: {}", listed.join(", ")));
        } else {
            tally.said("skills path");
            lines.push(format!("skills path: {}", tally.words()));
        }

        lines.extend(self.clear_backups(dry));

        let (tally, kept) = Worktrees::new(self.state_dir).remove(dry);
        if !dry {
            tally.said("worktrees");
            lines.push(format!("worktrees: {}", tally.words()));
        }
        for line in kept {
            log::action(&format!("old files: {line}"));
            lines.push(line);
        }

        // what a back-out brings again: the LaunchAgent, the old tmux server, the old rules in Claude's settings
        let agent = Agent::new(self.state_dir);
        if agent.plist().is_some_and(|plist| plist.is_file()) {
            lines.push(agent.retire(dry));
        }
        let step = tmux::end(dry);
        lines.push(step.line);
        if let (false, Some(state)) = (dry, step.state) {
            Memory::on(&conn).set(TMUX, state, clock::now())?;
        }
        lines.extend(Claude::new(self.state_dir).lines(dry));

        if !dry {
            let now = clock::now();
            Memory::on(&conn).set(
                DONE,
                &format!("{} {}", Here::running_version(), clock::stamp(now)),
                now,
            )?;
        }
        Ok(lines)
    }
}

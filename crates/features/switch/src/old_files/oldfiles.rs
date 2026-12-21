use std::fs;
use std::path::{Path, PathBuf};

use prw_core::git::Git;
use prw_core::here::Here;
use prw_core::log;
use prw_core::programs::Programs;
use prw_store::memory::Memory;
use prw_store::store::{self, Db};
use prw_types::clock;
use prw_types::computer::Computer;
use prw_types::statedir::StateDir;
use prw_types::version::Version;

use super::names::{KINDS, SKILLS_PATH};
use super::remove::Remove;
use super::tally::Tally;
use super::worktrees::Worktrees;
use crate::agent::Agent;
use crate::claude::Claude;
use crate::switch::{TMUX, VERSION};
use crate::tmux::Tmux;
use crate::Error;

const DONE: &str = "old-files-deleted";

const KEPT_SECS: i64 = 7 * 24 * 3600;

pub struct OldFiles<'a> {
    state_dir: &'a StateDir,
    agent: Agent<'a>,
    tmux: Tmux<'a>,
    worktrees: Worktrees<'a>,
    git: Option<&'a dyn Git>,
}

impl<'a> OldFiles<'a> {
    pub fn new(
        state_dir: &'a StateDir,
        programs: &'a dyn Programs,
        git: Option<&'a dyn Git>,
    ) -> Self {
        Self {
            state_dir,
            agent: Agent::new(state_dir, programs),
            tmux: Tmux::new(programs),
            worktrees: Worktrees::new(state_dir, git),
            git,
        }
    }

    fn due(&self, conn: &Db) -> bool {
        let switched = Memory::on(conn).get(VERSION).ok().flatten();
        let done = Memory::on(conn).get(DONE).ok().flatten();
        switched.is_some_and(|was| Version::newer(&Here::running_version(self.git), &was))
            && done.is_none()
    }

    pub fn on_listen(&self) {
        let due_now = store::open(&self.state_dir.db()).is_ok_and(|conn| self.due(&conn));
        if !due_now {
            self.clear_backups(false);
            return;
        }
        match self.run(false) {
            Ok(_) => {}
            Err(why) => log::action(&format!("old files: not deleted: {why}")),
        }
    }

    fn refuse_wide(&self) -> Result<(), Error> {
        let same = |a: &Path, b: &Path| match (
            prw_types::hostpath::HostPath::canonical(a),
            prw_types::hostpath::HostPath::canonical(b),
        ) {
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

    fn old_backups(&self, now: i64) -> Vec<PathBuf> {
        let mut found: Vec<_> = fs::read_dir(self.state_dir.join("backups"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| {
                entry
                    .metadata()
                    .ok()
                    .filter(std::fs::Metadata::is_file)
                    .and_then(|meta| meta.modified().ok())
                    .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                    .is_some_and(|age| now - age.as_secs().cast_signed() >= KEPT_SECS)
            })
            .map(|entry| entry.path())
            .collect();
        found.sort();
        found
    }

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

        let (tally, kept) = self.worktrees.remove(dry);
        if !dry {
            tally.said("worktrees");
            lines.push(format!("worktrees: {}", tally.words()));
        }
        for line in kept {
            log::action(&format!("old files: {line}"));
            lines.push(line);
        }

        if self.agent.plist().is_some_and(|plist| plist.is_file()) {
            lines.push(self.agent.retire(dry));
        }
        let step = self.tmux.end(dry);
        lines.push(step.line);
        if let (false, Some(state)) = (dry, step.state) {
            Memory::on(&conn).set(TMUX, state, clock::now())?;
        }
        lines.extend(Claude::new(self.state_dir).lines(dry));

        if !dry {
            let now = clock::now();
            Memory::on(&conn).set(
                DONE,
                &format!("{} {}", Here::running_version(self.git), clock::stamp(now)),
                now,
            )?;
        }
        Ok(lines)
    }
}

#[cfg(test)]
#[path = "../tests/oldfiles.rs"]
mod tests;

use std::io::ErrorKind;
use std::path::Path;

use super::{GitCli, NO_LAZY_FETCH};
use prw_core::git::Failed;

const REBASE_STATES: [&str; 2] = ["rebase-merge", "rebase-apply"];
const NO_EDITOR: (&str, &str) = ("GIT_EDITOR", "true");

fn unread(path: &Path, why: &std::io::Error) -> Failed {
    Failed::Said(format!("{} could not be read ({why})", path.display()))
}

fn gone_or_empty(dir: &Path) -> Result<bool, Failed> {
    match std::fs::read_dir(dir) {
        Ok(mut entries) => Ok(entries.next().is_none()),
        Err(why) if why.kind() == ErrorKind::NotFound => Ok(true),
        Err(why) => Err(unread(dir, &why)),
    }
}

pub(super) struct GitRebase<'a> {
    pub(super) git: &'a GitCli,
}

impl GitRebase<'_> {
    fn rebase_note(&self, dir: &Path, state: &str, note: &str) -> Result<Option<String>, Failed> {
        let name = format!("{state}/{note}");
        let args = ["rev-parse", "--git-path", &name];
        let path = dir.join(self.git.run_env(dir, &args, &[NO_LAZY_FETCH])?);
        match std::fs::read_to_string(&path) {
            Ok(text) => Ok(Some(text.trim().to_string())),
            Err(why) if why.kind() == ErrorKind::NotFound => Ok(None),
            Err(why) => Err(unread(&path, &why)),
        }
    }

    pub(super) fn rebasing(&self, dir: &Path) -> bool {
        self.rebase_open(dir).unwrap_or(false)
    }

    pub(super) fn rebase_open(&self, dir: &Path) -> Result<bool, Failed> {
        for name in REBASE_STATES {
            let path = self.git.run(dir, &["rev-parse", "--git-path", name])?;
            if dir.join(path).exists() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub(super) fn rebasing_from(&self, dir: &Path) -> Option<String> {
        REBASE_STATES
            .iter()
            .find_map(|state| self.rebase_note(dir, state, "orig-head").ok().flatten())
    }

    pub(super) fn rebasing_branches(&self, dir: &Path) -> Result<Vec<String>, Failed> {
        if gone_or_empty(dir)? {
            return Ok(Vec::new());
        }
        for state in REBASE_STATES {
            if let Some(started_on) = self.rebase_note(dir, state, "head-name")? {
                let carried = self.rebase_note(dir, state, "update-refs")?;
                return Ok(started_on
                    .lines()
                    .chain(carried.iter().flat_map(|refs| refs.lines()))
                    .filter(|line| line.starts_with("refs/heads/"))
                    .map(String::from)
                    .collect());
            }
        }
        Ok(Vec::new())
    }

    pub(super) fn rebase_abort(&self, dir: &Path) -> Result<(), Failed> {
        self.git.done(dir, &["rebase", "--abort"])
    }

    pub(super) fn rebase_onto(
        &self,
        dir: &Path,
        upstream: &str,
        since: Option<&str>,
    ) -> Result<(), Failed> {
        let mut args = vec![
            "-c",
            "rerere.enabled=true",
            "-c",
            "rerere.autoupdate=true",
            "rebase",
            "--quiet",
        ];
        match since {
            Some(since) => args.extend(["--onto", upstream, since]),
            None => args.push(upstream),
        }
        self.git.run_env(dir, &args, &[NO_EDITOR]).map(drop)
    }

    pub(super) fn rebase_continue(&self, dir: &Path) -> Result<(), Failed> {
        self.git
            .run_env(dir, &["rebase", "--continue"], &[NO_EDITOR])
            .map(drop)
    }
}

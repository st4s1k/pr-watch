use std::path::Path;

use prw_core::git::{said, Git};
use prw_core::gitcli::GitCli;
use prw_push::stopped::Stopped;

use crate::Error;

const MOST: usize = 100;

#[derive(Debug, PartialEq, Eq)]
pub enum Attempt {
    Clean,
    Stopped(Vec<String>),
}

impl Attempt {
    pub fn start(
        git: &GitCli,
        folder: &Path,
        upstream: &str,
        since: Option<&str>,
    ) -> Result<Attempt, Error> {
        let mut args = vec![
            "-c",
            "rerere.enabled=true",
            "-c",
            "rerere.autoupdate=true",
            "-c",
            "core.editor=true",
            "rebase",
            "--quiet",
        ];
        match since {
            Some(since) => args.extend(["--onto", upstream, since]),
            None => args.push(upstream),
        }
        match git.run(folder, &args) {
            Ok(_) => Ok(Attempt::Clean),
            Err(_) if git.rebasing(folder) => Self::carry_on(git, folder),
            Err(why) => Err(Error::Git(said(why))),
        }
    }

    pub fn carry_on(git: &GitCli, folder: &Path) -> Result<Attempt, Error> {
        for _ in 0..MOST {
            if !git.rebasing(folder) {
                return Ok(Attempt::Clean);
            }
            let files = Stopped::at(folder, git).unmerged()?;
            if !files.is_empty() {
                return Ok(Attempt::Stopped(files));
            }
            let more = git.run(folder, &["-c", "core.editor=true", "rebase", "--continue"]);
            if let Err(why) = more {
                if git.rebasing(folder) && Stopped::at(folder, git).unmerged()?.is_empty() {
                    return Err(Error::Git(said(why)));
                }
            }
        }
        Err(Error::NotEnded)
    }
}

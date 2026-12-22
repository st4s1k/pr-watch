use super::donegit::{in_lane, live_on_main, queue_commits, refs_stamp, Commit, Live, MAIN, QUEUE};
use super::kept::Mark;
use super::Kept;
use crate::room::plain;
use crate::Error;
use jiff::Timestamp;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) const TOOLS: &str = "tools";

pub(super) struct Shown {
    pub at: Timestamp,
    pub sha: String,
}

pub(super) struct DoneCommit {
    pub commit: Commit,
    pub title: String,
    pub shown: Option<Shown>,
}

impl DoneCommit {
    fn on_main<'a>(&self, live: &'a [Live], titled: &HashMap<String, &'a Live>) -> Option<Shown> {
        let sha = &self.commit.sha;
        let found = live
            .iter()
            .find(|l| !sha.is_empty() && l.sha.starts_with(sha))
            .or_else(|| titled.get(&self.title).copied())?;
        Some(Shown {
            at: found.at,
            sha: found.sha.chars().take(7).collect(),
        })
    }
}

pub(super) struct DoneCommits {
    pub all: Vec<DoneCommit>,
    pub main: Result<(), Error>,
}

#[derive(PartialEq)]
struct Refs {
    repo: PathBuf,
    queue: Vec<Mark>,
    main: Vec<Mark>,
}

impl Refs {
    fn of(repo: &Path) -> Option<Refs> {
        Some(Refs {
            repo: repo.to_path_buf(),
            queue: refs_stamp(repo, QUEUE)?,
            main: refs_stamp(repo, MAIN)?,
        })
    }
}

#[derive(Default)]
pub(crate) struct DoneKept(Option<(Refs, Arc<DoneCommits>)>);

impl DoneCommits {
    pub fn read(kept: &mut Kept, repo: &Path) -> Result<Arc<DoneCommits>, Error> {
        let refs = Refs::of(repo);
        if let (Some(refs), Some((was, commits))) = (&refs, &kept.done.0) {
            if was == refs {
                return Ok(Arc::clone(commits));
            }
        }
        let commits = Arc::new(Self::made(kept, repo)?);
        if let (Some(refs), Ok(())) = (refs, &commits.main) {
            kept.parsed += 1;
            kept.done.0 = Some((refs, Arc::clone(&commits)));
        }
        Ok(commits)
    }

    fn made(kept: &mut Kept, repo: &Path) -> Result<DoneCommits, Error> {
        let mut all: Vec<DoneCommit> = queue_commits(kept, repo)?
            .into_iter()
            .map(|commit| DoneCommit {
                title: plain(&commit.title),
                shown: in_lane(&commit.file, TOOLS).then(|| Shown {
                    at: commit.at,
                    sha: commit.sha.clone(),
                }),
                commit,
            })
            .collect();
        let main = Self::place_on_main(kept, repo, &mut all);
        Ok(DoneCommits { all, main })
    }

    fn place_on_main(kept: &mut Kept, repo: &Path, all: &mut [DoneCommit]) -> Result<(), Error> {
        let mut app: Vec<&mut DoneCommit> = all
            .iter_mut()
            .filter(|c| !in_lane(&c.commit.file, TOOLS))
            .collect();
        let Some(oldest) = app.iter().map(|c| c.commit.at).min() else {
            return Ok(());
        };
        let live = live_on_main(kept, repo, oldest - jiff::SignedDuration::from_hours(24))?;
        let mut titled = HashMap::new();
        for l in &live {
            titled.entry(plain(&l.subject)).or_insert(l);
        }
        for c in &mut app {
            c.shown = c.on_main(&live, &titled);
        }
        Ok(())
    }
}

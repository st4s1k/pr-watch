use std::path::Path;

use prw_core::git::{said, Git};
use prw_core::reach::reach;

use crate::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leased {
    Pushed,
    Lost,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Sent {
    Pushed,
    Lost,
    Refused(String),
}

impl Sent {
    pub fn send(git: &Git, folder: &Path, branch: &str, read: &str) -> Result<Sent, Error> {
        let target = format!("HEAD:refs/heads/{branch}");
        let lease = format!("--force-with-lease=refs/heads/{branch}:{read}");
        match git.run(folder, &["push", "--quiet", &lease, "origin", &target]) {
            Ok(_) => Ok(Sent::Pushed),
            Err(why) => {
                let remote = format!("refs/heads/{branch}");
                let now = git
                    .run(folder, &["ls-remote", "origin", &remote])
                    .map_err(|why| Error::Git(said(why)))?;
                if now.split_whitespace().next() != Some(read) {
                    return Ok(Sent::Lost);
                }
                let words = said(why);
                if reach(&words).unanswered() {
                    Err(Error::Git(words))
                } else {
                    Ok(Sent::Refused(words))
                }
            }
        }
    }
}

impl Leased {
    pub fn push(git: &Git, folder: &Path, branch: &str, read: &str) -> Result<Leased, Error> {
        match Sent::send(git, folder, branch, read)? {
            Sent::Pushed => Ok(Leased::Pushed),
            Sent::Lost => Ok(Leased::Lost),
            Sent::Refused(words) => Err(Error::Refused(words)),
        }
    }
}

use std::path::{Path, PathBuf};

use prw_sessions::record::Record;
use prw_store::keep::Keep;
use prw_store::store::{AsRx, Db};
use prw_types::failure::Failure;
use prw_types::reponame::RepoName;
use prw_types::statedir::StateDir;
use prw_types::TicketKey;

use crate::work::Work;

const NOTE: &str = "ticket-left";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LeftCheckout {
    name: String,
    pub(crate) folder: PathBuf,
}

impl LeftCheckout {
    fn name(key: &str, repo: &str) -> String {
        format!("{key}/{repo}")
    }

    pub(crate) fn behind(state_dir: &StateDir, key: &str, work: &Work) -> Option<Self> {
        let (ticket, _) = TicketKey::parse_unit(key).ok()?;
        let folder = state_dir.ticket_worktree(&work.repo.parse().ok()?, &ticket);
        (folder == Path::new(&work.folder)).then(|| Self {
            name: Self::name(key, &work.repo),
            folder,
        })
    }

    pub(crate) fn noted(conn: &impl AsRx, key: &str, repo: &str) -> Result<Option<Self>, Failure> {
        let name = Self::name(key, repo);
        let folder = Keep::on(conn).note_get(NOTE, &name)?;
        Ok(folder.map(|folder| Self {
            name,
            folder: folder.into(),
        }))
    }

    pub(crate) fn all(conn: &impl AsRx) -> Result<Vec<Self>, Failure> {
        let notes = Keep::on(conn).notes(NOTE)?;
        Ok(notes
            .into_iter()
            .map(|(name, folder)| Self {
                name,
                folder: folder.into(),
            })
            .collect())
    }

    pub(crate) fn note(&self, conn: &Db) -> Result<(), Failure> {
        Keep::on(conn).note_put(NOTE, &self.name, &self.folder.display().to_string())
    }

    pub(crate) fn forget(&self, conn: &Db) -> Result<(), Failure> {
        Keep::on(conn).note_del(NOTE, &self.name)
    }

    pub(crate) fn key(&self) -> &str {
        self.name.rsplit_once('/').map_or("", |(key, _)| key)
    }

    pub(crate) fn repo(&self) -> Option<RepoName> {
        TicketKey::parse_unit(self.key()).ok()?;
        self.name.rsplit_once('/')?.1.parse().ok()
    }

    pub(crate) fn has_session(&self, live: &[Record]) -> bool {
        live.iter()
            .any(|one| Path::new(&one.folder) == self.folder || self.still_closes(one))
    }

    fn still_closes(&self, session: &Record) -> bool {
        session.key.to_string() == self.key()
            && session
                .host
                .as_ref()
                .is_some_and(|host| *host != session.id)
    }
}

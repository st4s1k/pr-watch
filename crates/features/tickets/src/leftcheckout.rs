use std::path::{Path, PathBuf};

use prw_sessions::record::Record;
use prw_store::keep::Keep;
use prw_store::store::{AsRx, Db};
use prw_types::failure::Failure;
use prw_types::reponame::RepoName;
use prw_types::statedir::StateDir;
use prw_types::TicketKey;

use crate::work::Work;
use crate::WorkError;

const NOTE: &str = "ticket-left";
const REMOVING: &str = "removing\t";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Stage {
    Whole,
    Removing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LeftCheckout {
    name: String,
    pub(crate) folder: PathBuf,
    pub(crate) stage: Stage,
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
            stage: Stage::Whole,
        })
    }

    fn read(name: String, note: &str) -> Self {
        let (stage, folder) = note
            .strip_prefix(REMOVING)
            .map_or((Stage::Whole, note), |folder| (Stage::Removing, folder));
        Self {
            name,
            folder: folder.into(),
            stage,
        }
    }

    pub(crate) fn all(conn: &impl AsRx) -> Result<Vec<Self>, Failure> {
        let notes = Keep::on(conn).notes(NOTE)?;
        Ok(notes
            .into_iter()
            .map(|(name, note)| Self::read(name, &note))
            .collect())
    }

    pub(crate) fn at(conn: &impl AsRx, folder: &Path) -> Result<Option<Self>, Failure> {
        Ok(Self::all(conn)?
            .into_iter()
            .filter(|left| left.folder == folder)
            .max_by_key(|left| left.stage))
    }

    pub(crate) fn still_free(&self, conn: &impl AsRx) -> Result<Option<Self>, WorkError> {
        let note = Keep::on(conn).note_get(NOTE, &self.name)?;
        let left = note.map(|note| Self::read(self.name.clone(), &note));
        Ok(match left {
            Some(left) if !left.in_use(conn)? => Some(left),
            _ => None,
        })
    }

    pub(crate) fn in_stage(self, stage: Stage) -> Self {
        Self { stage, ..self }
    }

    pub(crate) fn note(&self, conn: &Db) -> Result<(), Failure> {
        let mark = match self.stage {
            Stage::Whole => "",
            Stage::Removing => REMOVING,
        };
        let note = format!("{mark}{}", self.folder.display());
        Keep::on(conn).note_put(NOTE, &self.name, &note)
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

    pub(crate) fn in_use(&self, conn: &impl AsRx) -> Result<bool, WorkError> {
        let live = Record::live(conn)?;
        let runs = live
            .iter()
            .any(|one| one.works_in(&self.folder) || self.still_closes(one));
        Ok(runs || Work::any_in(conn, &self.folder)?)
    }

    pub(crate) fn holds_someone(&self, conn: &impl AsRx) -> Result<bool, WorkError> {
        let runs = Record::live(conn)?
            .iter()
            .any(|one| one.works_in(&self.folder));
        Ok(runs || Work::any_in(conn, &self.folder)?)
    }

    fn still_closes(&self, session: &Record) -> bool {
        session.key.to_string() == self.key()
            && session
                .host
                .as_ref()
                .is_some_and(|host| *host != session.id)
    }
}

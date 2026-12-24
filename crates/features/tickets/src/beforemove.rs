use prw_core::log::OrLog;
use prw_sessions::options::{Job, Pass};
use prw_sessions::record::Record;
use prw_store::store::Db;
use prw_types::SessionId;

use crate::leftcheckout::LeftCheckout;
use crate::work::Work;
use crate::Error;

#[derive(Clone)]
pub(crate) struct BeforeMove {
    pub(crate) key: String,
    pub(crate) session: Record,
    pub(crate) work: Work,
    pub(crate) leaves: Option<LeftCheckout>,
    pub(crate) takes_up: Option<LeftCheckout>,
}

impl BeforeMove {
    pub fn drops_conversation(&self, folder: &str) -> bool {
        self.session
            .cli
            .provider()
            .info()
            .conversation_binds_folder()
            && self.session.folder != folder
    }

    pub fn move_to(&self, conn: &mut Db, repo: &str, folder: &str) -> Result<SessionId, Error> {
        let id = self.renamed(conn, repo)?;
        let conversation = (!self.drops_conversation(folder))
            .then_some(self.session.conversation.as_ref())
            .flatten();
        Work {
            repo: repo.to_string(),
            folder: folder.to_string(),
            branch: self.work.branch.clone(),
        }
        .keep(conn, &self.key)
        .map_err(Error::from)
        .and_then(|()| {
            Record::retarget(conn, &id, self.session.kind, folder, conversation)
                .map_err(Error::from)
        })
        .and_then(|()| Self::swap(conn, self.takes_up.as_ref(), self.leaves.as_ref()))
        .inspect_err(|_| {
            self.put_back(conn, &id)
                .or_log("put a ticket back after a failed move");
        })?;
        Ok(id)
    }

    pub fn put_back(&self, conn: &mut Db, id: &SessionId) -> Result<(), Error> {
        let renamed = Record::rename(conn, id, &self.session.id).map_err(Error::from);
        let kept = self.work.keep(conn, &self.key).map_err(Error::from);
        let target = Record::retarget(
            conn,
            &self.session.id,
            self.session.kind,
            &self.session.folder,
            self.session.conversation.as_ref(),
        )
        .map_err(Error::from);
        let noted = Self::swap(conn, self.leaves.as_ref(), self.takes_up.as_ref());
        renamed.and(kept).and(target).and(noted)
    }

    fn swap(
        conn: &Db,
        in_use: Option<&LeftCheckout>,
        left: Option<&LeftCheckout>,
    ) -> Result<(), Error> {
        in_use.map_or(Ok(()), |one| one.forget(conn))?;
        left.map_or(Ok(()), |one| one.note(conn))?;
        Ok(())
    }

    fn renamed(&self, conn: &mut Db, repo: &str) -> Result<SessionId, Error> {
        let pr = self
            .session
            .pr
            .parse::<prw_types::prkey::PrKey>()
            .map_or(String::new(), |pr| pr.number().to_string());
        let key = self.session.key.to_string();
        let wanted: SessionId = Job {
            kind: self.session.kind,
            repo,
            pr: &pr,
            ticket: &key,
            folder: None,
            input: "",
            short: false,
            pass: Pass::Full,
            model: None,
        }
        .name()
        .parse()
        .map_err(|why| Error::Refused(format!("{why}")))?;
        let id = Record::free_id(conn, &wanted)?;
        Record::rename(conn, &self.session.id, &id)?;
        Ok(id)
    }
}

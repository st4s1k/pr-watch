use prw_core::log::OrLog;
use prw_sessions::options::{Job, Pass};
use prw_sessions::record::Record;
use prw_store::store::Db;
use prw_types::SessionId;

use crate::work::Work;
use crate::Error;

#[derive(Clone)]
pub struct BeforeMove {
    pub key: String,
    pub session: Record,
    pub work: Work,
}

impl BeforeMove {
    pub fn move_to(&self, conn: &mut Db, repo: &str, folder: &str) -> Result<SessionId, Error> {
        let id = self.renamed(conn, repo)?;
        Work {
            repo: repo.to_string(),
            folder: folder.to_string(),
            branch: self.work.branch.clone(),
        }
        .keep(conn, &self.key)
        .map_err(Error::from)
        .and_then(|()| Record::retarget(conn, &id, self.session.kind, folder).map_err(Error::from))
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
        )
        .map_err(Error::from);
        renamed.and(kept).and(target)
    }

    fn renamed(&self, conn: &mut Db, repo: &str) -> Result<SessionId, Error> {
        let pr = self
            .session
            .pr
            .parse::<prw_types::prkey::PrKey>()
            .map_or(String::new(), |pr| pr.number().to_string());
        let key = self.session.key.to_string();
        let id: SessionId = Job {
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
        Record::rename(conn, &self.session.id, &id)?;
        Ok(id)
    }
}

use prw_core::session::Kind;
use prw_store::store::AsRx;

use crate::record::Record;
use crate::unreadrow::UnreadRow;
use crate::Error;

#[derive(Debug, Default)]
pub struct LastOnTicket {
    pub read: Option<Record>,
    pub lost: Vec<LostSession>,
}

#[derive(Debug)]
pub struct LostSession {
    id: String,
    kind: Option<Kind>,
    began: Option<i64>,
    line: String,
}

impl LastOnTicket {
    pub(crate) fn among(
        rows: &[Result<Record, UnreadRow>],
        since: Option<i64>,
    ) -> Result<Self, Error> {
        let mut last = Self::default();
        for row in rows {
            match row {
                Ok(one) if since.is_none_or(|since| one.began >= since) => {
                    last.read = Some(one.clone());
                    break;
                }
                Ok(_) => {}
                Err(unread) => last.lost.extend(LostSession::of(unread)?),
            }
        }
        let since = last.read.as_ref().map(|one| one.began).max(since);
        last.lost.retain(|one| one.may_have_begun_since(since));
        Ok(last)
    }

    pub fn or_unread(self) -> Result<Option<Record>, Error> {
        match self.lost.into_iter().find(|one| one.kind.is_some()) {
            Some(lost) => Err(Error::Unread(lost.line)),
            None => Ok(self.read),
        }
    }
}

impl LostSession {
    fn of(row: &UnreadRow) -> Result<Option<Self>, Error> {
        if !row.ended {
            return match row.kind {
                Some(_) => Err(Error::Unread(row.to_string())),
                None => Ok(None),
            };
        }
        row.log_once();
        Ok(Some(Self {
            id: row.id.clone(),
            kind: row.kind,
            began: row.run.began,
            line: row.to_string(),
        }))
    }

    fn may_have_begun_since(&self, since: Option<i64>) -> bool {
        match (self.began, since) {
            (Some(began), Some(since)) => began >= since,
            _ => true,
        }
    }

    pub fn done_since(&self, conn: &impl AsRx) -> Result<bool, Error> {
        self.began.map_or(Ok(false), |began| {
            Record::job_done_since(conn, &self.id, began)
        })
    }
}

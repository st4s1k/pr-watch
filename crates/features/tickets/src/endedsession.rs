use prw_sessions::record::Record;

use crate::rules::ended::LastEnd;

#[derive(Debug, PartialEq, Eq)]
pub enum EndedSession {
    GoesOn(Box<Record>),
    Unread,
}

impl EndedSession {
    pub(crate) fn of(read: Option<Record>) -> Self {
        read.map_or(Self::Unread, |session| Self::GoesOn(Box::new(session)))
    }

    pub(crate) fn record(&self) -> Option<&Record> {
        match self {
            Self::GoesOn(session) => Some(session),
            Self::Unread => None,
        }
    }

    pub(crate) fn end_of(ended: Option<&Self>) -> LastEnd {
        match ended {
            None => LastEnd::None,
            Some(Self::Unread) => LastEnd::Unread,
            Some(Self::GoesOn(session)) if session.restarted => LastEnd::Second,
            Some(Self::GoesOn(_)) => LastEnd::First,
        }
    }
}

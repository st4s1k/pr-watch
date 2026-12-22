use std::fmt::{Display, Formatter, Result};

const QUEUED: &str = " bugs queued";
const UNREAD: &str = "the bugs lane could not be read";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BugsHold {
    Queued(usize),
    Unread,
}

impl BugsHold {
    pub fn of(bugs: Option<usize>) -> Option<Self> {
        match bugs {
            Some(0) => None,
            Some(bugs) => Some(Self::Queued(bugs)),
            None => Some(Self::Unread),
        }
    }

    pub fn said(words: &str) -> Option<Self> {
        if words == UNREAD {
            return Some(Self::Unread);
        }
        words.strip_suffix(QUEUED)?.parse().ok().map(Self::Queued)
    }
}

impl Display for BugsHold {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::Queued(bugs) => write!(f, "{bugs}{QUEUED}"),
            Self::Unread => f.write_str(UNREAD),
        }
    }
}

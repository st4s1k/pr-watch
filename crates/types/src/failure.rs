use crate::accountid::BadAccountId;
use crate::commitsha::BadCommitSha;
use crate::conversationid::BadConversationId;
use crate::gitlogin::BadGitLogin;
use crate::prkey::NotAKey;
use crate::reponame::BadRepoName;
use crate::reporef::BadRepoRef;
use crate::reposlug::BadRepoSlug;
use crate::sessionid::BadSessionId;
use crate::statedir::StateDirError;
use crate::ticketkey::BadTicketKey;

#[derive(Debug, PartialEq, Eq)]
pub struct Failure {
    pub code: u8,
    pub line: String,
    pub network: bool,
    pub store: bool,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.line)
    }
}

pub type Reply = Result<String, Failure>;

pub fn refused(line: impl std::fmt::Display) -> Failure {
    Failure {
        code: 1,
        line: line.to_string(),
        network: false,
        store: false,
    }
}

pub fn usage(line: impl std::fmt::Display) -> Failure {
    Failure {
        code: 2,
        line: line.to_string(),
        network: false,
        store: false,
    }
}

pub const STALE: u8 = 4;

pub fn stale(line: impl std::fmt::Display) -> Failure {
    Failure {
        code: STALE,
        line: line.to_string(),
        network: false,
        store: false,
    }
}

impl Failure {
    pub fn is_stale(&self) -> bool {
        self.code == STALE
    }

    #[must_use]
    pub fn as_network(mut self) -> Failure {
        self.network = true;
        self
    }

    #[must_use]
    pub fn as_store(mut self) -> Failure {
        self.store = true;
        self
    }
}

impl From<NotAKey> for Failure {
    fn from(bad: NotAKey) -> Failure {
        refused(bad.to_string())
    }
}

impl From<BadTicketKey> for Failure {
    fn from(bad: BadTicketKey) -> Failure {
        refused(bad.to_string())
    }
}

impl From<BadRepoName> for Failure {
    fn from(bad: BadRepoName) -> Failure {
        refused(bad.to_string())
    }
}

impl From<BadRepoRef> for Failure {
    fn from(bad: BadRepoRef) -> Failure {
        refused(bad.to_string())
    }
}

impl From<BadRepoSlug> for Failure {
    fn from(bad: BadRepoSlug) -> Failure {
        refused(bad.to_string())
    }
}

impl From<BadCommitSha> for Failure {
    fn from(bad: BadCommitSha) -> Failure {
        refused(bad.to_string())
    }
}

impl From<BadConversationId> for Failure {
    fn from(bad: BadConversationId) -> Failure {
        refused(bad.to_string())
    }
}

impl From<BadSessionId> for Failure {
    fn from(bad: BadSessionId) -> Failure {
        refused(bad.to_string())
    }
}

impl From<BadAccountId> for Failure {
    fn from(bad: BadAccountId) -> Failure {
        refused(bad.to_string())
    }
}

impl From<BadGitLogin> for Failure {
    fn from(bad: BadGitLogin) -> Failure {
        refused(bad.to_string())
    }
}

impl From<StateDirError> for Failure {
    fn from(why: StateDirError) -> Failure {
        usage(why)
    }
}

impl From<rusqlite::Error> for Failure {
    fn from(why: rusqlite::Error) -> Failure {
        usage(format!("pr-watch.db: {why}")).as_store()
    }
}

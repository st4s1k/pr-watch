use prw_store::store::SqlError;
use prw_types::failure::Failure;

use crate::draftunread::DraftUnread;

#[derive(Debug, thiserror::Error)]
pub enum MadeInChatUnread {
    #[error("{0}")]
    Store(Failure),
    #[error("{why}, in chat {chat}")]
    Draft {
        chat: String,
        #[source]
        why: DraftUnread,
    },
}

impl From<Failure> for MadeInChatUnread {
    fn from(why: Failure) -> Self {
        Self::Store(why)
    }
}

impl From<SqlError> for MadeInChatUnread {
    fn from(why: SqlError) -> Self {
        Self::Store(why.into())
    }
}

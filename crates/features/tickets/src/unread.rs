use std::fmt::Display;

use prw_types::failure::Failure;

use crate::Error;

#[derive(Debug)]
pub(crate) enum Unread {
    BuildWaits(Failure),
    Claims(Failure),
    MadeInChat(Failure),
    PullRequests(Error),
    Steps(Failure),
}

impl Unread {
    pub(crate) fn line(&self, so: &str) -> String {
        let (what, why): (_, &dyn Display) = match self {
            Self::BuildWaits(why) => ("waits of Build by itself", why),
            Self::Claims(why) => ("claims", why),
            Self::MadeInChat(why) => ("tickets made in a chat", why),
            Self::PullRequests(why) => ("pull requests", why),
            Self::Steps(why) => ("steps", why),
        };
        format!("the {what} cannot be read: {so} in this check ({why})")
    }
}

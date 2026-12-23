use std::fmt::Display;

use prw_core::log;
use prw_core::session::{start, Tool};
use prw_types::failure::Failure;

use crate::madeinchatunread::MadeInChatUnread;
use crate::Error;

#[derive(Debug)]
pub(crate) enum Unread {
    BuildWaits(Failure),
    Checkouts(std::io::Error),
    Claims(Failure),
    MadeInChat(MadeInChatUnread),
    OwedPlans(Failure),
    PartNotes(Failure),
    PullRequests(Error),
    Sessions(prw_sessions::Error),
    Steps(Failure),
}

impl Unread {
    pub(crate) fn line(&self, so: &str) -> String {
        let (what, why) = self.what_and_why();
        format!("the {what} cannot be read: {so} in this check ({why})")
    }

    pub(crate) fn what(&self) -> &'static str {
        self.what_and_why().0
    }

    pub(crate) fn fix(&self) -> String {
        match self {
            Self::MadeInChat(MadeInChatUnread::Draft { chat, .. }) => Self::fix_of_draft(chat),
            Self::BuildWaits(_)
            | Self::Checkouts(_)
            | Self::Claims(_)
            | Self::MadeInChat(MadeInChatUnread::Store(_))
            | Self::OwedPlans(_)
            | Self::PartNotes(_)
            | Self::PullRequests(_)
            | Self::Sessions(_)
            | Self::Steps(_) => "PR Watch tries again at the next check.".to_string(),
        }
    }

    fn fix_of_draft(chat: &str) -> String {
        let program = start::tool(Tool::TicketWorkflow).map_or_else(
            |_| Tool::TicketWorkflow.binary().to_string(),
            |path| format!("\"{}\"", path.display()),
        );
        format!(
            "A ticket draft is damaged. If its Create got no answer, Plan by itself may start the ticket Jira made after you discard the draft. To discard it, run this in a terminal: {program} ticket-draft {chat} discard"
        )
    }

    fn what_and_why(&self) -> (&'static str, &dyn Display) {
        match self {
            Self::BuildWaits(why) => ("waits of Build by itself", why),
            Self::Checkouts(why) => ("checkouts' folders", why),
            Self::Claims(why) => ("claims", why),
            Self::MadeInChat(why) => ("tickets made in a chat", why),
            Self::OwedPlans(why) => ("plans still to start", why),
            Self::PartNotes(why) => ("notes on tickets' parts", why),
            Self::PullRequests(why) => ("pull requests", why),
            Self::Sessions(why) => ("sessions", why),
            Self::Steps(why) => ("steps", why),
        }
    }

    pub(crate) fn why(&self) -> String {
        let (what, why) = self.what_and_why();
        format!("the {what} could not be read: {why}")
    }

    pub(crate) fn or_waits<T>(read: Result<T, Self>, step: &str) -> Option<T> {
        read.map_err(|unread| {
            let (what, why) = unread.what_and_why();
            log::action(&format!("{step} waits: the {what} cannot be read: {why}"));
        })
        .ok()
    }
}

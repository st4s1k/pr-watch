use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_sessions::options::Pass;
use prw_store::store::Db;
use prw_types::failure::Failure;

use crate::pass::ReviewPass;
use crate::refschange::RefsChange;
use crate::rules::pass::ByHand;
use crate::textpass::TextPass;
use crate::ticketmark::{TicketMark, Why};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangedSince {
    pub head_read: Option<String>,
}

impl ChangedSince {
    fn is_at(&self, head: &str) -> bool {
        self.head_read.as_deref() == Some(head)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    pub ticket: Option<TicketMark>,
    pub text: Option<ChangedSince>,
    pub references: Option<ChangedSince>,
}

impl Marks {
    pub fn of(conn: &Db, key: &str) -> Result<Self, Failure> {
        Ok(Self {
            ticket: TicketMark::of(conn, key)?,
            text: TextPass::mark(conn, key)?,
            references: RefsChange::mark(conn, key)?,
        })
    }

    pub fn any(&self) -> bool {
        self.ticket.is_some() || self.text.is_some() || self.references.is_some()
    }

    fn short_at(&self, head: &str) -> Option<ReadScope> {
        match (&self.ticket, &self.text, &self.references) {
            (None, Some(text), None) if text.is_at(head) => Some(ReadScope::TextOnly),
            (None, None, Some(refs)) if refs.is_at(head) => Some(ReadScope::ReferencesOnly),
            _ => None,
        }
    }

    fn last_read(&self) -> Option<&String> {
        [&self.text, &self.references]
            .into_iter()
            .find_map(|mark| mark.as_ref()?.head_read.as_ref())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadScope {
    Whole { reviewed: Option<String> },
    SincePush { reviewed: String },
    SameHead { reviewed: String, why: Why },
    TextOnly,
    ReferencesOnly,
}

impl ReadScope {
    pub fn of_running(ctx: &Ctx, picture: &Picture, marks: &Marks) -> Result<Self, Failure> {
        let by_hand = ReviewPass::of(&picture.key).asked(ctx)?;
        Ok(Self::of(picture, marks, by_hand))
    }

    pub fn of(picture: &Picture, marks: &Marks, by_hand: ByHand) -> Self {
        let head = picture.head_str();
        let ticket = marks
            .ticket
            .as_ref()
            .and_then(|mark| Some((mark.head.as_ref()?, mark.why)));
        let reviewed = picture
            .private_head
            .as_ref()
            .map(ToString::to_string)
            .or_else(|| ticket.map(|(head, _)| head.clone()));
        if by_hand == ByHand::Whole {
            return Self::Whole {
                reviewed: reviewed.or_else(|| marks.last_read().cloned()),
            };
        }
        if let Some(short) = marks.short_at(head) {
            return short;
        }
        match (reviewed, ticket) {
            (Some(reviewed), _) if reviewed != head => Self::SincePush { reviewed },
            (Some(reviewed), Some((_, why))) => Self::SameHead { reviewed, why },
            (reviewed, _) => Self::Whole { reviewed },
        }
    }

    pub fn is_short(&self) -> bool {
        match self {
            Self::TextOnly | Self::ReferencesOnly => true,
            Self::Whole { .. } | Self::SincePush { .. } | Self::SameHead { .. } => false,
        }
    }

    pub fn is_recheck(&self) -> bool {
        match self {
            Self::SincePush { .. } | Self::SameHead { .. } => true,
            Self::Whole { .. } | Self::TextOnly | Self::ReferencesOnly => false,
        }
    }

    pub fn reviewed(&self) -> Option<&str> {
        match self {
            Self::Whole { reviewed } => reviewed.as_deref(),
            Self::SincePush { reviewed } | Self::SameHead { reviewed, .. } => Some(reviewed),
            Self::TextOnly | Self::ReferencesOnly => None,
        }
    }

    pub fn pass(&self) -> Pass {
        match self {
            Self::TextOnly => Pass::Description,
            Self::SincePush { .. } | Self::SameHead { .. } => Pass::MineRecheck,
            Self::Whole { .. } | Self::ReferencesOnly => Pass::MineFirst,
        }
    }
}

#[cfg(test)]
#[path = "tests/readscope.rs"]
mod tests;

use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_types::failure::Failure;

use crate::pass::ReviewPass;
use crate::rules::pass::ByHand;
use crate::ticketmark::{TicketMark, Why};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadScope {
    Whole { reviewed: Option<String> },
    SincePush { reviewed: String },
    SameHead { reviewed: String, why: Why },
}

impl ReadScope {
    pub fn of_running(
        ctx: &Ctx,
        picture: &Picture,
        mark: Option<&TicketMark>,
    ) -> Result<Self, Failure> {
        let by_hand = ReviewPass::of(&picture.key).asked(ctx)?;
        Ok(Self::of(picture, mark, by_hand))
    }

    pub fn of(picture: &Picture, mark: Option<&TicketMark>, by_hand: ByHand) -> Self {
        let kept = mark.and_then(|mark| mark.head.as_ref().map(|head| (head, mark.why)));
        let reviewed = match (&picture.private_head, kept) {
            (Some(head), _) => head.to_string(),
            (None, Some((head, _))) => head.clone(),
            (None, None) => return ReadScope::Whole { reviewed: None },
        };
        if by_hand == ByHand::Whole && mark.is_some() {
            return ReadScope::Whole {
                reviewed: Some(reviewed),
            };
        }
        if reviewed != picture.head_str() {
            return ReadScope::SincePush { reviewed };
        }
        match kept {
            Some((_, why)) => ReadScope::SameHead { reviewed, why },
            None => ReadScope::Whole {
                reviewed: Some(reviewed),
            },
        }
    }

    pub fn is_recheck(&self) -> bool {
        match self {
            ReadScope::Whole { .. } => false,
            ReadScope::SincePush { .. } | ReadScope::SameHead { .. } => true,
        }
    }

    pub fn reviewed(&self) -> Option<&str> {
        match self {
            ReadScope::Whole { reviewed } => reviewed.as_deref(),
            ReadScope::SincePush { reviewed } | ReadScope::SameHead { reviewed, .. } => {
                Some(reviewed)
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/readscope.rs"]
mod tests;

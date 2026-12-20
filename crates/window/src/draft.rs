use crate::chattext::{Block, ChatText};
use crate::draftwords::DraftWords;
pub use prw_answers::newticket::{
    DraftBefore as Before, DraftChange as Change, DraftPress, DraftRead, DraftSaid as Said,
    DraftWritten,
};
use std::ops::{Deref, DerefMut};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    pub inner: prw_answers::newticket::Draft,
    pub words: DraftWords,
    pub blocks: Vec<Block>,
}

impl Draft {
    pub fn parse(body: &serde_json::Value) -> Result<Draft, serde_json::Error> {
        prw_answers::newticket::Draft::parse_value(body).map(Self::from_answer)
    }

    pub fn from_answer(inner: prw_answers::newticket::Draft) -> Draft {
        let words = DraftWords::of(&inner);
        let blocks = if inner.body.diff.is_none() {
            ChatText::blocks(&inner.body.body)
        } else {
            Vec::new()
        };
        Draft {
            inner,
            words,
            blocks,
        }
    }

    pub fn link_key(link: &str) -> &str {
        prw_answers::newticket::Draft::link_key(link)
    }
}

impl Deref for Draft {
    type Target = prw_answers::newticket::Draft;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl DerefMut for Draft {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

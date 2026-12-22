use crate::chattext::{Block, ChatText};
use crate::draftwords::DraftWords;
pub use prw_answers::newticket::{
    DraftBefore as Before, DraftChange as Change, DraftPress, DraftRead, DraftSaid as Said,
    DraftWritten,
};
use prw_ui::draftrow::NO_TITLE;
use std::ops::{Deref, DerefMut};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    pub inner: prw_answers::newticket::Draft,
    pub words: DraftWords,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedDraft {
    pub title: String,
    pub links: Vec<String>,
    pub version: i64,
}

impl NamedDraft {
    pub fn what_goes(&self) -> String {
        let title = if self.title.is_empty() {
            NO_TITLE
        } else {
            &self.title
        };
        let links = if self.links.is_empty() {
            String::new()
        } else {
            let word = if self.links.len() == 1 {
                "link"
            } else {
                "links"
            };
            format!(" and its {word}: {}", self.links.join(", "))
        };
        format!("\"{title}\" goes, with its text{links}. This cannot be undone.")
    }
}

impl Draft {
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

    pub fn named(&self) -> NamedDraft {
        NamedDraft {
            title: self.summary.clone(),
            links: self.links.clone(),
            version: self.version,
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

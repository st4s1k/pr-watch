use crate::adfmark::AdfMark;
use crate::adfpart::{AdfPicture, Part};
use crate::chattext::{Block, ChatText};
use crate::expand::Comment;
use prw_types::loads::{Load, Loads};
use serde_json::Value;

pub struct ShownPart {
    pub blocks: Vec<Block>,
    pub pictures: Vec<AdfPicture>,
}

impl ShownPart {
    pub fn all(doc: &Value) -> Vec<ShownPart> {
        AdfMark::parts(doc).into_iter().map(Self::of).collect()
    }

    pub fn of_comment(one: &Comment) -> Vec<ShownPart> {
        if one.body.is_null() {
            vec![Self::of(Part {
                markdown: one.markdown.clone(),
                pictures: Vec::new(),
            })]
        } else {
            Self::all(&one.body)
        }
    }

    fn of(part: Part) -> ShownPart {
        Loads::note(Load::TicketText);
        ShownPart {
            blocks: ChatText::blocks(&part.markdown),
            pictures: part.pictures,
        }
    }
}

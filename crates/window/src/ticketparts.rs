use crate::adfmark::AdfMark;
use crate::adfpart::{AdfPicture, Part};
use crate::chattext::{Block, ChatText};
use crate::expand::Comment;
use serde_json::Value;
use std::collections::HashMap;

pub struct ShownPart {
    pub blocks: Vec<Block>,
    pub pictures: Vec<AdfPicture>,
}

impl ShownPart {
    fn all(doc: &Value) -> Vec<ShownPart> {
        AdfMark::parts(doc).into_iter().map(Self::of).collect()
    }

    fn of(part: Part) -> ShownPart {
        ShownPart {
            blocks: ChatText::blocks(&part.markdown),
            pictures: part.pictures,
        }
    }
}

#[derive(Default)]
pub struct TicketParts {
    described: Option<(Value, Vec<ShownPart>)>,
    said: HashMap<String, Vec<ShownPart>>,
}

impl TicketParts {
    pub fn description(&mut self, doc: &Value) -> &[ShownPart] {
        if self.described.as_ref().is_none_or(|(kept, _)| kept != doc) {
            self.described = Some((doc.clone(), ShownPart::all(doc)));
        }
        self.described
            .as_ref()
            .map_or(&[], |(_, parts)| parts.as_slice())
    }

    pub fn comment(&mut self, one: &Comment) -> &[ShownPart] {
        self.said.entry(one.id.clone()).or_insert_with(|| {
            if one.body.is_null() {
                vec![ShownPart::of(Part {
                    markdown: one.markdown.clone(),
                    pictures: Vec::new(),
                })]
            } else {
                ShownPart::all(&one.body)
            }
        })
    }
}

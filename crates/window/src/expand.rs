use crate::adfmark::AdfMark;
use crate::chattext::{Block, ChatText};
use crate::prw::Prw;
use crate::reading::Reading as PollReading;
pub use prw_answers::tickets::{Comment, Comments};
use serde_json::Value;
use std::sync::mpsc::Receiver;

type Reading = Receiver<Result<Comments, String>>;

pub struct ExpandView {
    pub key: String,
    pub comments: Option<Result<Comments, String>>,
    reading: Option<Reading>,
    described: Option<(Value, Vec<Block>)>,
}

impl ExpandView {
    pub fn open(prw: &dyn Prw, key: String) -> ExpandView {
        let reading = Some(prw.comments(key.clone()));
        ExpandView {
            key,
            comments: None,
            reading,
            described: None,
        }
    }

    pub fn poll(&mut self) {
        let Some(receiver) = &self.reading else {
            return;
        };
        let Some(result) = PollReading::recv(receiver, "Reading the comments") else {
            return;
        };
        self.reading = None;
        self.comments = Some(result.map(|mut all| {
            for one in &mut all.rows {
                one.markdown = AdfMark::markdown(&one.body);
            }
            all
        }));
    }

    pub fn description(&mut self, doc: &Value) -> &[Block] {
        if self.described.as_ref().is_none_or(|(kept, _)| kept != doc) {
            let markdown = AdfMark::markdown(doc);
            self.described = Some((doc.clone(), ChatText::blocks(&markdown)));
        }
        self.described
            .as_ref()
            .map_or(&[], |(_, blocks)| blocks.as_slice())
    }
}

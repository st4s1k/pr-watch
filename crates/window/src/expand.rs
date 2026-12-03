use crate::adfmark::AdfMark;
use crate::prw::Prw;
use egui_commonmark::CommonMarkCache;
use serde::Deserialize;
use serde_json::Value;
use std::sync::mpsc::{Receiver, TryRecvError};

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Comment {
    pub key: String,
    pub id: String,
    pub who: String,
    pub full: String,
    pub url: String,
    pub parent: Option<String>,
    pub body: Value,
    #[serde(skip)]
    pub markdown: String,
}

impl Comment {
    pub fn when(&self) -> String {
        self.full
            .get(..16)
            .map_or_else(|| self.full.clone(), |day| day.replace('T', " "))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Comments {
    pub ok: Option<bool>,
    pub message: String,
    pub rows: Vec<Comment>,
}

impl Comments {
    pub fn parse(body: &str) -> Result<Comments, serde_json::Error> {
        serde_json::from_str(body)
    }

    pub fn failure(&self) -> Option<&str> {
        (self.ok == Some(false)).then_some(self.message.as_str())
    }

    pub fn threads_of(&self, key: &str) -> Vec<(&Comment, Vec<&Comment>)> {
        let own: Vec<&Comment> = self.rows.iter().filter(|row| row.key == key).collect();
        let first = |one: &Comment| {
            one.parent.as_ref().is_none_or(|parent| {
                !own.iter()
                    .any(|row| &row.id == parent && row.parent.is_none())
            })
        };
        own.iter()
            .filter(|one| first(one))
            .map(|one| {
                let replies = own
                    .iter()
                    .filter(|reply| reply.parent.as_deref() == Some(one.id.as_str()))
                    .copied()
                    .collect();
                (*one, replies)
            })
            .collect()
    }

    pub fn count_of(&self, key: &str) -> usize {
        self.rows.iter().filter(|row| row.key == key).count()
    }
}

type Reading = Receiver<Result<Comments, String>>;

pub struct ExpandView {
    pub key: String,
    pub comments: Option<Result<Comments, String>>,
    pub cache: CommonMarkCache,
    reading: Option<Reading>,
    described: Option<(Value, String)>,
}

impl ExpandView {
    pub fn open(prw: &dyn Prw, key: String) -> ExpandView {
        let reading = Some(prw.comments(key.clone()));
        ExpandView {
            key,
            comments: None,
            cache: CommonMarkCache::default(),
            reading,
            described: None,
        }
    }

    pub fn poll(&mut self) {
        let Some(receiver) = &self.reading else {
            return;
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                Err("Reading the comments ended without an answer".into())
            }
        };
        self.reading = None;
        self.comments = Some(result.map(|mut all| {
            for one in &mut all.rows {
                one.markdown = AdfMark::markdown(&one.body);
            }
            all
        }));
    }

    pub fn description(&mut self, doc: &Value) -> (&str, &mut CommonMarkCache) {
        if self.described.as_ref().is_none_or(|(kept, _)| kept != doc) {
            self.described = Some((doc.clone(), AdfMark::markdown(doc)));
        }
        let markdown = self.described.as_ref().map_or("", |(_, markdown)| markdown);
        (markdown, &mut self.cache)
    }
}

use crate::prw::Prw;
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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub link: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Paragraph,
    Heading,
    Item(usize),
    Code,
    Quote,
    Rule,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub kind: BlockKind,
    pub marker: String,
    pub runs: Vec<Run>,
}

pub struct Adf;

impl Adf {
    pub fn blocks(body: &Value) -> Vec<Block> {
        let mut out = Vec::new();
        match body {
            Value::String(words) => {
                out.push(Self::block(BlockKind::Paragraph, vec![Self::plain(words)]))
            }
            Value::Object(_) => Self::node(body, 0, &mut out),
            _ => {}
        }
        out
    }

    fn plain(text: &str) -> Run {
        Run {
            text: text.to_string(),
            ..Run::default()
        }
    }

    fn block(kind: BlockKind, runs: Vec<Run>) -> Block {
        Block {
            kind,
            marker: String::new(),
            runs,
        }
    }

    fn children(node: &Value) -> impl Iterator<Item = &Value> {
        node["content"].as_array().into_iter().flatten()
    }

    fn node(node: &Value, depth: usize, out: &mut Vec<Block>) {
        match node["type"].as_str().unwrap_or("") {
            "paragraph" => out.push(Self::block(BlockKind::Paragraph, Self::runs(node))),
            "heading" => out.push(Self::block(BlockKind::Heading, Self::runs(node))),
            "codeBlock" => out.push(Self::block(
                BlockKind::Code,
                vec![Run {
                    text: Self::children(node)
                        .filter_map(|one| one["text"].as_str())
                        .collect(),
                    code: true,
                    ..Run::default()
                }],
            )),
            "rule" => out.push(Self::block(BlockKind::Rule, Vec::new())),
            "bulletList" | "orderedList" => {
                let ordered = node["type"] == "orderedList";
                for (n, item) in Self::children(node).enumerate() {
                    let marker = if ordered {
                        format!("{}.", n + 1)
                    } else {
                        "\u{2022}".to_string()
                    };
                    Self::item(item, depth, &marker, out);
                }
            }
            "blockquote" | "panel" => {
                let from = out.len();
                for one in Self::children(node) {
                    Self::node(one, depth, out);
                }
                for block in &mut out[from..] {
                    if block.kind == BlockKind::Paragraph {
                        block.kind = BlockKind::Quote;
                    }
                }
            }
            "table" => {
                for row in Self::children(node) {
                    let cells: Vec<String> = Self::children(row)
                        .map(|cell| {
                            Self::children(cell)
                                .flat_map(Self::runs)
                                .map(|run| run.text)
                                .collect::<String>()
                        })
                        .collect();
                    out.push(Self::block(
                        BlockKind::Paragraph,
                        vec![Self::plain(&cells.join("  |  "))],
                    ));
                }
            }
            _ => {
                if node["content"].is_array() {
                    for one in Self::children(node) {
                        Self::node(one, depth, out);
                    }
                } else if let Some(words) = node["text"].as_str() {
                    out.push(Self::block(BlockKind::Paragraph, vec![Self::plain(words)]));
                }
            }
        }
    }

    fn item(item: &Value, depth: usize, marker: &str, out: &mut Vec<Block>) {
        let mut first = true;
        for one in Self::children(item) {
            if matches!(one["type"].as_str(), Some("bulletList" | "orderedList")) {
                Self::node(one, depth + 1, out);
                continue;
            }
            let mut inner = Vec::new();
            Self::node(one, depth, &mut inner);
            for mut block in inner {
                if block.kind == BlockKind::Paragraph {
                    block.kind = BlockKind::Item(depth);
                    if first {
                        block.marker = marker.to_string();
                    }
                    first = false;
                }
                out.push(block);
            }
        }
    }

    fn runs(node: &Value) -> Vec<Run> {
        Self::children(node).flat_map(Self::inline).collect()
    }

    fn inline(node: &Value) -> Vec<Run> {
        let attrs = |name: &str| node["attrs"][name].as_str().map(str::to_string);
        match node["type"].as_str().unwrap_or("") {
            "text" => {
                let mut run = Self::plain(node["text"].as_str().unwrap_or(""));
                for mark in node["marks"].as_array().into_iter().flatten() {
                    match mark["type"].as_str().unwrap_or("") {
                        "strong" => run.bold = true,
                        "em" => run.italic = true,
                        "code" => run.code = true,
                        "link" => run.link = Self::safe(mark["attrs"]["href"].as_str()),
                        _ => {}
                    }
                }
                vec![run]
            }
            "hardBreak" => vec![Self::plain("\n")],
            "mention" => vec![Self::plain(&attrs("text").unwrap_or_default())],
            "emoji" => vec![Self::plain(
                &attrs("text")
                    .or_else(|| attrs("shortName"))
                    .unwrap_or_default(),
            )],
            "inlineCard" => {
                let url = attrs("url").unwrap_or_default();
                vec![Run {
                    link: Self::safe(Some(&url)),
                    text: url,
                    ..Run::default()
                }]
            }
            _ => Self::children(node).flat_map(Self::inline).collect(),
        }
    }

    fn safe(href: Option<&str>) -> Option<String> {
        let href = href?;
        let lower = href.to_ascii_lowercase();
        ["http://", "https://", "mailto:"]
            .iter()
            .any(|start| lower.starts_with(start))
            .then(|| href.to_string())
    }
}

type Reading = Receiver<Result<Comments, String>>;

pub struct ExpandView {
    pub key: String,
    pub comments: Option<Result<Comments, String>>,
    pub adding: bool,
    reading: Option<Reading>,
}

impl ExpandView {
    pub fn open(prw: &dyn Prw, key: String) -> ExpandView {
        let reading = Some(prw.comments(key.clone()));
        ExpandView {
            key,
            comments: None,
            adding: false,
            reading,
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
        self.comments = Some(result);
    }
}

// Expand: the whole ticket in a dialog, as Jira shows it. The data: the Jira comments of the ticket (the wire type of `GET
// /api/tickets/comments`), Jira's own document format (ADF) read into blocks of styled runs, and the state of the open
// dialog (which ticket, its comments and the read in flight). The facts, the decisions and the description come with the
// ticket's row (`TicketRow::side`); the window reads only the comments, as the page does. Jira's format is drawn here
// as the page's `commentbody.js` draws it, so this is the window's own drawing and not a fact `prw` works out.
use crate::prw::Prw;
use serde::Deserialize;
use serde_json::Value;
use std::sync::mpsc::{Receiver, TryRecvError};

/// One comment of a ticket: who wrote it, when (as Jira stamps it), where it is in Jira, and its body.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Comment {
    /// The ticket it is on: the story's or a subtask's.
    pub key: String,
    pub id: String,
    pub who: String,
    /// When it was written, as Jira stamps it: `2026-10-21T10:00:00.000+0200`.
    pub full: String,
    pub url: String,
    /// The id of the comment it replies to; none for a first comment.
    pub parent: Option<String>,
    /// Jira's own format (ADF), or plain words.
    pub body: Value,
}

impl Comment {
    /// When it was written as the dialog says it: the day and the minute, `2026-10-21 10:00`.
    pub fn when(&self) -> String {
        self.full
            .get(..16)
            .map_or_else(|| self.full.clone(), |day| day.replace('T', " "))
    }
}

/// The comments `prw` read from Jira, or why it could not.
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

    /// Why Jira could not be read, none when it was.
    pub fn failure(&self) -> Option<&str> {
        (self.ok == Some(false)).then_some(self.message.as_str())
    }

    /// The comments of the ticket `key` as threads, oldest first: Jira's threads are one level deep, so a comment is a reply only
    /// when its parent is a comment that has none; every other (an orphan too) is a first comment and none is lost.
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

    /// How many comments the ticket `key` has.
    pub fn count_of(&self, key: &str) -> usize {
        self.rows.iter().filter(|row| row.key == key).count()
    }
}

/// A stretch of words in one style.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    /// An address the words open, only for an http(s) or mailto one.
    pub link: Option<String>,
}

/// What a block is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Paragraph,
    Heading,
    /// A list item at this depth, with its marker ("•", "1.").
    Item(usize),
    Code,
    Quote,
    Rule,
}

/// A paragraph, heading, list item, code block or quote of a description or a comment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub kind: BlockKind,
    /// The marker before a list item; empty for any other block.
    pub marker: String,
    pub runs: Vec<Run>,
}

/// Jira's own format read into blocks.
pub struct Adf;

impl Adf {
    /// The blocks of a document (`ADF`) or of plain words. A node it does not know shows its children, else its text.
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

    /// A list item: its first paragraph carries the marker, a list inside it goes one deeper.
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

    /// The runs of a paragraph or heading: its text with its marks, a break as a new line, a mention, an emoji or a card as
    /// its words.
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

    /// A link opens only for an http(s) or mailto address; any other shows as text.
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

/// The ticket open in Expand: its key, and its comments as they were read from Jira.
pub struct ExpandView {
    pub key: String,
    pub comments: Option<Result<Comments, String>>,
    /// Add a decision is open: its box shows under the decisions.
    pub adding: bool,
    reading: Option<Reading>,
}

impl ExpandView {
    /// Opens the ticket `key` and reads its comments at once.
    pub fn open(prw: &dyn Prw, key: String) -> ExpandView {
        let reading = Some(prw.comments(key.clone()));
        ExpandView {
            key,
            comments: None,
            adding: false,
            reading,
        }
    }

    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    /// Takes the comments when they have come.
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

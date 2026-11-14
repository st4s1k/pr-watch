//! The replies under a finding or a teammate's comment on an opened My PRs card, worked out as data: each line's author,
//! time and parts, the older ones apart past the newest three, and the wait for the review's answer. The template
//! (`mine_body.html`) writes them out; a text part comes as pieces (plain, `code`, bold), so no HTML is made here.
use serde_json::{json, Value};

use crate::mineentry::{list, said, text, truthy};
use crate::mineitems::js_string;

/// The newest lines shown; the older ones fold behind words.
const SHOWN: usize = 3;

/// The lines said about one item of a card, and its wait.
pub(crate) struct Replies<'a> {
    lines: &'a [Value],
    /// `{since, why}` while the review's answer is awaited, else null.
    wait: &'a Value,
    /// "<card key> <item id>": what a line's and a part's key start with.
    place: String,
    now: i64,
}

impl<'a> Replies<'a> {
    /// A finding's: `pr.thread.threads[id]` and `pr.thread.waiting[id]`.
    pub(crate) fn of_finding(pr: &'a Value, key: &str, id: &str, now: i64) -> Replies<'a> {
        let shown = &pr["thread"];
        Replies {
            lines: list(&shown["threads"][id]),
            wait: &shown["waiting"][id],
            place: format!("{key} {id}"),
            now,
        }
    }

    /// A teammate's comment's: the thread's comments, each as a line of one text part.
    pub(crate) fn of_comment(thread: &'a Value, key: &str, now: i64) -> Replies<'a> {
        Replies {
            lines: list(&thread["comments"]),
            wait: &Value::Null,
            place: format!("{key} {}", js_string(&thread["id"])),
            now,
        }
    }

    /// One line as the template writes it; `n` is its place among all the lines.
    fn line(&self, said_line: &Value, n: usize) -> Value {
        let key = format!("{} {n}", self.place);
        let parts: Vec<Value> = self.parts(said_line, &key);
        // a comment's line has its author as `by` and its words as `text`
        let (who, at) = match truthy(&said_line["who"]) {
            true => (text(&said_line["who"]), &said_line["at"]),
            false => (text(&said_line["by"]), &said_line["at"]),
        };
        json!({"who": who, "at": said(at, self.now), "key": key, "parts": parts})
    }

    fn parts(&self, said_line: &Value, key: &str) -> Vec<Value> {
        if !truthy(&said_line["parts"]) && said_line["text"].is_string() {
            return vec![json!({"kind": "text", "pieces": inline(text(&said_line["text"]))})];
        }
        let parts = list(&said_line["parts"]).iter().enumerate();
        parts
            .filter_map(|(p, part)| part_of(part, &format!("{key} {p}")))
            .collect()
    }

    /// The replies from line `from` on: the older ones apart, the newest three, the wait. Null with nothing to show.
    pub(crate) fn thread(&self, from: usize) -> Value {
        let wait = truthy(self.wait);
        let all = self.lines.iter().enumerate();
        let lines: Vec<Value> = all.map(|(n, one)| self.line(one, n)).skip(from).collect();
        if lines.is_empty() && !wait {
            return Value::Null;
        }
        let cut = lines.len().saturating_sub(SHOWN);
        let (older, newest) = lines.split_at(cut);
        let earlier = match older.len() {
            0 => String::new(),
            1 => "1 earlier reply".to_string(),
            many => format!("{many} earlier replies"),
        };
        let waits = wait.then(|| {
            json!({"since": said(&self.wait["since"], self.now), "why": text(&self.wait["why"])})
        });
        json!({"older": older, "earlier": earlier, "newest": newest, "wait": waits})
    }

    /// The first line alone, a comment's text in full. Null with no line.
    pub(crate) fn first(&self) -> Value {
        self.lines
            .first()
            .map_or(Value::Null, |one| self.line(one, 0))
    }
}

/// One part of a line by its kind; a kind the card does not draw is left out.
fn part_of(part: &Value, key: &str) -> Option<Value> {
    match text(&part["kind"]) {
        "text" => Some(json!({"kind": "text", "pieces": inline(text(&part["text"]))})),
        "list" => {
            let items: Vec<Vec<Value>> = list(&part["items"])
                .iter()
                .map(|item| inline(text(item)))
                .collect();
            let start = part["start"].as_i64();
            Some(json!({"kind": "list", "start": start, "items": items}))
        }
        "code" => Some(json!({"kind": "code", "text": text(&part["text"])})),
        "diff" => Some(
            json!({"kind": "diff", "line": text(&part["line"]), "text": text(&part["text"]), "key": key}),
        ),
        _ => None,
    }
}

/// Stands for one `code` span while the bold is looked for, so bold may hold code as the page's two replaces did.
const CODE: char = '\u{E000}';

/// A text as pieces: `code` between backticks on one line, **bold** (which may hold code) between double stars, the
/// rest plain. Code is cut out first and bold looked for over the whole text, as the page did.
pub(crate) fn inline(words: &str) -> Vec<Value> {
    let (marked, codes) = cut_code(words);
    let mut codes = codes.into_iter();
    let mut pieces = Vec::new();
    let mut rest = marked.as_str();
    while let Some(open) = rest.find("**") {
        let after = &rest[open + 2..];
        let close = after.find("**").filter(|close| *close > 0);
        let inner = close
            .map(|close| &after[..close])
            .filter(|inner| !inner.contains(['*', '\n']));
        match (inner, close) {
            (Some(inner), Some(close)) => {
                plain(&rest[..open], &mut codes, &mut pieces);
                let mut held = Vec::new();
                plain(inner, &mut codes, &mut held);
                pieces.push(json!({"kind": "b", "pieces": held}));
                rest = &after[close + 2..];
            }
            _ => {
                // one star on, as a pattern would: `***word***` keeps its bold
                plain(&rest[..=open], &mut codes, &mut pieces);
                rest = &rest[open + 1..];
            }
        }
    }
    plain(rest, &mut codes, &mut pieces);
    pieces
}

/// The words with each `code` span taken out for a mark, and the spans in order.
fn cut_code(words: &str) -> (String, Vec<String>) {
    let (mut marked, mut codes) = (String::new(), Vec::new());
    let mut rest = words;
    while let Some(open) = rest.find('`') {
        let after = &rest[open + 1..];
        let close = after
            .find('`')
            .filter(|close| *close > 0 && !after[..*close].contains('\n'));
        match close {
            Some(close) => {
                marked.push_str(&rest[..open]);
                marked.push(CODE);
                codes.push(after[..close].to_string());
                rest = &after[close + 1..];
            }
            None => {
                marked.push_str(&rest[..=open]);
                rest = after;
            }
        }
    }
    marked.push_str(rest);
    (marked, codes)
}

/// Plain words as pieces, each mark given back as its code, the next of `codes`.
fn plain(words: &str, codes: &mut impl Iterator<Item = String>, pieces: &mut Vec<Value>) {
    for (n, part) in words.split(CODE).enumerate() {
        if n > 0 {
            let code = codes.next().unwrap_or_default();
            pieces.push(json!({"kind": "code", "text": code}));
        }
        if !part.is_empty() {
            pieces.push(json!({"kind": "text", "text": part}));
        }
    }
}

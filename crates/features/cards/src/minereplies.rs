use prw_answers::foldopens::{ReplyLine, ReplyPart, ReplyThread, ReplyWait};
use prw_answers::myprs::Piece;
use serde_json::Value;

use crate::mineentry::{list, said, text, truthy};
use crate::mineitems::js_string;

const SHOWN: usize = 3;

pub(crate) struct Replies<'a> {
    lines: &'a [Value],
    wait: &'a Value,
    place: String,
    now: i64,
}

impl<'a> Replies<'a> {
    pub(crate) fn of_finding(pr: &'a Value, key: &str, id: &str, now: i64) -> Replies<'a> {
        let shown = &pr["thread"];
        Replies {
            lines: list(&shown["threads"][id]),
            wait: &shown["waiting"][id],
            place: format!("{key} {id}"),
            now,
        }
    }

    pub(crate) fn of_comment(thread: &'a Value, key: &str, now: i64) -> Replies<'a> {
        Replies {
            lines: list(&thread["comments"]),
            wait: &Value::Null,
            place: format!("{key} {}", js_string(&thread["id"])),
            now,
        }
    }

    fn line(&self, said_line: &Value, n: usize) -> ReplyLine {
        let key = format!("{} {n}", self.place);
        let parts = Self::parts(said_line, &key);
        let (who, at) = if truthy(&said_line["who"]) {
            (text(&said_line["who"]), &said_line["at"])
        } else {
            (text(&said_line["by"]), &said_line["at"])
        };
        ReplyLine {
            who: who.to_string(),
            at: said(at, self.now),
            key,
            parts,
        }
    }

    fn parts(said_line: &Value, key: &str) -> Vec<ReplyPart> {
        if !truthy(&said_line["parts"]) && said_line["text"].is_string() {
            return vec![ReplyPart::Text {
                pieces: Piece::parse(text(&said_line["text"])),
            }];
        }
        list(&said_line["parts"])
            .iter()
            .enumerate()
            .filter_map(|(p, part)| part_of(part, &format!("{key} {p}")))
            .collect()
    }

    pub(crate) fn thread(&self, from: usize) -> Option<ReplyThread> {
        let wait = truthy(self.wait);
        let mut lines: Vec<ReplyLine> = self
            .lines
            .iter()
            .enumerate()
            .map(|(n, one)| self.line(one, n))
            .skip(from)
            .collect();
        if lines.is_empty() && !wait {
            return None;
        }
        let cut = lines.len().saturating_sub(SHOWN);
        let newest = lines.split_off(cut);
        let older = lines;
        let earlier = match older.len() {
            0 => String::new(),
            1 => "1 earlier reply".to_string(),
            many => format!("{many} earlier replies"),
        };
        let waits = wait.then(|| ReplyWait {
            since: said(&self.wait["since"], self.now),
            why: text(&self.wait["why"]).to_string(),
        });
        Some(ReplyThread {
            older,
            earlier,
            newest,
            wait: waits,
        })
    }

    pub(crate) fn first(&self) -> Option<ReplyLine> {
        self.lines.first().map(|one| self.line(one, 0))
    }
}

fn part_of(part: &Value, key: &str) -> Option<ReplyPart> {
    match text(&part["kind"]) {
        "text" => Some(ReplyPart::Text {
            pieces: Piece::parse(text(&part["text"])),
        }),
        "list" => Some(ReplyPart::List {
            start: part["start"].as_i64(),
            items: list(&part["items"])
                .iter()
                .map(|item| Piece::parse(text(item)))
                .collect(),
        }),
        "code" => Some(ReplyPart::Code {
            text: text(&part["text"]).to_string(),
        }),
        "diff" => Some(ReplyPart::Diff {
            line: text(&part["line"]).to_string(),
            text: text(&part["text"]).to_string(),
            key: key.to_string(),
        }),
        _ => None,
    }
}

use prw_core::inline::inline;
use serde_json::{json, Value};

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

    fn line(&self, said_line: &Value, n: usize) -> Value {
        let key = format!("{} {n}", self.place);
        let parts: Vec<Value> = self.parts(said_line, &key);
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

    pub(crate) fn first(&self) -> Value {
        self.lines
            .first()
            .map_or(Value::Null, |one| self.line(one, 0))
    }
}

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

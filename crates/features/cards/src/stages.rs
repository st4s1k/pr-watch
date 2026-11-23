//! The Stages map as the native window draws it, GET /api/stages: the answer of `/api/map` (a PR's, a ticket's or a
//! story's) worded for the screen, with its picture as data and lit (`stagelit`), so the window draws what it is given and
//! works out nothing. `ui/statemap/` (`maprows.js`, `maplist.js`, `mapticket.js`) is the page's own.
//!
//! {"ok", "kind": "pr" | "ticket" | "story", "sub": "KEY · title", "line": [{"t", "b"?, "tone"?}], "kept", "note", "done":
//! [row], "now": row | null, "toGo": [{"label", "who"}], "subtasks": [{"key", "title", "label", "since", "mark", "words"}],
//! "prs": [{"pr", "label"}], "picture": scene, "legend": [{"mark", "text"}]}. A row is {"key", "label", "words", "time",
//! "detail", "ids", "links"?}: `links` are the PRs of a ticket's PR open row, each a map of its own.
use prw_core::table::Registry;
use serde_json::{json, Value};

use crate::picture::Part;
use crate::stagelit::{id, when, Lit};

/// The states that come round: "3 rounds", not "3 times".
const ROUNDS: [&str; 2] = ["In review", "Reviewing now"];

/// The ticket step that lists the ticket's PRs (the step table's word for it).
const PR_OPEN: &str = "PR open";

fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap_or("")
}

fn join(parts: impl IntoIterator<Item = String>, by: &str) -> String {
    parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(by)
}

/// What a map is of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Pr,
    Ticket,
    Story,
    /// A teammate's PR you review: its ten states, never a ticket's.
    Review,
}

impl Kind {
    fn of(map: &Value) -> Kind {
        if map["subtasks"].is_array() {
            Kind::Story
        } else if map["review"].is_string() {
            Kind::Review
        } else if text(&map["now"], "part") == "step" {
            Kind::Ticket
        } else {
            Kind::Pr
        }
    }

    fn name(self) -> &'static str {
        match self {
            Kind::Pr => "pr",
            Kind::Ticket => "ticket",
            Kind::Story => "story",
            Kind::Review => "review",
        }
    }
}

/// A piece of the line under the head: its words, bold, and the tone it is coloured in.
fn seg(words: impl Into<String>, bold: bool, tone: &str) -> Value {
    let mut one = json!({"t": words.into()});
    if bold {
        one["b"] = json!(true);
    }
    if !tone.is_empty() {
        one["tone"] = json!(tone);
    }
    one
}

/// A map answer and its picture, worded for the window.
pub struct Stages<'a> {
    pub map: &'a Value,
    /// The picture of the map's part, as `Part::scene` gives it.
    pub scene: Value,
    /// The moment its times are said at, in seconds.
    pub at: i64,
}

impl Stages<'_> {
    /// The answer for a map `/api/map` gave, with the picture of its part; none for a part whose table is not kept.
    pub fn of(map: &Value, reg: &Registry, at: i64) -> Option<Value> {
        let part = match Kind::of(map) {
            Kind::Pr => Part::Pr,
            Kind::Review => Part::Review,
            Kind::Ticket | Kind::Story => Part::Step,
        };
        Some(
            Stages {
                map,
                scene: part.scene(reg)?,
                at,
            }
            .answer(),
        )
    }

    pub fn answer(mut self) -> Value {
        let kind = Kind::of(self.map);
        let lit = Lit {
            map: self.map,
            at: self.at,
        };
        let mut answer = json!({"ok": true, "kind": kind.name(), "sub": self.sub(kind), "key": self.key(kind),
            "prs": self.map["prs"].as_array().into_iter().flatten().map(|one| json!({"pr": one["pr"], "label": one["label"]})).collect::<Vec<_>>(),
            "kept": "", "note": ""});
        if kind == Kind::Story {
            lit.story(&mut self.scene);
            answer["subtasks"] = self.subtasks();
            answer["line"] = self.story_line();
            answer["legend"] =
                json!([{"mark": "holds", "text": "a key under a box: that subtask is there now"}]);
        } else {
            let ended = self.ended(kind);
            let (list, tone) = (self.rows(kind), self.tone(ended));
            lit.way(&mut self.scene, &tone);
            answer["done"] = list["done"].clone();
            answer["now"] = list["now"].clone();
            answer["toGo"] = list["toGo"].clone();
            answer["kept"] = json!(self.kept());
            answer["line"] = self.line(&list, ended, &tone);
            answer["tone"] = json!(tone);
            answer["legend"] = json!([
                {"mark": "done", "text": "done"}, {"mark": "waits", "text": "now, waits"},
                {"mark": "run", "text": "now, running"}, {"mark": "go", "text": "to go"},
                {"mark": "off", "text": "faint: not on its way"},
            ]);
            if kind == Kind::Pr && self.map["ticket"].is_null() {
                answer["note"] = json!("No PR Watch session: its steps are not kept");
            }
        }
        answer["picture"] = self.scene;
        answer
    }

    /// The key the map is of: the PR's (`repo#number`), the ticket's or the story's.
    fn key(&self, kind: Kind) -> String {
        match kind {
            Kind::Story => text(self.map, "story").to_string(),
            Kind::Ticket => text(self.map, "ticket").to_string(),
            Kind::Pr | Kind::Review => text(self.map, "pr").to_string(),
        }
    }

    /// The line under the head: a ticket's `KEY · title`, a PR's ticket (and its story) and repo.
    fn sub(&self, kind: Kind) -> String {
        let map = self.map;
        match kind {
            Kind::Pr => {
                let repo = text(map, "pr").split('#').next().unwrap_or("").to_string();
                let ticket = text(map, "ticket");
                let story = text(map, "story");
                let ticket = if !story.is_empty() && story != ticket {
                    format!("{ticket} · subtask of {story}")
                } else {
                    ticket.to_string()
                };
                join([ticket, repo], " · ")
            }
            Kind::Review => format!(
                "{} #{} · by {}",
                text(map, "repo"),
                map["number"],
                text(map, "author")
            ),
            Kind::Ticket | Kind::Story => {
                join([self.key(kind), text(map, "title").to_string()], " · ")
            }
        }
    }

    /// Whether the PR is merged or the ticket is done: its map has nothing left to run.
    fn ended(&self, kind: Kind) -> bool {
        let state = text(&self.map["now"], "state");
        match kind {
            Kind::Pr | Kind::Review => state == "Merged",
            Kind::Ticket | Kind::Story => state == "Done",
        }
    }

    /// The colour of the now row: green once it ended, blue while a session or the app works on it, amber while it waits.
    fn tone(&self, ended: bool) -> String {
        match (ended, self.map["now"]["running"] == true) {
            (true, _) => "merged",
            (_, true) => "run",
            _ => "waits",
        }
        .into()
    }

    fn kept(&self) -> String {
        let map = self.map;
        if map["partial"] != true || text(map, "keptFrom").is_empty() {
            return String::new();
        }
        let from = when(text(map, "keptFrom"), self.at);
        if map["ticket"].is_string() {
            format!("Kept from {from}: earlier stages were not recorded")
        } else {
            format!("Kept from {from}")
        }
    }

    /// "3 done · now Building: words · 4 to go", or "3 done · merged" once it ended.
    fn line(&self, list: &Value, ended: bool, tone: &str) -> Value {
        let done = list["done"].as_array().map_or(0, Vec::len);
        let to_go = list["toGo"].as_array().map_or(0, Vec::len);
        let now = &list["now"];
        if now.is_null() || ended {
            let end = if text(&self.map["now"], "state") == "Merged" {
                " done · merged"
            } else {
                " done · Done"
            };
            return json!([seg(done.to_string(), true, ""), seg(end, false, "")]);
        }
        let mut line = vec![
            seg(done.to_string(), true, ""),
            seg(" done · now ", false, ""),
            seg(text(now, "label"), true, tone),
        ];
        // a teammate's PR says since when it is there (the page's "now X since 11:00")
        if Kind::of(self.map) == Kind::Review && !text(now, "since").is_empty() {
            line.push(seg(format!(" since {}", text(now, "since")), false, ""));
        }
        if !text(now, "words").is_empty() {
            line.push(seg(format!(": {}", text(now, "words")), false, ""));
        }
        line.extend([
            seg(" · ", false, ""),
            seg(to_go.to_string(), true, ""),
            seg(" to go", false, ""),
        ]);
        json!(line)
    }

    /// The rows of the list: Done (two states the app moved itself in a row are one), Now and To go.
    fn rows(&self, kind: Kind) -> Value {
        let mut rows: Vec<(bool, Value)> = Vec::new(); // (the app moved it itself, its row)
        for row in self.map["done"].as_array().into_iter().flatten() {
            let (name, label) = (
                id(text(row, "table"), text(row, "state")),
                text(row, "label"),
            );
            let app = text(row, "kind") == "app";
            let mut shown = json!({"label": label, "words": self.words(row), "time": when(text(row, "last"), self.at),
                "detail": join([when(text(row, "last"), self.at), text(row, "by").into(), text(row, "why").into()], " · "),
                "rounds": self.rounds(row)});
            match rows.last_mut() {
                Some((true, last)) if app => {
                    last["label"] = json!(format!("{}, {label}", text(last, "label")));
                    if let Some(ids) = last["ids"].as_array_mut() {
                        ids.push(json!(name));
                    }
                    for field in ["words", "time", "detail"] {
                        last[field] = shown[field].clone();
                    }
                }
                _ => {
                    shown["ids"] = json!([name]);
                    rows.push((app, shown));
                }
            }
        }
        let mut done: Vec<Value> = rows.into_iter().map(|(_, row)| row).collect();
        for (n, one) in done.iter_mut().enumerate() {
            one["key"] = json!(format!("{n}-{}", text(one, "label")));
            self.link(kind, one);
        }
        let now = self.now_row(kind);
        let to_go: Vec<Value> = self.map["toGo"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|one| json!({"label": one["label"], "who": one["who"]}))
            .collect();
        json!({"done": done, "now": now, "toGo": to_go})
    }

    /// A review map's Reviewing now: a line for each round, "09:05 · review · reviewed", muted under its row.
    fn rounds(&self, row: &Value) -> Value {
        json!(row["rounds"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|round| join(
                [
                    when(text(round, "at"), self.at),
                    text(round, "kind").into(),
                    text(round, "outcome").into()
                ],
                " · "
            ))
            .collect::<Vec<_>>())
    }

    /// "3 rounds" or "3 times", then why.
    fn words(&self, row: &Value) -> String {
        let count = row["count"].as_u64().unwrap_or(0);
        let times = if count > 1 {
            let unit = if ROUNDS.contains(&text(row, "state")) {
                "rounds"
            } else {
                "times"
            };
            format!("{count} {unit}")
        } else {
            String::new()
        };
        join([times, text(row, "why").to_string()], " · ")
    }

    fn now_row(&self, kind: Kind) -> Value {
        let now = &self.map["now"];
        if !now.is_object() {
            return Value::Null;
        }
        let since = Some(text(now, "since"))
            .filter(|since| !since.is_empty())
            .map_or(String::new(), |since| when(since, self.at));
        let mut row = json!({"key": "now", "label": now["label"], "words": text(now, "words"), "time": "",
            "since": since, "running": now["running"],
            "detail": join([if since.is_empty() { String::new() } else { format!("since {since}") }, text(now, "words").into()], " · "),
            "ids": [id(text(now, "part"), text(now, "state"))]});
        self.link(kind, &mut row);
        row
    }

    /// A ticket's PR open row lists the ticket's PRs, each a link to that PR's map.
    fn link(&self, kind: Kind, row: &mut Value) {
        let has = row["ids"]
            .as_array()
            .is_some_and(|ids| ids.iter().any(|one| one == &json!(id("step", PR_OPEN))));
        if kind == Kind::Ticket && has && !self.map["prs"].as_array().is_none_or(Vec::is_empty) {
            row["links"] = json!(self.map["prs"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|one| json!({"pr": one["pr"], "label": one["label"]}))
                .collect::<Vec<_>>());
        }
    }

    fn story_line(&self) -> Value {
        let subtasks = self.map["subtasks"].as_array().map_or(0, Vec::len);
        let started = self.map["subtasks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|one| one["state"].is_string())
            .count();
        json!([
            seg(subtasks.to_string(), true, ""),
            seg(" subtasks · ", false, ""),
            seg(started.to_string(), true, ""),
            seg(" started", false, "")
        ])
    }

    /// A story's subtasks: a row each with its step and since when, and its mark (done, running, waiting, not started).
    fn subtasks(&self) -> Value {
        json!(self.map["subtasks"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|one| {
                let since = Some(text(one, "since")).filter(|since| !since.is_empty()).map_or(String::new(), |since| when(since, self.at));
                let label = text(one, "label");
                let mark = match (text(one, "state"), one["running"] == true) {
                    ("Done", _) => "done",
                    ("", _) => "ring",
                    (_, true) => "run",
                    _ => "waits",
                };
                let words = if since.is_empty() { label.to_string() } else { format!("{label} since {since}") };
                json!({"key": one["key"], "title": one["title"], "label": label, "since": since, "mark": mark, "words": words})
            })
            .collect::<Vec<_>>())
    }
}

#[cfg(test)]
#[path = "tests/stages.rs"]
mod tests;

//! The six layers over a My PRs card's review state, each taking the state under it: a gap in the ready check, the
//! teammates' say, a failing required check, an item stuck, the required checks that still run, and a wait mark over
//! all of them.
use prw_core::clock;
use serde_json::{json, Value};

use crate::mineentry::{findings_word, list, said, text, truthy, Entry};
use crate::minestate::{Colour, Kind, MineState};

/// The row's line of a wait mark: this many characters of its first line.
const SHORT: usize = 60;
const STUCK: [&str; 2] = ["stuck", "review stuck"];

impl MineState {
    /// A clean card with a gap in Review, Comments or Criteria (points 1 to 3) is "Not ready", never "Nothing
    /// open"; it needs you only when a missing point is yours.
    pub(crate) fn calm(mut self, pr: &Entry) -> Self {
        let missing = list(&pr["ready"]["missing"]);
        let gap = |point: &Value| (1..=3).contains(&point["point"].as_i64().unwrap_or(0));
        if self.kind != Kind::Clean || !missing.iter().any(gap) {
            return self;
        }
        self.word = "Not ready".to_string();
        self.colour = Colour::Amber;
        self.rank = 0;
        self.needs = missing.iter().any(|point| point["owner"] == "you");
        self
    }

    /// A change request, or teammates' open comments counted with the review's findings: amber. A review that runs
    /// or waits in line keeps its own word.
    pub(crate) fn team(mut self, pr: &Entry) -> Self {
        let from = &pr["fromReviewers"];
        let asks: Vec<&str> = list(&from["changesRequested"]).iter().map(text).collect();
        let settled = ["mark", "resolved", "noted", "answered"];
        let left: Vec<&Value> = list(&from["threads"])
            .iter()
            .filter(|thread| settled.iter().all(|key| !truthy(&thread[*key])))
            .collect();
        let own = matches!(self.kind, Kind::Reviewing | Kind::Queued);
        if own || asks.is_empty() && left.is_empty() {
            return self;
        }
        let mine = if self.kind == Kind::Findings {
            pr.open_findings()
        } else {
            Vec::new()
        };
        self.word = if !asks.is_empty() {
            format!("Changes requested by {}", asks.join(", "))
        } else if self.kind != Kind::Findings || self.word == findings_word(&mine) {
            findings_word(&[mine, left].concat())
        } else {
            // a debate's word stays
            format!("{} · {} from reviewers", self.word, left.len())
        };
        self.kind = Kind::Findings;
        self.colour = Colour::Amber;
        self.rank = 0;
        self.needs = true;
        self
    }

    /// A required check fails: red, and the panel names it unless the card already needs you. Only optional ones
    /// failing change nothing.
    pub(crate) fn failing(mut self, pr: &Entry) -> Self {
        let required = |check: &&Value| truthy(&check["required"]);
        let Some(red) = list(&pr["ci"]["failing"]).iter().find(required) else {
            return self;
        };
        if !self.needs && self.kind != Kind::Reviewing {
            self.panel = format!("{} failed", text(&red["name"]));
        }
        self.colour = Colour::Red;
        self.needs = true;
        self.rank = self.rank.min(1);
        self
    }

    /// An item nobody answers: red, with the longest wait in minutes, "2 findings · stuck 22 min".
    pub(crate) fn stuck(mut self, pr: &Entry, now: i64) -> Self {
        let owners = pr["thread"]["owners"].as_object();
        let late = owners
            .into_iter()
            .flat_map(|owners| owners.values())
            .filter(|owner| STUCK.contains(&text(&owner["kind"])));
        let Some(longest) = late.map(|owner| minutes(&owner["since"], now)).max() else {
            return self;
        };
        if self.kind == Kind::Findings {
            let what = self.word.split(" · ").next().unwrap_or_default();
            self.word = format!("{what} · stuck {longest} min");
        } else if self.kind == Kind::Clean {
            self.word = format!("Stuck {longest} min");
        }
        self.colour = Colour::Red;
        self.needs = true;
        self.rank = self.rank.min(1);
        self
    }

    /// A calm card whose required checks still run waits for them, blue: something moves, nobody acts.
    pub(crate) fn running(mut self, pr: &Entry) -> Self {
        let ci = &pr["ci"];
        let names: Vec<&str> = list(&ci["runningChecks"])
            .iter()
            .filter(|check| truthy(&check["required"]))
            .map(|check| text(&check["name"]))
            .collect();
        let open = !list(&ci["failing"]).is_empty() || !list(&pr["calls"]).is_empty();
        if names.is_empty() || self.kind != Kind::Clean || self.needs || open {
            return self;
        }
        self.kind = Kind::Checks;
        self.colour = Colour::Blue;
        self.word = match names[..] {
            [one] => format!("Waits for {one}"),
            _ => format!("Waits for {} checks", names.len()),
        };
        self
    }

    /// A wait mark holds the PR: amber "Waits for Lena", or "Your go" for a mark on you, over every other state.
    /// What needs you under it still does.
    pub(crate) fn waiting(mut self, pr: &Entry, now: i64) -> Self {
        let mark = &pr["wait"]["mark"];
        if !truthy(mark) {
            return self;
        }
        let (who, what) = (text(&mark["who"]), text(&mark["what"]));
        let yours = truthy(&mark["yours"]);
        self.kind = Kind::Waiting;
        self.colour = Colour::Amber;
        self.icon = None;
        self.line =
            Some(json!({"text": brief(what), "link": mark["link"], "linkName": mark["linkName"]}));
        self.title = format!(
            "{what}\n{} for {}{}. Merge holds them until it is cleared.",
            holds(mark),
            if yours { "you" } else { who },
            set_by(mark, now)
        );
        if yours {
            self.word = "Your go".to_string();
            self.panel = "your go".to_string();
            self.say = format!("Yours: {what}");
            self.shut = true;
        } else {
            self.word = format!("Waits for {who}");
            self.panel = format!("waits for {who}");
            self.say = format!("Waits for {who}: {what}");
        }
        self
    }
}

/// The whole minutes since a stamp, rounded, never under 0.
fn minutes(since: &Value, now: i64) -> i64 {
    let at = since.as_str().and_then(clock::parse);
    at.map_or(0, |at| ((now - at).max(0) + 30) / 60)
}

/// The first line of what a mark waits for, cut to `SHORT` characters; a cut one ends with "…".
fn brief(what: &str) -> String {
    let one = what.split('\n').next().unwrap_or_default();
    if one.chars().count() <= SHORT && one == what {
        return one.to_string();
    }
    let cut: String = one.chars().take(SHORT).collect();
    format!("{}…", cut.trim_end())
}

/// What a mark holds, with its verb: its PR and the ones stacked on it, or its whole story.
fn holds(mark: &Value) -> String {
    match text(&mark["pr"]) {
        "" => format!("{} waits", text(&mark["ticket"])),
        pr => format!("{} and the PRs on it wait", pr.replacen('#', " #", 1)),
    }
}

/// Who set a mark and when; nothing for a mark kept without them.
fn set_by(mark: &Value, now: i64) -> String {
    let (by, at) = (text(&mark["by"]), said(&mark["at"], now));
    match (by, at.as_str()) {
        ("", _) => String::new(),
        (by, "") => format!(", set by {by}"),
        (by, at) => format!(", set by {by} at {at}"),
    }
}

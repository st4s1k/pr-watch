use prw_types::clock;
use serde_json::{json, Value};

use crate::mineentry::{findings_word, list, said, text, truthy, Entry};
use crate::minefold::MineFold;
use crate::minequeue::Queue;
use crate::minesteps::MineSteps;
use crate::tag::Tag;

const FIXES: [&str; 3] = ["findings", "local", "comments"];
const STUCK: [&str; 2] = ["stuck", "review stuck"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Reviewing,
    Queued,
    Findings,
    Behind,
    BaseMoved,
    Unreviewed,
    Clean,
    Checks,
    Waiting,
    Stopped,
}

impl Kind {
    pub(crate) const ALL: [Kind; 10] = [
        Kind::Reviewing,
        Kind::Queued,
        Kind::Findings,
        Kind::Behind,
        Kind::BaseMoved,
        Kind::Unreviewed,
        Kind::Waiting,
        Kind::Clean,
        Kind::Checks,
        Kind::Stopped,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Kind::Reviewing => "reviewing",
            Kind::Queued => "queued",
            Kind::Findings => "findings",
            Kind::Behind => "behind",
            Kind::BaseMoved => "basemoved",
            Kind::Unreviewed => "unreviewed",
            Kind::Clean => "clean",
            Kind::Checks => "checks",
            Kind::Waiting => "waiting",
            Kind::Stopped => "stopped",
        }
    }

    pub(crate) fn named(name: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|kind| kind.name() == name)
    }

    pub(crate) fn count_word(self) -> Option<&'static str> {
        match self {
            Kind::Reviewing => Some("reviewing"),
            Kind::Queued => Some("queued"),
            Kind::Findings => Some("findings"),
            Kind::Behind => Some("behind"),
            Kind::BaseMoved => Some("base moved"),
            Kind::Unreviewed => Some("not reviewed"),
            Kind::Waiting => Some("waiting"),
            Kind::Clean | Kind::Checks => Some("clean"),
            Kind::Stopped => None,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Colour {
    Blue,
    Grey,
    Amber,
    Red,
    Green,
}

impl Colour {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Colour::Blue => "blue",
            Colour::Grey => "grey",
            Colour::Amber => "amber",
            Colour::Red => "red",
            Colour::Green => "green",
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Icon {
    Spinner,
    Pause,
}

impl Icon {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Icon::Spinner => "spinner",
            Icon::Pause => "pause",
        }
    }
}

pub struct MineState {
    pub(crate) kind: Kind,
    pub(crate) word: String,
    pub(crate) icon: Option<Icon>,
    pub(crate) colour: Colour,
    pub(crate) rank: u8,
    pub(crate) needs: bool,
    pub(crate) when: String,
    pub(crate) line: Option<Value>,
    pub(crate) title: String,
    pub(crate) panel: String,
    pub(crate) say: String,
    pub(crate) shut: bool,
}

impl MineState {
    pub fn of(pr: &Value, answer: &Value, now: i64) -> MineState {
        let pr = Entry(pr);
        Self::review(&pr, now)
            .calm(&pr)
            .team(&pr)
            .failing(&pr)
            .stuck(&pr, now)
            .running(&pr)
            .waiting(&pr, now)
            .stopped(&pr)
            .in_line(Queue::of(&pr, answer, now))
    }

    fn in_line(mut self, queue: Option<Queue>) -> Self {
        if let Some(queue) = queue {
            self.when = format!("{} · {}", self.when, queue.words());
        }
        self
    }

    pub fn json(&self) -> Value {
        json!({
            "kind": self.kind.name(), "word": self.word, "icon": self.icon.map(Icon::name),
            "colour": self.colour.name(), "rank": self.rank, "needs": self.needs, "when": self.when,
            "mark": (self.kind == Kind::Checks).then_some("chk"), "line": self.line, "title": self.title,
            "panel": self.panel, "say": self.say, "shut": self.shut,
        })
    }

    fn new(kind: Kind, word: impl Into<String>, colour: Colour, rank: u8) -> MineState {
        MineState {
            kind,
            word: word.into(),
            icon: None,
            colour,
            rank,
            needs: false,
            when: String::new(),
            line: None,
            title: String::new(),
            panel: String::new(),
            say: String::new(),
            shut: false,
        }
    }

    fn review(pr: &Entry, now: i64) -> MineState {
        let (review, background) = (&pr["review"], &pr["background"]);
        let number = format!("#{}", pr["number"]);
        let reviewed = || format!("{number} · {}", said(&review["reviewedAt"], now));
        if background["phase"] == "reviewing" {
            return Self::reviewing(pr, &number, now);
        }
        if truthy(&pr["queued"]) {
            return MineState {
                needs: pr.urgent(),
                when: number,
                ..Self::new(Kind::Queued, "Queued", Colour::Grey, 3)
            };
        }
        let left = pr.found_findings();
        if !left.is_empty() || pr.fixed_locally() {
            return MineState {
                needs: !pr.open_findings().is_empty() || pr.yours(&FIXES),
                when: reviewed(),
                ..Self::new(Kind::Findings, pr.top(&left), Colour::Amber, 0)
            };
        }
        if truthy(&pr["behindMain"]) {
            let when = if truthy(review) { reviewed() } else { number };
            return MineState {
                when,
                ..Self::behind(pr)
            };
        }
        if !pr.current() {
            let (kind, word, rank) = if truthy(&pr["startsByItself"]) {
                (Kind::Queued, "Starts by itself", 3)
            } else {
                (Kind::Unreviewed, "Not reviewed yet", 4)
            };
            return MineState {
                when: number,
                ..Self::new(kind, word, Colour::Grey, rank)
            };
        }
        let word = Tag::clean(!list(&review["findings"]).is_empty()).words();
        MineState {
            when: reviewed(),
            ..Self::new(Kind::Clean, word, Colour::Green, 5)
        }
    }

    fn goes_on(background: &Value) -> &'static str {
        if truthy(&background["resume"]) {
            "first"
        } else {
            "next"
        }
    }

    pub(crate) fn held_word(background: &Value) -> Option<String> {
        truthy(&background["paused"])
            .then(|| format!("Paused · goes on {}", Self::goes_on(background)))
    }

    pub(crate) fn held_why(background: &Value, now: i64) -> String {
        let at = said(&background["paused"], now);
        let goes = Self::goes_on(background);
        format!("paused at {at} · goes on {goes}, in its own session")
    }

    fn reviewing(pr: &Entry, number: &str, now: i64) -> MineState {
        let background = &pr["background"];
        if let Some(word) = Self::held_word(background) {
            let when = format!("{number} · {}", Self::held_why(background, now));
            return MineState {
                icon: Some(Icon::Pause),
                when,
                ..Self::new(Kind::Reviewing, word, Colour::Amber, 2)
            };
        }
        MineState {
            icon: Some(Icon::Spinner),
            needs: truthy(&background["asking"]) || pr.urgent(),
            when: format!("{number} · since {}", said(&background["startedAt"], now)),
            ..Self::new(Kind::Reviewing, "Reviewing", Colour::Blue, 2)
        }
    }

    fn behind(pr: &Entry) -> MineState {
        if pr.moved() {
            return Self::new(Kind::BaseMoved, "Base moved", Colour::Grey, 3);
        }
        let behind = &pr["behindMain"];
        let red = |word: String| MineState {
            needs: true,
            ..Self::new(Kind::Behind, word, Colour::Red, 1)
        };
        if truthy(&behind["conflicts"]) {
            return red("Conflicts".to_string());
        }
        let branch = Some(text(&behind["branch"]))
            .filter(|name| !name.is_empty())
            .unwrap_or("main");
        if branch.chars().count() <= 24 {
            return red(format!("Behind {branch}"));
        }
        let cut: String = branch.chars().take(23).collect();
        MineState {
            title: format!("Behind {branch}"),
            ..red(format!("Behind {cut}…"))
        }
    }

    fn calm(mut self, pr: &Entry) -> Self {
        let missing = list(&pr["ready"]["missing"]);
        let gap = |point: &Value| (1..=3).contains(&point["point"].as_i64().unwrap_or(0));
        if self.kind != Kind::Clean {
            return self;
        }
        if !missing.iter().any(gap) {
            if pr["merge"]["kind"] == "merge-you" {
                self.needs = true;
                self.rank = 0;
            }
            return self;
        }
        self.word = "Not ready".to_string();
        self.colour = Colour::Amber;
        self.rank = 0;
        self.needs = pr.yours(&[]);
        self
    }

    fn team(mut self, pr: &Entry) -> Self {
        let from = &pr["fromReviewers"];
        let asks: Vec<&str> = list(&from["changesRequested"]).iter().map(text).collect();
        let left = pr.open_comments();
        let own = matches!(self.kind, Kind::Reviewing | Kind::Queued);
        if own || asks.is_empty() && left.is_empty() {
            return self;
        }
        let mine = if self.kind == Kind::Findings {
            pr.found_findings()
        } else {
            Vec::new()
        };
        self.word = if !asks.is_empty() {
            format!("Changes requested by {}", asks.join(", "))
        } else if self.kind != Kind::Findings || self.word == findings_word(&mine) {
            findings_word(&[mine, left].concat())
        } else {
            format!("{} · {} from reviewers", self.word, left.len())
        };
        self.kind = Kind::Findings;
        self.colour = Colour::Amber;
        self.rank = 0;
        self.needs = self.needs || !asks.is_empty() || pr.yours(&FIXES);
        self
    }

    fn failing(mut self, pr: &Entry) -> Self {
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

    fn stuck(mut self, pr: &Entry, now: i64) -> Self {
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

    fn running(mut self, pr: &Entry) -> Self {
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
            [one] if !one.is_empty() => format!("Waits for {one}"),
            [_] => "Waits for 1 check".to_string(),
            _ => format!("Waits for {} checks", names.len()),
        };
        self
    }

    fn waiting(mut self, pr: &Entry, now: i64) -> Self {
        let mark = &pr["wait"]["mark"];
        if !truthy(mark) {
            return self;
        }
        let (who, what) = (text(&mark["who"]), text(&mark["what"]));
        let yours = truthy(&mark["yours"]);
        self.needs = yours;
        self.kind = Kind::Waiting;
        self.colour = Colour::Amber;
        self.icon = None;
        self.line = Some(json!({"text": what, "link": mark["link"], "linkName": mark["linkName"]}));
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
        let (met, of) = (
            mark["met"].as_u64().unwrap_or(0),
            mark["of"].as_u64().unwrap_or(0),
        );
        if of > 0 {
            let first = what.lines().next().unwrap_or_default();
            self.word = format!("{} · {met} of {of} met", self.word);
            self.line =
                Some(json!({"text": first, "link": mark["link"], "linkName": mark["linkName"]}));
            self.shut = false;
        }
        self
    }

    fn stopped(mut self, pr: &Entry) -> Self {
        if text(&pr["state"]) != "stopped" {
            return self;
        }
        let left_word = match text(&pr["stopped"]["leftWord"]) {
            "" => match text(&pr["stopped"]["left"]) {
                "conflicts_with_main" => "Conflicts with main",
                "check_failing" => "Check failing",
                "reworking" => "Reworking",
                _ => "Fixing",
            },
            word => word,
        };
        let open = pr.open_findings();
        let when = match open.len() {
            0 => format!("left at {left_word}"),
            1 => format!("left at {left_word} · 1 finding open"),
            n => format!("left at {left_word} · {n} findings open"),
        };
        self.kind = Kind::Stopped;
        self.word = "Stopped by you".to_string();
        self.colour = Colour::Amber;
        self.icon = None;
        self.rank = 0;
        self.needs = true;
        self.when = when;
        self.line = None;
        self.title = String::new();
        self.panel = String::new();
        self.say = String::new();
        self.shut = false;
        self
    }
}

fn minutes(since: &Value, now: i64) -> i64 {
    let at = since.as_str().and_then(clock::parse);
    at.map_or(0, |at| ((now - at).max(0) + 30) / 60)
}

fn holds(mark: &Value) -> String {
    match text(&mark["pr"]) {
        "" => format!("{} waits", text(&mark["ticket"])),
        pr => format!("{} and the PRs on it wait", pr.replacen('#', " #", 1)),
    }
}

fn set_by(mark: &Value, now: i64) -> String {
    let (by, at) = (text(&mark["by"]), said(&mark["at"], now));
    match (by, at.as_str()) {
        ("", _) => String::new(),
        (by, "") => format!(", set by {by}"),
        (by, at) => format!(", set by {by} at {at}"),
    }
}

pub fn on_cards(answer: &mut Value, now: i64) {
    let states: Vec<(Value, Value, Value)> = list(&answer["myPrs"])
        .iter()
        .map(|card| {
            (
                MineState::of(card, answer, now).json(),
                MineSteps::json(card, now),
                MineFold::json(card, now),
            )
        })
        .collect();
    for (card, (state, steps, fold)) in answer["myPrs"]
        .as_array_mut()
        .into_iter()
        .flatten()
        .zip(states)
    {
        card["mineState"] = state;
        card["mineSteps"] = steps;
        card["mineFold"] = fold;
    }
}

#[cfg(test)]
#[path = "tests/minestate.rs"]
mod tests;

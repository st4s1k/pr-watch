//! A My PRs card's state: one colour and one word per card, on its edge and first line, with what needs you first.
//! Worked out here from the card's entry in `myPrs`, and only read: by the page (`mineState` in dashboard/index.html)
//! and by the band's rows (`minerow`).
//! `review` says where the private review stands; the six layers over it come after it (a gap in the ready check,
//! the teammates' say, a failing required check, an item stuck, the required checks that still run, and a wait mark
//! over all of them), `minequeue` says where a queued one waits, and `mineentry` reads the entry.
use prw_core::clock;
use serde_json::{json, Value};

use crate::mineentry::{findings_word, list, said, text, truthy, Entry};
use crate::minefold::MineFold;
use crate::minequeue::Queue;
use crate::minesteps::MineSteps;

/// The row's line of a wait mark: this many characters of its first line.
const SHORT: usize = 60;
/// The kinds of missing point a session fixes: findings, fixes kept in the worktree, teammates' comments.
const FIXES: [&str; 3] = ["findings", "local", "comments"];
const STUCK: [&str; 2] = ["stuck", "review stuck"];

/// What the card is about: the page picks its sentence and its fold by it.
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
}

impl Kind {
    fn name(self) -> &'static str {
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
        }
    }
}

/// The colour of the card's edge and of its word.
#[derive(Clone, Copy)]
pub(crate) enum Colour {
    Blue,
    Grey,
    Amber,
    Red,
    Green,
}

impl Colour {
    fn name(self) -> &'static str {
        match self {
            Colour::Blue => "blue",
            Colour::Grey => "grey",
            Colour::Amber => "amber",
            Colour::Red => "red",
            Colour::Green => "green",
        }
    }
}

/// The sign before a review's word: it runs, or it is paused.
#[derive(Clone, Copy)]
pub(crate) enum Icon {
    Spinner,
    Pause,
}

impl Icon {
    fn name(self) -> &'static str {
        match self {
            Icon::Spinner => "spinner",
            Icon::Pause => "pause",
        }
    }
}

/// One card's state. Every text is plain: the page escapes it.
pub struct MineState {
    pub(crate) kind: Kind,
    pub(crate) word: String,
    pub(crate) icon: Option<Icon>,
    pub(crate) colour: Colour,
    /// The card's place in the band: the lowest first.
    pub(crate) rank: u8,
    /// It counts in "need you", and its card starts open.
    pub(crate) needs: bool,
    pub(crate) when: String,
    /// A wait mark's own line under the word: `{text, link, linkName}`.
    pub(crate) line: Option<Value>,
    /// The word's hover.
    pub(crate) title: String,
    /// The menu bar panel's word, where it differs from `word`.
    pub(crate) panel: String,
    /// The opened card's first sentence, where the state has its own.
    pub(crate) say: String,
    /// Its line shows only while the card is folded.
    pub(crate) shut: bool,
}

impl MineState {
    /// The state of one entry of `myPrs` at `now`: its review's, then each layer over it, the last one on top.
    /// `answer` is the status the entry is in: where a queued one waits is read from its queue's workers and hours.
    pub fn of(pr: &Value, answer: &Value, now: i64) -> MineState {
        let pr = Entry(pr);
        Self::review(&pr, now)
            .calm(&pr)
            .team(&pr)
            .failing(&pr)
            .stuck(&pr, now)
            .running(&pr)
            .waiting(&pr, now)
            .in_line(Queue::of(&pr, answer, now))
    }

    /// A PR in line says where it waits after its number, whatever state is on top: "#12 · 2nd".
    fn in_line(mut self, queue: Option<Queue>) -> Self {
        if let Some(queue) = queue {
            self.when = format!("{} · {}", self.when, queue.words());
        }
        self
    }

    /// The state as the page reads it. `mark` names the row's own mark: only running checks have one.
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

    /// Where the private review stands: it runs, waits in line, left findings, is behind its base, never ran on
    /// this head, or left nothing.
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
        let left = pr.open_findings();
        if !left.is_empty() || pr.fixed_locally() {
            return MineState {
                needs: pr.yours(&FIXES),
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
        let word = if list(&review["findings"]).is_empty() {
            "Nothing found"
        } else {
            "Nothing open"
        };
        MineState {
            when: reviewed(),
            ..Self::new(Kind::Clean, word, Colour::Green, 5)
        }
    }

    /// Where a paused review goes on: ahead of the others (`first`, when you sent it) or in its turn (`next`).
    fn goes_on(background: &Value) -> &'static str {
        if truthy(&background["resume"]) {
            "first"
        } else {
            "next"
        }
    }

    /// The words of a review held by a Pause, by its `background`: none for one that runs. The My PRs card and a PR
    /// reviews row say them alike (`cardWord` in dashboard/ui/queuerow/queuerow.js says them on the page).
    pub(crate) fn held_word(background: &Value) -> Option<String> {
        if truthy(&background["pausing"]) {
            return Some("Pausing after its step".to_string());
        }
        truthy(&background["paused"])
            .then(|| format!("Paused · goes on {}", Self::goes_on(background)))
    }

    /// What a Pause holds a review for, by its `background`, as the card's when-line and the Review queue's row say it
    /// (`pausedWhy` in dashboard/ui/queuerow/queuerow.js): when it paused and where it goes on, or that it is about to.
    pub(crate) fn held_why(background: &Value, now: i64) -> String {
        if truthy(&background["pausing"]) {
            return "pausing once its start or end step ends".to_string();
        }
        let at = said(&background["paused"], now);
        let goes = Self::goes_on(background);
        format!("paused at {at} · goes on {goes}, in its own session")
    }

    /// A review that runs, blue, or one paused, amber: a paused one needs nobody. The paused words are the queue
    /// row's too (`cardWord` and `pausedWhy` in dashboard/ui/queuerow/queuerow.js): keep both alike.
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

    /// Behind its base, red, the branch cut to 24 characters with the whole name in the hover; a moved base, grey.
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

    /// A clean card with a gap in Review, Comments or Criteria (points 1 to 3) is "Not ready", never "Nothing
    /// open"; it needs you only when a missing point is yours. A clean card with no gap and a merge that is yours
    /// (Merge off) needs you too.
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

    /// A change request, or teammates' open comments counted with the review's findings: amber. A review that runs
    /// or waits in line keeps its own word.
    fn team(mut self, pr: &Entry) -> Self {
        let from = &pr["fromReviewers"];
        let asks: Vec<&str> = list(&from["changesRequested"]).iter().map(text).collect();
        let left = pr.open_comments();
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
        self.needs = self.needs || !asks.is_empty() || pr.yours(&FIXES);
        self
    }

    /// A required check fails: red, and the panel names it unless the card already needs you. Only optional ones
    /// failing change nothing.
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

    /// An item nobody answers: red, with the longest wait in minutes, "2 findings · stuck 22 min".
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

    /// A calm card whose required checks still run waits for them, blue: something moves, nobody acts.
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
            [one] => format!("Waits for {one}"),
            _ => format!("Waits for {} checks", names.len()),
        };
        self
    }

    /// A wait mark holds the PR: amber "Waits for Lena", or "Your go" for a mark on you, over every other state.
    /// What needs you under it still does.
    fn waiting(mut self, pr: &Entry, now: i64) -> Self {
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

/// Puts `mineState`, `mineSteps` and `mineFold` on every card of yours in the status: the key `state` is the state
/// machine's id.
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

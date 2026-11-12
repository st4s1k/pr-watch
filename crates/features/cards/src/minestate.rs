//! A My PRs card's state: one colour and one word per card, on its edge and first line, with what needs you first.
//! Worked out here from the card's entry in `myPrs`, and only read: by the page (`mineState` in dashboard/index.html)
//! and by the band's rows (`minerow`).
//! `review` says where the private review stands; the six layers over it are in `minelayers`, `minequeue` says where
//! a queued one waits, and `mineentry` reads the entry.
use serde_json::{json, Value};

use crate::mineentry::{list, said, text, truthy, Entry};
use crate::minequeue::Queue;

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
                needs: true,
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

    /// A review that runs, blue, or one paused, amber: a paused one needs nobody. The paused words are the queue
    /// row's too (`cardWord` and `pausedWhy` in dashboard/ui/queuerow/queuerow.js): keep both alike.
    fn reviewing(pr: &Entry, number: &str, now: i64) -> MineState {
        let background = &pr["background"];
        let goes = if truthy(&background["resume"]) {
            "first"
        } else {
            "next"
        };
        if truthy(&background["pausing"]) {
            return MineState {
                icon: Some(Icon::Pause),
                when: format!("{number} · pausing once its start or end step ends"),
                ..Self::new(Kind::Reviewing, "Pausing after its step", Colour::Amber, 2)
            };
        }
        if truthy(&background["paused"]) {
            let at = said(&background["paused"], now);
            return MineState {
                icon: Some(Icon::Pause),
                when: format!("{number} · paused at {at} · goes on {goes}, in its own session"),
                ..Self::new(
                    Kind::Reviewing,
                    format!("Paused · goes on {goes}"),
                    Colour::Amber,
                    2,
                )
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
}

/// Puts `mineState` on every card of yours in the status: the key `state` is the state machine's id.
pub fn on_cards(answer: &mut Value, now: i64) {
    let states: Vec<Value> = list(&answer["myPrs"])
        .iter()
        .map(|card| MineState::of(card, answer, now).json())
        .collect();
    for (card, state) in answer["myPrs"]
        .as_array_mut()
        .into_iter()
        .flatten()
        .zip(states)
    {
        card["mineState"] = state;
    }
}

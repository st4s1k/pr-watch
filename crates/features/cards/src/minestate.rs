use crate::cardthread::ThreadOwnerKind;
use crate::mergeline::MergeLineKind;
use prw_answers::reviewnote::BackgroundNote;
use prw_pr::engine::PrGate;
use prw_pr::pr::Pr;
use prw_types::clock;
use serde_json::{json, Value};

use crate::merge_notes::WaitMarkState;
use crate::mineentry::{
    already_there, findings_word, findings_word_counts, said_str, seconds_since_str, Entry,
};
use crate::minefold::MineFold;
use crate::minequeue::Queue;
use crate::minesteps::MineSteps;
use crate::owncard::OwnCard;
use crate::pageheader::PageHeader;
use crate::ready::ReadyKind;
use crate::tag::Tag;

const FIXES: [ReadyKind; 3] = [ReadyKind::Findings, ReadyKind::Local, ReadyKind::Comments];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Kind {
    Reviewing,
    Queued,
    Findings,
    Behind,
    BaseMoved,
    #[default]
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Colour {
    Blue,
    #[default]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MineStateLine {
    pub text: String,
    pub link: Option<String>,
    pub link_name: Option<String>,
}

impl MineStateLine {
    pub fn json(&self) -> Value {
        json!({
            "text": self.text,
            "link": self.link,
            "linkName": self.link_name,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MineState {
    pub(crate) kind: Kind,
    pub(crate) word: String,
    pub(crate) icon: Option<Icon>,
    pub(crate) colour: Colour,
    pub(crate) rank: u8,
    pub(crate) needs: bool,
    pub(crate) when: String,
    pub(crate) line: Option<MineStateLine>,
    pub(crate) title: String,
}

impl MineState {
    pub fn of(pr: &OwnCard, header: &PageHeader, now: i64) -> MineState {
        let pr = Entry(pr);
        let state = Self::review(&pr, now)
            .calm(&pr)
            .team(&pr)
            .failing(&pr)
            .stuck(&pr, now)
            .running(&pr)
            .teammate_lock(&pr)
            .waiting(&pr, now)
            .waiting_for_gate(&pr, now)
            .stopped(&pr);
        if pr.state == Pr::WaitingForGate {
            state
        } else {
            state.in_line(Queue::of(&pr, header, now))
        }
    }

    fn in_line(mut self, queue: Option<Queue>) -> Self {
        if let Some(queue) = queue {
            self.when = format!("{} · {}", self.when, queue.words());
        }
        self
    }

    pub fn json(&self) -> Value {
        json!({
            "kind": self.kind.name(),
            "word": self.word,
            "icon": self.icon.map(Icon::name),
            "colour": self.colour.name(),
            "rank": self.rank,
            "needs": self.needs,
            "when": self.when,
            "mark": (self.kind == Kind::Checks).then_some("chk"),
            "line": self.line.as_ref().map(MineStateLine::json),
            "title": self.title,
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
        }
    }

    fn review(pr: &Entry, now: i64) -> MineState {
        let review = pr.review.as_ref();
        let number = format!("#{}", pr.number);
        let reviewed = || {
            format!(
                "{number} · {}",
                said_str(review.and_then(|r| r.reviewed_at.as_deref()), now)
            )
        };
        if let Some(background) = pr
            .note
            .background
            .as_ref()
            .filter(|bg| bg.phase == "reviewing")
        {
            return Self::reviewing(pr, background, &number, now);
        }
        if pr.note.queued.is_some() {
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
        if pr.behind_main.is_some() {
            let when = if review.is_some() { reviewed() } else { number };
            return MineState {
                when,
                ..Self::behind(pr)
            };
        }
        if !pr.current() {
            let (kind, word, rank) = if pr.starts_by_itself {
                (Kind::Queued, "Review starts soon", 3)
            } else {
                (Kind::Unreviewed, "Not reviewed yet", 4)
            };
            return MineState {
                when: number,
                ..Self::new(kind, word, Colour::Grey, rank)
            };
        }
        let has_findings = review.is_some_and(|r| !r.findings.is_empty());
        let word = Tag::clean(has_findings).words();
        MineState {
            when: reviewed(),
            ..Self::new(Kind::Clean, word, Colour::Green, 5)
        }
    }

    pub(crate) fn held_word_typed(background: &BackgroundNote) -> Option<String> {
        background
            .paused
            .as_deref()
            .filter(|at| !at.is_empty())
            .map(|_| {
                let goes = if background.flags.resume {
                    "first"
                } else {
                    "next"
                };
                format!("Paused · goes on {goes}")
            })
    }

    pub(crate) fn held_why_typed(background: &BackgroundNote, now: i64) -> String {
        let at = background
            .paused
            .as_deref()
            .and_then(clock::parse)
            .map_or_else(String::new, |at| clock::when(at, now));
        let goes = if background.flags.resume {
            "first"
        } else {
            "next"
        };
        format!("paused at {at} · goes on {goes}, in its own session")
    }

    fn reviewing(pr: &Entry, background: &BackgroundNote, number: &str, now: i64) -> MineState {
        if let Some(word) = Self::held_word_typed(background) {
            let when = format!("{number} · {}", Self::held_why_typed(background, now));
            return MineState {
                icon: Some(Icon::Pause),
                when,
                ..Self::new(Kind::Reviewing, word, Colour::Amber, 2)
            };
        }
        MineState {
            icon: Some(Icon::Spinner),
            needs: background.activity.asking || pr.urgent(),
            when: format!(
                "{number} · since {}",
                said_str(Some(background.started_at.as_str()), now)
            ),
            ..Self::new(Kind::Reviewing, "Reviewing", Colour::Blue, 2)
        }
    }

    fn behind(pr: &Entry) -> MineState {
        if pr.moved() {
            return Self::new(Kind::BaseMoved, "Base moved", Colour::Grey, 3);
        }
        let red = |word: String| MineState {
            needs: true,
            ..Self::new(Kind::Behind, word, Colour::Red, 1)
        };
        let Some(behind) = &pr.behind_main else {
            return red("Behind main".to_string());
        };
        if behind.conflicts {
            return red("Conflicts".to_string());
        }
        let branch = if behind.branch.is_empty() {
            "main"
        } else {
            behind.branch.as_str()
        };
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
        if self.kind != Kind::Clean {
            return self;
        }
        let gap = pr.ready.as_ref().is_some_and(|ready| {
            ready
                .missing
                .iter()
                .any(|point| (1..=3).contains(&point.point))
        });
        if !gap {
            if pr
                .merge
                .as_ref()
                .is_some_and(|merge| merge.kind == MergeLineKind::MergeYou)
            {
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
        let asks = &pr.from_reviewers.changes_requested;
        let left = pr.open_comments();
        let own = matches!(self.kind, Kind::Reviewing | Kind::Queued);
        if own || (asks.is_empty() && left.is_empty()) {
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
            let critical = mine
                .iter()
                .filter(|finding| finding.severity.as_deref() == Some("critical"))
                .count();
            let there = mine.iter().filter(|finding| already_there(finding)).count();
            findings_word_counts(mine.len() + left.len(), critical, there)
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
        let required: Vec<&str> = pr
            .ci
            .failing
            .iter()
            .filter(|check| check.required)
            .map(|check| check.name.as_str())
            .collect();
        if required.is_empty() {
            return self;
        }
        if self.kind == Kind::Clean {
            self.word = match required.as_slice() {
                [one] if !one.is_empty() => format!("Check failed - {one}"),
                [_] => "1 check failed".to_string(),
                _ => format!("{} checks failed", required.len()),
            };
        }
        self.colour = Colour::Red;
        self.needs = true;
        self.rank = self.rank.min(1);
        self
    }

    fn stuck(mut self, pr: &Entry, now: i64) -> Self {
        let Some(thread) = &pr.thread else {
            return self;
        };
        let Some(longest) = thread
            .owners
            .values()
            .filter(|owner| owner.kind == ThreadOwnerKind::Stuck)
            .map(|owner| seconds_since_str(owner.since.as_deref(), now).unwrap_or(0))
            .max()
        else {
            return self;
        };
        let longest = clock::minute_span(longest);
        if self.kind == Kind::Findings {
            let what = self.word.split(" · ").next().unwrap_or_default();
            self.word = format!("{what} · stuck {longest}");
        } else if self.kind == Kind::Clean {
            self.word = format!("Stuck {longest}");
        }
        self.colour = Colour::Red;
        self.needs = true;
        self.rank = self.rank.min(1);
        self
    }

    fn running(mut self, pr: &Entry) -> Self {
        let names = &pr.ci.running_checks;
        let open = !pr.ci.failing.is_empty() || !pr.calls.is_empty();
        if names.is_empty() || self.kind != Kind::Clean || self.needs || open {
            return self;
        }
        self.kind = Kind::Checks;
        self.colour = Colour::Blue;
        self.word = match names.as_slice() {
            [one] if !one.is_empty() => format!("Waits for check - {one}"),
            [_] => "Waits for 1 check".to_string(),
            _ => format!("Waits for {} checks", names.len()),
        };
        self
    }

    fn teammate_lock(mut self, pr: &Entry) -> Self {
        if self.kind != Kind::Clean || self.needs {
            return self;
        }
        let Some(ready) = &pr.ready else {
            return self;
        };
        if let Some(point) = ready
            .line
            .items
            .iter()
            .find(|item| item.kind == ReadyKind::TeammateStopped)
        {
            self.word = format!("{}'s review stopped", point.owner.as_str());
            self.colour = Colour::Amber;
            return self;
        }
        if let Some(point) = ready
            .line
            .items
            .iter()
            .find(|item| item.kind == ReadyKind::TeammateReviewing)
        {
            self.word.clone_from(&point.say);
            self.colour = Colour::Blue;
        }
        self
    }

    fn waiting(mut self, pr: &Entry, now: i64) -> Self {
        let Some(mark) = &pr.wait.mark else {
            return self;
        };
        let link = (!mark.link.is_empty()).then(|| mark.link.clone());
        self.needs = mark.yours;
        self.kind = Kind::Waiting;
        self.colour = Colour::Amber;
        self.icon = None;
        self.line = Some(MineStateLine {
            text: mark.what.clone(),
            link: link.clone(),
            link_name: None,
        });
        self.title = format!(
            "{}\n{} for {}{}. Merge holds them until it is cleared.",
            mark.what,
            holds(mark),
            if mark.yours { "you" } else { &mark.who },
            set_by(mark, now)
        );
        if mark.yours {
            self.word = "Your go".to_string();
        } else {
            self.word = format!("Waits for {}", mark.who);
        }
        if mark.of > 0 {
            let first = mark.what.lines().next().unwrap_or_default().to_string();
            self.word = format!("{} · {} of {} met", self.word, mark.met, mark.of);
            self.line = Some(MineStateLine {
                text: first,
                link,
                link_name: None,
            });
        }
        self
    }

    fn waiting_for_gate(mut self, pr: &Entry, now: i64) -> Self {
        if pr.state != Pr::WaitingForGate {
            return self;
        }
        let until = pr
            .gate
            .as_ref()
            .map(|gate| PrGate::until_words(gate.until, now))
            .or_else(|| {
                let raw = pr
                    .note
                    .queued
                    .as_ref()?
                    .usage_wait
                    .as_ref()?
                    .until
                    .as_deref()?;
                let when = said_str(Some(raw), now);
                (!when.is_empty()).then(|| format!("until {when}"))
            })
            .unwrap_or_default();
        self.kind = Kind::Queued;
        self.word = "Waiting for gate".to_string();
        self.colour = Colour::Grey;
        self.icon = None;
        self.rank = 3;
        self.needs = false;
        self.when = until;
        self.line = None;
        self.title = String::new();
        self
    }

    fn stopped(mut self, pr: &Entry) -> Self {
        if pr.state != Pr::Stopped {
            return self;
        }
        let left_word = pr.left_word();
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
        self
    }
}

fn holds(mark: &WaitMarkState) -> String {
    match mark.pr.as_deref().filter(|pr| !pr.is_empty()) {
        None => format!("{} waits", mark.ticket),
        Some(pr) => format!("{} and the PRs on it wait", pr.replacen('#', " #", 1)),
    }
}

fn set_by(mark: &WaitMarkState, now: i64) -> String {
    let at = said_str((!mark.at.is_empty()).then_some(mark.at.as_str()), now);
    match (mark.by.as_str(), at.as_str()) {
        ("", _) => String::new(),
        (by, "") => format!(", set by {by}"),
        (by, at) => format!(", set by {by} at {at}"),
    }
}

pub fn attach(header: &PageHeader, cards: &mut [OwnCard], now: i64) {
    for card in cards {
        let state = MineState::of(card, header, now);
        let steps = MineSteps::of_typed(card, now);
        let fold = MineFold::of(card, header, now);
        card.mine_state = Some(state);
        card.mine_steps = steps;
        card.mine_fold = fold;
    }
}

#[cfg(test)]
#[path = "tests/minestate.rs"]
mod tests;

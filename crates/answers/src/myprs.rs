use prw_types::settings::Repo;
use prw_types::AskFor;
use prw_types::{clock, PrNumber, StateVersion};
use serde::{Deserialize, Serialize};
use std::time::Duration;

use crate::did::DidPanel;
use crate::handsteps::HandSteps;
pub use crate::mineparts::{
    AutoReviewLine, BlockedLine, CardFold, FoldLine, FoldMark, FoldOpens, FoldOwner, FoldPress,
    FoldRow, HoldCondition, HoldPr, LastRead, MainCi, MarkChoice, PressAsk, ReplyLine, ReplyPart,
    ReplyThread, ReviewFacts, ReviewFixed, ReviewSettled, Reviewers, SoftFold, Watch,
};
use crate::panel::PanelTone;
use crate::slack::SlackThread;
use crate::wire::NullDefault;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MyPrs {
    pub band: Band,
    pub cover: Option<Cover>,
    pub watched: Vec<Watched>,
    #[serde(rename = "autoReview", default = "NullDefault::default_true")]
    pub auto_review: bool,
    #[serde(rename = "jiraSignedIn")]
    pub jira_signed_in: bool,
    #[serde(rename = "configStamp")]
    pub config_stamp: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Watched {
    pub name: String,
    pub host: String,
    pub repo: String,
    pub branch: String,
    pub auto_review: bool,
    pub waiting: bool,
    pub error: String,
    pub main_ci: Option<MainCi>,
}

impl Watched {
    pub fn label(&self) -> String {
        format!("Main CI, {}", self.name)
    }

    pub fn pr_url(&self, number: PrNumber) -> Option<String> {
        let slug = self.repo.parse().ok()?;
        Some(Repo::at(&self.host, slug).pr_url(number))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Band {
    pub count: usize,
    pub counts: Vec<Count>,
    pub cards: Vec<Card>,
    pub groups: Vec<Group>,
    #[serde(rename = "rebaseAll")]
    pub rebase_all: Vec<String>,
}

impl Band {
    pub fn card(&self, key: &str) -> Option<&Card> {
        self.cards.iter().find(|card| card.key == key)
    }

    pub fn needing(&self) -> usize {
        let strong = self.counts.iter().find(|count| count.strong);
        strong.map_or(0, |count| count.count)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Group {
    pub key: String,
    pub title: String,
    pub url: String,
    pub count: String,
    pub owner: String,
    pub say: String,
    pub needs: bool,
    pub fold: bool,
    pub cards: Vec<String>,
    pub subs: Vec<Sub>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sub {
    pub key: String,
    pub title: String,
    pub url: String,
    pub cards: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Count {
    pub count: usize,
    pub word: String,
    pub strong: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cover {
    pub line: String,
    pub sub: String,
    pub retry: bool,
    pub spin: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Fact {
    pub text: String,
    pub link: Option<String>,
    pub link_name: Option<String>,
    pub ready: Option<String>,
    pub left: Option<u64>,
    pub checks: bool,
    pub quiet: Option<String>,
    pub say: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CardColour {
    Amber,
    Red,
    Blue,
    Green,
    #[default]
    #[serde(alias = "gray", alias = "muted")]
    Grey,
}

impl CardColour {
    pub fn of(word: &str) -> CardColour {
        match word {
            "amber" => CardColour::Amber,
            "red" => CardColour::Red,
            "blue" => CardColour::Blue,
            "green" => CardColour::Green,
            _ => CardColour::Grey,
        }
    }

    pub fn panel_tone(self) -> PanelTone {
        match self {
            CardColour::Amber => PanelTone::Amber,
            CardColour::Red => PanelTone::Red,
            CardColour::Blue => PanelTone::Blue,
            CardColour::Green => PanelTone::Green,
            CardColour::Grey => PanelTone::Grey,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CardMark {
    You,
    Fix,
    Run,
    #[default]
    Idle,
    Chk,
}

impl CardMark {
    pub fn of(word: &str) -> CardMark {
        match word {
            "you" => CardMark::You,
            "fix" => CardMark::Fix,
            "run" => CardMark::Run,
            "chk" => CardMark::Chk,
            _ => CardMark::Idle,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            CardMark::You => "you",
            CardMark::Fix => "fix",
            CardMark::Run => "run",
            CardMark::Idle => "idle",
            CardMark::Chk => "chk",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RowMark {
    Crit,
    Major,
    Minor,
    Comment,
    Check,
    #[serde(rename = "check-soft")]
    CheckSoft,
    Conflict,
    Run,
    #[default]
    Wait,
    Act,
    Ok,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Piece {
    Text {
        #[serde(default)]
        text: String,
    },
    Code {
        #[serde(default)]
        text: String,
    },
    #[serde(rename = "b")]
    Bold {
        #[serde(default)]
        pieces: Vec<Piece>,
    },
}

impl Piece {
    pub fn parse(words: &str) -> Vec<Piece> {
        prw_types::inline::Inline::parse(words)
            .into_iter()
            .map(Self::from_inline)
            .collect()
    }

    fn from_inline(piece: prw_types::inline::InlinePiece) -> Piece {
        match piece {
            prw_types::inline::InlinePiece::Text(text) => Piece::Text { text },
            prw_types::inline::InlinePiece::Code(text) => Piece::Code { text },
            prw_types::inline::InlinePiece::Bold(pieces) => Piece::Bold {
                pieces: pieces.into_iter().map(Self::from_inline).collect(),
            },
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlanCriterion {
    pub text: String,
    pub pieces: Vec<Piece>,
    pub status: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CardStep {
    pub name: String,
    pub state: String,
    pub word: String,
    pub fact: String,
    pub lead: String,
    pub clock: String,
    pub since: String,
    pub life: String,
    pub doing: String,
    pub doing_since: String,
    pub doing_clock: String,
    pub said: String,
    pub session: String,
    pub session_name: String,
    pub url: String,
    pub label: String,
}

impl CardStep {
    pub fn is_active(&self) -> bool {
        self.life == "active"
    }

    pub fn watch(&self) -> Option<Watch> {
        if !self.is_active() || self.session.is_empty() {
            return None;
        }
        let name = if self.session_name.is_empty() {
            self.session.clone()
        } else {
            format!("{}: {}", self.session, self.session_name)
        };
        Some(Watch {
            id: self.session.clone(),
            name,
        })
    }

    pub fn shown_fact(&self, now: i64) -> (String, Option<Duration>) {
        if !self.since.is_empty() && !self.lead.is_empty() {
            if let Some(began) = clock::parse(&self.since) {
                return (
                    format!("{}{}", self.lead, clock::span(now - began)),
                    Some(clock::span_change(now - began)),
                );
            }
        }
        (self.fact.clone(), None)
    }

    pub fn shown_doing_age(&self, now: i64) -> (String, Option<Duration>) {
        if !self.doing_since.is_empty() {
            if let Some(began) = clock::parse(&self.doing_since) {
                return (
                    clock::span(now - began),
                    Some(clock::span_change(now - began)),
                );
            }
        }
        (self.doing_clock.clone(), None)
    }

    pub fn shown_said(&self) -> Option<&str> {
        let said = self.said.trim();
        if said.is_empty() {
            return None;
        }
        let clean = |text: &str| {
            text.trim()
                .trim_end_matches('…')
                .trim_end_matches("...")
                .trim()
                .to_lowercase()
        };
        (clean(said) != clean(&self.doing)).then_some(said)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewCriterion {
    pub n: String,
    pub says: String,
    pub verdict: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewCriteria {
    pub rows: Vec<ReviewCriterion>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CardReview {
    pub running: bool,
    pub count: String,
    pub summary: String,
    pub criteria: Option<ReviewCriteria>,
    pub facts: ReviewFacts,
    pub fixed: Option<ReviewFixed>,
    pub settled: Option<ReviewSettled>,
    pub rows: Vec<FoldRow>,
    #[serde(flatten)]
    pub run: Run,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Run {
    pub steps: Vec<RunStep>,
    pub presses: Vec<FoldPress>,
    pub session: Option<Watch>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunState {
    Done,
    Now,
    Held,
    Skip,
    #[default]
    Wait,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunStep {
    pub name: String,
    pub state: RunState,
    pub words: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CardAuto {
    pub auto_fix: bool,
    pub auto_push: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Card {
    pub key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub repo: String,
    pub number: prw_types::PrNumber,
    pub title: String,
    pub url: String,
    pub lines: Option<u64>,
    pub draft: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stale: Option<bool>,
    pub colour: CardColour,
    pub word: String,
    pub icon: Option<String>,
    pub tip: Option<String>,
    pub mark: CardMark,
    pub calls: usize,
    pub age: Option<String>,
    pub old: bool,
    #[serde(rename = "lastRead")]
    pub last_read: Option<LastRead>,
    pub fact: Option<Fact>,
    pub steps: Vec<CardStep>,
    pub fold: Option<CardFold>,
    pub review: Option<CardReview>,
    #[serde(flatten)]
    pub auto: CardAuto,
    pub auto_review: Option<AutoReviewLine>,
    pub merge_after: Option<BlockedLine>,
    pub ticket: Option<String>,
    pub plan: Vec<PlanCriterion>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub go: Option<Go>,
    pub send_all: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tell: Option<Tell>,
    pub wait_ticket: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ticket_stop: Option<TicketStop>,
    pub stopped: Option<StoppedInfo>,
    pub did: Option<DidPanel>,
    pub hand: Option<HandSteps>,
    pub ticket_claim: Option<TicketClaim>,
    pub reviewers: Option<Reviewers>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slack_threads: Vec<SlackThread>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub needs: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TicketClaim {
    pub key: String,
    pub name: String,
    pub line: String,
    pub closed: String,
    pub hover: String,
}

impl TicketClaim {
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "key": self.key,
            "name": self.name,
            "line": self.line,
            "closed": self.closed,
            "hover": self.hover,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StoppedInfo {
    pub left: String,
    pub stays: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub gated: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Go {
    #[serde(rename = "do")]
    pub word: String,
    pub words: String,
    pub tip: String,
    pub off: bool,
    pub asks: bool,
    #[serde(rename = "askFor")]
    pub ask_for: AskFor,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tell {
    pub name: String,
    pub session: String,
    pub moves: Vec<TellMove>,
    pub leftovers: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TellMove {
    #[serde(rename = "do")]
    pub word: String,
    pub words: String,
    pub tip: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TicketStop {
    pub key: String,
    #[serde(deserialize_with = "StateVersion::deserialize_opt")]
    pub version: Option<StateVersion>,
}

pub mod parts {
    pub const READY: &str = "ready";
    pub const SOFT: &str = "soft";
    pub const REVIEW: &str = "review";
    pub const PLAN: &str = "plan";
    pub const SETTLED: &str = "settled";
    pub const REVIEWERS: &str = "reviewers";
    pub const AUTO: &str = "auto";
}

impl Card {
    pub fn has_ready_fact(&self) -> bool {
        self.fact
            .as_ref()
            .and_then(|fact| fact.ready.as_deref())
            .is_some_and(|ready| !ready.is_empty())
    }

    pub fn fact_words(&self) -> Option<String> {
        let fact = self.fact.as_ref()?;
        if let Some(ready) = fact.ready.as_deref().filter(|r| !r.is_empty()) {
            return Some(match ready {
                "review" => format!(
                    "Ready for review · {}",
                    FoldLine::waiting(&fact.say, fact.checks)
                ),
                "not" => format!("Not ready · {} left before merge", fact.left.unwrap_or(0)),
                _ => "Ready to merge · all clear".to_string(),
            });
        }
        if fact.text.is_empty() {
            return None;
        }
        if fact.quiet.as_deref().is_some_and(|q| !q.is_empty()) {
            return Some(fact.text.clone());
        }
        if fact.link.as_deref().is_some_and(|l| !l.is_empty()) {
            let name = fact
                .link_name
                .as_deref()
                .filter(|n| !n.is_empty())
                .unwrap_or("link");
            return Some(format!("{} · {name} ↗", fact.text));
        }
        Some(fact.text.clone())
    }

    pub fn meta(&self) -> String {
        let repo = (!self.repo.is_empty()).then(|| self.repo.clone());
        let age = self.age_words().map(String::from);
        let parts: Vec<String> = repo
            .into_iter()
            .chain(self.size_facts())
            .chain(age)
            .collect();
        parts.join(" · ")
    }

    pub fn link_words(&self) -> String {
        let short = self.repo.rsplit('/').next().unwrap_or_default();
        let words = format!("{short} #{} \u{2197}", self.number);
        words.trim_start().to_string()
    }

    pub fn age_words(&self) -> Option<&str> {
        self.age.as_deref().filter(|age| !age.is_empty())
    }

    pub fn facts(&self, in_group: bool) -> Vec<String> {
        let mut parts = Vec::with_capacity(5);
        if !in_group {
            if let Some(ticket) = self.ticket.as_deref().filter(|key| !key.is_empty()) {
                parts.push(ticket.to_string());
            }
        }
        parts.extend(self.size_facts());
        if let Some(claim) = self.ticket_claim.as_ref().filter(|c| !c.closed.is_empty()) {
            parts.push(claim.closed.clone());
        }
        parts
    }

    fn size_facts(&self) -> impl Iterator<Item = String> {
        let lines = self.lines.map(|lines| format!("{lines} lines"));
        let draft = self.draft.then(|| "draft".to_string());
        [lines, draft].into_iter().flatten()
    }

    fn findings_count(&self) -> Option<usize> {
        let num = self
            .word
            .strip_suffix(" findings")
            .or_else(|| self.word.strip_suffix(" finding"))?;
        num.parse().ok()
    }

    pub fn stand_word(&self) -> &str {
        if self.calls > 0 && self.findings_count().is_some() {
            ""
        } else {
            self.word.as_str()
        }
    }

    pub fn calls_words(&self) -> Option<String> {
        match self.calls {
            0 => None,
            n => match self.findings_count() {
                Some(total) if total != n => {
                    Some(format!("Needs your call · {n} of {}", self.word))
                }
                _ if n == 1 => Some("Needs your call".to_string()),
                _ => Some(format!("Needs your call · {n}")),
            },
        }
    }
}

#[cfg(test)]
#[path = "tests/myprs.rs"]
mod tests;

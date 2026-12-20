use prw_types::{clock, StateVersion};
use serde::{Deserialize, Serialize};
use std::time::Duration;

use crate::did::DidPanel;
use crate::handsteps::HandSteps;
pub use crate::mineparts::{
    AutoReviewLine, BlockedLine, CardFold, FoldLine, FoldMark, FoldOpens, FoldOwner, FoldPress,
    FoldRow, HoldCondition, HoldPr, LastRead, MainCi, MarkChoice, PressAsk, ReplyLine, ReplyPart,
    ReplyThread, ReviewFacts, ReviewFixed, ReviewSettled, Reviewers, SoftFold, Watch,
};
use crate::wire::NullDefault;

const META_ROOM: usize = 96;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MyPrs {
    #[serde(deserialize_with = "NullDefault::read")]
    pub band: Band,
    pub cover: Option<Cover>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub watched: Vec<Watched>,
    #[serde(
        rename = "autoReview",
        default = "NullDefault::default_true",
        deserialize_with = "NullDefault::read_true"
    )]
    pub auto_review: bool,
    #[serde(rename = "jiraSignedIn", deserialize_with = "NullDefault::read")]
    pub jira_signed_in: bool,
    #[serde(rename = "configStamp", deserialize_with = "NullDefault::read")]
    pub config_stamp: String,
}

impl MyPrs {
    pub fn parse(body: &str) -> Result<MyPrs, serde_json::Error> {
        serde_json::from_str(body)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Watched {
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub host: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub repo: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub branch: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub auto_review: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub waiting: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub error: String,
    pub main_ci: Option<MainCi>,
}

impl Watched {
    pub fn label(&self) -> String {
        format!("Main CI, {}", self.name)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Band {
    #[serde(deserialize_with = "NullDefault::read")]
    pub count: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub counts: Vec<Count>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub cards: Vec<Card>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub groups: Vec<Group>,
    #[serde(rename = "rebaseAll", deserialize_with = "NullDefault::read")]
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
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub url: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub count: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub owner: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub say: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub needs: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub fold: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub cards: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub subs: Vec<Sub>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sub {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub url: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub cards: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Count {
    #[serde(deserialize_with = "NullDefault::read")]
    pub count: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub word: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub strong: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cover {
    #[serde(deserialize_with = "NullDefault::read")]
    pub line: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub sub: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub retry: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub spin: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Fact {
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    pub link: Option<String>,
    pub link_name: Option<String>,
    pub ready: Option<String>,
    pub left: Option<u64>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub checks: bool,
    pub quiet: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub say: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CardColour {
    Amber,
    Red,
    Blue,
    Green,
    #[serde(alias = "gray", alias = "muted")]
    Grey,
    #[default]
    #[serde(other)]
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CardMark {
    You,
    Fix,
    Run,
    #[default]
    #[serde(other)]
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RowMark {
    Crit,
    Major,
    Run,
    Act,
    #[default]
    #[serde(other)]
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Piece {
    Text {
        #[serde(default, deserialize_with = "NullDefault::read")]
        text: String,
    },
    Code {
        #[serde(default, deserialize_with = "NullDefault::read")]
        text: String,
    },
    #[serde(rename = "b")]
    Bold {
        #[serde(default, deserialize_with = "NullDefault::read")]
        pieces: Vec<Piece>,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlanCriterion {
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub pieces: Vec<Piece>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub status: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CardStep {
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub state: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub word: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub fact: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub lead: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub clock: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub since: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub life: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub doing: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub doing_since: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub doing_clock: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub said: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub session: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub session_name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub url: String,
    #[serde(deserialize_with = "NullDefault::read")]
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
    #[serde(deserialize_with = "NullDefault::read")]
    pub n: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub says: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub verdict: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewCriteria {
    #[serde(deserialize_with = "NullDefault::read")]
    pub rows: Vec<ReviewCriterion>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CardReview {
    #[serde(deserialize_with = "NullDefault::read")]
    pub running: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub count: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub summary: String,
    pub criteria: Option<ReviewCriteria>,
    pub facts: ReviewFacts,
    pub fixed: Option<ReviewFixed>,
    pub settled: Option<ReviewSettled>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub rows: Vec<FoldRow>,
    #[serde(flatten)]
    pub run: Run,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Run {
    #[serde(deserialize_with = "NullDefault::read")]
    pub steps: Vec<RunStep>,
    #[serde(deserialize_with = "NullDefault::read")]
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
    #[serde(other)]
    Wait,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunStep {
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub state: RunState,
    #[serde(deserialize_with = "NullDefault::read")]
    pub words: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CardAuto {
    #[serde(deserialize_with = "NullDefault::read")]
    pub auto_fix: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub auto_push: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Card {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub repo: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub number: prw_types::PrNumber,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub url: String,
    pub lines: Option<u64>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub draft: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head7: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stale: Option<bool>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub colour: CardColour,
    #[serde(deserialize_with = "NullDefault::read")]
    pub word: String,
    pub icon: Option<String>,
    pub tip: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub mark: CardMark,
    #[serde(deserialize_with = "NullDefault::read")]
    pub calls: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_at: Option<String>,
    pub age: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub old: bool,
    #[serde(rename = "lastRead")]
    pub last_read: Option<LastRead>,
    pub fact: Option<Fact>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub steps: Vec<CardStep>,
    pub fold: Option<CardFold>,
    pub review: Option<CardReview>,
    #[serde(flatten)]
    pub auto: CardAuto,
    pub auto_review: Option<AutoReviewLine>,
    pub merge_after: Option<BlockedLine>,
    pub ticket: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub plan: Vec<PlanCriterion>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub go: Option<Go>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub send_all: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tell: Option<Tell>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub wait_ticket: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ticket_stop: Option<TicketStop>,
    pub stopped: Option<StoppedInfo>,
    pub did: Option<DidPanel>,
    pub hand: Option<HandSteps>,
    pub ticket_claim: Option<TicketClaim>,
    pub reviewers: Option<Reviewers>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub needs: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TicketClaim {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub line: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub closed: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub hover: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StoppedInfo {
    #[serde(deserialize_with = "NullDefault::read")]
    pub left: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub stays: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Go {
    #[serde(rename = "do", deserialize_with = "NullDefault::read")]
    pub word: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub words: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tip: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub off: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub asks: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tell {
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub session: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub moves: Vec<TellMove>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub leftovers: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TellMove {
    #[serde(rename = "do", deserialize_with = "NullDefault::read")]
    pub word: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub words: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tip: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TicketStop {
    #[serde(deserialize_with = "NullDefault::read")]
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
        let mut meta = String::with_capacity(META_ROOM);
        meta.push_str(&self.repo);
        self.push_meta(&mut meta);
        meta
    }

    pub fn link_words(&self) -> String {
        let short = self.repo.rsplit('/').next().unwrap_or_default();
        let words = format!("{short} #{} \u{2197}", self.number);
        words.trim_start().to_string()
    }

    pub fn second_parts(&self, in_group: bool) -> Vec<String> {
        let mut parts = Vec::with_capacity(5);
        if !in_group {
            if let Some(ticket) = self.ticket.as_deref().filter(|key| !key.is_empty()) {
                parts.push(ticket.to_string());
            }
        }
        if let Some(lines) = self.lines {
            parts.push(format!("{lines} lines"));
        }
        if self.draft {
            parts.push("draft".to_string());
        }
        if let Some(age) = self.age.as_deref().filter(|age| !age.is_empty()) {
            parts.push(age.to_string());
        }
        if let Some(claim) = self.ticket_claim.as_ref().filter(|c| !c.closed.is_empty()) {
            parts.push(claim.closed.clone());
        }
        parts
    }

    pub fn second_line(&self, in_group: bool) -> String {
        self.second_parts(in_group).join(" · ")
    }

    fn push_meta(&self, line: &mut String) {
        if let Some(lines) = self.lines {
            Self::push_part(line, &format!("{lines} lines"));
        }
        if self.draft {
            Self::push_part(line, "draft");
        }
        if let Some(age) = self.age.as_deref().filter(|age| !age.is_empty()) {
            Self::push_part(line, age);
        }
    }

    fn push_part(line: &mut String, part: &str) {
        if !line.is_empty() {
            line.push_str(" · ");
        }
        line.push_str(part);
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
                    Some(format!("needs your call · {n} of {}", self.word))
                }
                _ if n == 1 => Some("needs your call".to_string()),
                _ => Some(format!("needs your call · {n}")),
            },
        }
    }
}

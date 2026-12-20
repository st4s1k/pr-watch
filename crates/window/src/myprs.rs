use crate::autoreview::AutoReviewLine;
use crate::blockedline::BlockedLine;
use crate::did::DidPanel;
use crate::handsteps::HandSteps;
use crate::lastread::LastRead;
use crate::mainci::MainCi;
use crate::reviewersrow::Reviewers;
use crate::reviewfold::{ReviewFacts, ReviewFixed, ReviewSettled};
use crate::sessions::Watch;
use prw_ui::theme::Tone;
use prw_ui::widgets::Mark;
use serde::{Deserialize, Deserializer};

const META_ROOM: usize = 96;

pub(crate) fn null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

fn default_true() -> bool {
    true
}

fn null_true<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Option::<bool>::deserialize(deserializer)?.unwrap_or(true))
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct MyPrs {
    #[serde(deserialize_with = "null_default")]
    pub band: Band,
    pub cover: Option<Cover>,
    #[serde(deserialize_with = "null_default")]
    pub watched: Vec<Watched>,
    #[serde(
        rename = "autoReview",
        default = "default_true",
        deserialize_with = "null_true"
    )]
    pub auto_review: bool,
    #[serde(rename = "jiraSignedIn", deserialize_with = "null_default")]
    pub jira_signed_in: bool,
    #[serde(rename = "configStamp", deserialize_with = "null_default")]
    pub config_stamp: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Watched {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub host: String,
    #[serde(deserialize_with = "null_default")]
    pub repo: String,
    #[serde(deserialize_with = "null_default")]
    pub branch: String,
    #[serde(deserialize_with = "null_default")]
    pub auto_review: bool,
    #[serde(deserialize_with = "null_default")]
    pub waiting: bool,
    #[serde(deserialize_with = "null_default")]
    pub error: String,
    pub main_ci: Option<MainCi>,
}

impl MyPrs {
    pub fn parse(body: &str) -> Result<MyPrs, serde_json::Error> {
        serde_json::from_str(body)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Band {
    #[serde(deserialize_with = "null_default")]
    pub count: usize,
    #[serde(deserialize_with = "null_default")]
    pub counts: Vec<Count>,
    #[serde(deserialize_with = "null_default")]
    pub cards: Vec<Card>,
    #[serde(deserialize_with = "null_default")]
    pub groups: Vec<Group>,
    #[serde(rename = "rebaseAll", deserialize_with = "null_default")]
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Group {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub url: String,
    #[serde(deserialize_with = "null_default")]
    pub count: String,
    #[serde(deserialize_with = "null_default")]
    pub owner: String,
    #[serde(deserialize_with = "null_default")]
    pub say: String,
    #[serde(deserialize_with = "null_default")]
    pub needs: bool,
    #[serde(deserialize_with = "null_default")]
    pub fold: bool,
    #[serde(deserialize_with = "null_default")]
    pub cards: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub subs: Vec<Sub>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Sub {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub url: String,
    #[serde(deserialize_with = "null_default")]
    pub cards: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Count {
    #[serde(deserialize_with = "null_default")]
    pub count: usize,
    #[serde(deserialize_with = "null_default")]
    pub word: String,
    #[serde(deserialize_with = "null_default")]
    pub strong: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Cover {
    #[serde(deserialize_with = "null_default")]
    pub line: String,
    #[serde(deserialize_with = "null_default")]
    pub sub: String,
    #[serde(deserialize_with = "null_default")]
    pub retry: bool,
    #[serde(deserialize_with = "null_default")]
    pub spin: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Fact {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    pub link: Option<String>,
    pub link_name: Option<String>,
    pub ready: Option<String>,
    pub left: Option<u64>,
    #[serde(deserialize_with = "null_default")]
    pub checks: bool,
    pub quiet: Option<String>,
    #[serde(deserialize_with = "null_default")]
    pub say: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CardMark {
    You,
    Fix,
    Run,
    #[default]
    #[serde(other)]
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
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

impl RowMark {
    pub fn mark(self) -> Mark {
        match self {
            RowMark::Crit => Mark::Diamond,
            RowMark::Major | RowMark::Act => Mark::Ring(Tone::Amber),
            RowMark::Run => Mark::Ring(Tone::Blue),
            RowMark::Other => Mark::Hollow,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Piece {
    Text {
        #[serde(default, deserialize_with = "null_default")]
        text: String,
    },
    Code {
        #[serde(default, deserialize_with = "null_default")]
        text: String,
    },
    #[serde(rename = "b")]
    Bold {
        #[serde(default, deserialize_with = "null_default")]
        pieces: Vec<Piece>,
    },
}

impl Piece {
    pub fn to_ui(&self) -> prw_ui::inline::Piece {
        match self {
            Piece::Text { text } => prw_ui::inline::Piece::Text(text.clone()),
            Piece::Code { text } => prw_ui::inline::Piece::Code(text.clone()),
            Piece::Bold { pieces } => {
                prw_ui::inline::Piece::Bold(pieces.iter().map(Piece::to_ui).collect())
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PlanCriterion {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    #[serde(deserialize_with = "null_default")]
    pub pieces: Vec<Piece>,
    #[serde(deserialize_with = "null_default")]
    pub status: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CardStep {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub state: String,
    #[serde(deserialize_with = "null_default")]
    pub word: String,
    #[serde(deserialize_with = "null_default")]
    pub fact: String,
    #[serde(deserialize_with = "null_default")]
    pub lead: String,
    #[serde(deserialize_with = "null_default")]
    pub clock: String,
    #[serde(deserialize_with = "null_default")]
    pub since: String,
    #[serde(deserialize_with = "null_default")]
    pub life: String,
    #[serde(deserialize_with = "null_default")]
    pub doing: String,
    #[serde(deserialize_with = "null_default")]
    pub doing_since: String,
    #[serde(deserialize_with = "null_default")]
    pub doing_clock: String,
    #[serde(deserialize_with = "null_default")]
    pub said: String,
    #[serde(deserialize_with = "null_default")]
    pub session: String,
    #[serde(deserialize_with = "null_default")]
    pub session_name: String,
    #[serde(deserialize_with = "null_default")]
    pub url: String,
    #[serde(deserialize_with = "null_default")]
    pub label: String,
}

impl CardStep {
    pub fn is_active(&self) -> bool {
        self.life == "active"
    }

    pub fn watch(&self) -> Option<crate::sessions::Watch> {
        if !self.is_active() || self.session.is_empty() {
            return None;
        }
        let name = if self.session_name.is_empty() {
            self.session.clone()
        } else {
            format!("{}: {}", self.session, self.session_name)
        };
        Some(crate::sessions::Watch {
            id: self.session.clone(),
            name,
        })
    }

    pub fn shown_fact(&self, now: i64) -> (String, Option<std::time::Duration>) {
        if !self.since.is_empty() && !self.lead.is_empty() {
            if let Some(began) = prw_types::clock::parse(&self.since) {
                return (
                    format!("{}{}", self.lead, prw_types::clock::span(now - began)),
                    Some(prw_types::clock::span_change(now - began)),
                );
            }
        }
        (self.fact.clone(), None)
    }

    pub fn shown_doing_age(&self, now: i64) -> (String, Option<std::time::Duration>) {
        if !self.doing_since.is_empty() {
            if let Some(began) = prw_types::clock::parse(&self.doing_since) {
                return (
                    prw_types::clock::span(now - began),
                    Some(prw_types::clock::span_change(now - began)),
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct FoldPress {
    #[serde(rename = "do", deserialize_with = "null_default")]
    pub word: String,
    #[serde(deserialize_with = "null_default")]
    pub words: String,
    #[serde(deserialize_with = "null_default")]
    pub tip: String,
    pub ask: Option<PressAsk>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PressAsk {
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub sub: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct FoldOwner {
    #[serde(deserialize_with = "null_default")]
    pub kind: String,
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub said: String,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    pub again: Option<FoldPress>,
    #[serde(deserialize_with = "null_default")]
    pub start: bool,
    #[serde(deserialize_with = "null_default")]
    pub holds: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct FoldRow {
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub kind: String,
    #[serde(deserialize_with = "null_default")]
    pub mark: RowMark,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub who: String,
    #[serde(deserialize_with = "null_default")]
    pub words: String,
    #[serde(deserialize_with = "null_default")]
    pub call: bool,
    #[serde(deserialize_with = "null_default")]
    pub body: bool,
    #[serde(deserialize_with = "null_default")]
    pub part: String,
    #[serde(deserialize_with = "null_default")]
    pub owner: FoldOwner,
    #[serde(default)]
    pub opens: serde_json::Value,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct FoldLine {
    #[serde(deserialize_with = "null_default")]
    pub state: String,
    pub left: Option<u64>,
    #[serde(deserialize_with = "null_default")]
    pub checks: bool,
    #[serde(deserialize_with = "null_default")]
    pub say: String,
    #[serde(deserialize_with = "null_default")]
    pub asked: Vec<String>,
}

impl FoldLine {
    pub fn waiting(say: &str, checks: bool) -> &str {
        match say {
            "" if checks => "waits for checks and a teammate's approval",
            "" => "waits for a teammate's approval",
            said => said,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct SoftFold {
    #[serde(deserialize_with = "null_default")]
    pub summary: String,
    #[serde(deserialize_with = "null_default")]
    pub rows: Vec<FoldRow>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CardFold {
    #[serde(deserialize_with = "null_default")]
    pub line: FoldLine,
    #[serde(deserialize_with = "null_default")]
    pub rows: Vec<FoldRow>,
    #[serde(deserialize_with = "null_default")]
    pub green: String,
    #[serde(deserialize_with = "null_default")]
    pub heads: Vec<String>,
    pub soft: Option<SoftFold>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ReviewCriterion {
    #[serde(deserialize_with = "null_default")]
    pub n: String,
    #[serde(deserialize_with = "null_default")]
    pub says: String,
    #[serde(deserialize_with = "null_default")]
    pub verdict: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ReviewCriteria {
    #[serde(deserialize_with = "null_default")]
    pub rows: Vec<ReviewCriterion>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CardReview {
    #[serde(deserialize_with = "null_default")]
    pub running: bool,
    #[serde(deserialize_with = "null_default")]
    pub count: String,
    #[serde(deserialize_with = "null_default")]
    pub summary: String,
    pub criteria: Option<ReviewCriteria>,
    pub facts: ReviewFacts,
    pub fixed: Option<ReviewFixed>,
    pub settled: Option<ReviewSettled>,
    #[serde(deserialize_with = "null_default")]
    pub rows: Vec<FoldRow>,
    #[serde(flatten)]
    pub run: Run,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Run {
    #[serde(deserialize_with = "null_default")]
    pub steps: Vec<RunStep>,
    #[serde(deserialize_with = "null_default")]
    pub presses: Vec<FoldPress>,
    pub session: Option<Watch>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct RunStep {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub state: RunState,
    #[serde(deserialize_with = "null_default")]
    pub words: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CardAuto {
    #[serde(deserialize_with = "null_default")]
    pub auto_fix: bool,
    #[serde(deserialize_with = "null_default")]
    pub auto_push: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Card {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub repo: String,
    #[serde(deserialize_with = "null_default")]
    pub number: prw_types::PrNumber,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub url: String,
    pub lines: Option<u64>,
    #[serde(deserialize_with = "null_default")]
    pub draft: bool,
    #[serde(deserialize_with = "null_default")]
    pub colour: CardColour,
    #[serde(deserialize_with = "null_default")]
    pub word: String,
    pub icon: Option<String>,
    pub tip: Option<String>,
    #[serde(deserialize_with = "null_default")]
    pub mark: CardMark,
    #[serde(deserialize_with = "null_default")]
    pub calls: usize,
    pub age: Option<String>,
    #[serde(deserialize_with = "null_default")]
    pub old: bool,
    #[serde(rename = "lastRead")]
    pub last_read: Option<LastRead>,
    pub fact: Option<Fact>,
    #[serde(deserialize_with = "null_default")]
    pub steps: Vec<CardStep>,
    pub fold: Option<CardFold>,
    pub review: Option<CardReview>,
    #[serde(flatten)]
    pub auto: CardAuto,
    pub auto_review: Option<AutoReviewLine>,
    pub merge_after: Option<BlockedLine>,
    pub ticket: Option<String>,
    #[serde(deserialize_with = "null_default")]
    pub plan: Vec<PlanCriterion>,
    pub go: Option<Go>,
    #[serde(deserialize_with = "null_default")]
    pub send_all: bool,
    pub tell: Option<Tell>,
    #[serde(deserialize_with = "null_default")]
    pub wait_ticket: String,
    pub ticket_stop: Option<TicketStop>,
    pub stopped: Option<StoppedInfo>,
    pub did: Option<DidPanel>,
    pub hand: Option<HandSteps>,
    pub ticket_claim: Option<TicketClaim>,
    pub reviewers: Option<Reviewers>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct TicketClaim {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub line: String,
    #[serde(deserialize_with = "null_default")]
    pub closed: String,
    #[serde(deserialize_with = "null_default")]
    pub hover: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct StoppedInfo {
    #[serde(deserialize_with = "null_default")]
    pub left: String,
    #[serde(deserialize_with = "null_default")]
    pub stays: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Go {
    #[serde(rename = "do", deserialize_with = "null_default")]
    pub word: String,
    #[serde(deserialize_with = "null_default")]
    pub words: String,
    #[serde(deserialize_with = "null_default")]
    pub tip: String,
    #[serde(deserialize_with = "null_default")]
    pub off: bool,
    #[serde(deserialize_with = "null_default")]
    pub asks: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Tell {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub session: String,
    #[serde(deserialize_with = "null_default")]
    pub moves: Vec<TellMove>,
    #[serde(deserialize_with = "null_default")]
    pub leftovers: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct TellMove {
    #[serde(rename = "do", deserialize_with = "null_default")]
    pub word: String,
    #[serde(deserialize_with = "null_default")]
    pub words: String,
    #[serde(deserialize_with = "null_default")]
    pub tip: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct TicketStop {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub version: String,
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
    pub fn tone(&self) -> Tone {
        match self.colour {
            CardColour::Amber => Tone::Amber,
            CardColour::Red => Tone::Red,
            CardColour::Blue => Tone::Blue,
            CardColour::Green => Tone::Green,
            CardColour::Grey => Tone::Muted,
            CardColour::Other => Tone::Plain,
        }
    }

    pub fn mark(&self) -> Mark {
        match self.mark {
            CardMark::You => Mark::Ring(Tone::Amber),
            CardMark::Fix => Mark::Ring(Tone::Red),
            CardMark::Run => Mark::Ring(Tone::Blue),
            CardMark::Other => Mark::Hollow,
        }
    }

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
            let ticket = self.ticket.as_deref().filter(|key| !key.is_empty());
            parts.push(ticket.unwrap_or("no subtask").to_string());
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

// The wire types of `GET /api/my-prs`: the My PRs band and its optional offline cover, parsed straight from `prw serve`.
// Kept in `prw-window`, never in `prw-ui`, so the shared toolkit knows nothing of PR Watch's state.
use crate::did::DidPanel;
use crate::sessions::Watch;
use prw_ui::theme::Tone;
use prw_ui::widgets::Mark;
use serde::{Deserialize, Deserializer};

/// Deserialises `null` as the type's default, so an unset JSON key never fails to parse.
pub(crate) fn null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

/// The whole `/api/my-prs` answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct MyPrs {
    #[serde(deserialize_with = "null_default")]
    pub band: Band,
    pub cover: Option<Cover>,
    /// The repos `prw` watches, in the order of its config: the sidebar's Repos list. None from an older `prw serve`.
    #[serde(deserialize_with = "null_default")]
    pub watched: Vec<Watched>,
    /// Whether Jira is configured and signed in (`jira_site` and saved credentials).
    #[serde(rename = "jiraSignedIn", deserialize_with = "null_default")]
    pub jira_signed_in: bool,
}

/// A watched repo of the sidebar's Repos list, as `prw` reads it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Watched {
    /// The short name the cards name it by ("orders").
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    /// The GitHub name ("acme/orders").
    #[serde(deserialize_with = "null_default")]
    pub repo: String,
    /// The repo's own Auto review switch.
    #[serde(deserialize_with = "null_default")]
    pub auto_review: bool,
    /// Its first read is still to come.
    #[serde(deserialize_with = "null_default")]
    pub waiting: bool,
    /// Why its last read failed, empty when it read well.
    #[serde(deserialize_with = "null_default")]
    pub error: String,
}

impl MyPrs {
    pub fn parse(body: &str) -> Result<MyPrs, serde_json::Error> {
        serde_json::from_str(body)
    }
}

/// The band: how many open PRs, the state counts for the header, and each card's row.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Band {
    #[serde(deserialize_with = "null_default")]
    pub count: usize,
    #[serde(deserialize_with = "null_default")]
    pub counts: Vec<Count>,
    #[serde(deserialize_with = "null_default")]
    pub cards: Vec<Card>,
    /// The cards by ticket, as `prw` groups them: none while Jira is signed out, or when an older `prw serve` does not say.
    #[serde(deserialize_with = "null_default")]
    pub groups: Vec<Group>,
    /// The keys of the cards behind main that no rebase runs on, when there are two or more: Rebase all behind takes them.
    #[serde(rename = "rebaseAll", deserialize_with = "null_default")]
    pub rebase_all: Vec<String>,
}

impl Band {
    /// The card of this key.
    pub fn card(&self, key: &str) -> Option<&Card> {
        self.cards.iter().find(|card| card.key == key)
    }
}

/// A group of the band: a story, a ticket with several PRs or "No ticket" fold at their title line (`fold`); a ticket
/// with one PR is a plain card. The cards are named by key and live in `Band::cards`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Group {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    /// "[API-7] Cancel an order", the key alone, or "No ticket".
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    /// The ticket's address in Jira, none for "No ticket".
    #[serde(deserialize_with = "null_default")]
    pub url: String,
    /// "1 PR" or "3 PRs".
    #[serde(deserialize_with = "null_default")]
    pub count: String,
    /// Who acts first: "You:" or "Nothing for you now:"; none for a title line with no note.
    #[serde(deserialize_with = "null_default")]
    pub owner: String,
    /// The first card's word: "2 findings".
    #[serde(deserialize_with = "null_default")]
    pub say: String,
    /// Whether a card of the group needs you: its `owner` word is drawn warm.
    #[serde(deserialize_with = "null_default")]
    pub needs: bool,
    #[serde(deserialize_with = "null_default")]
    pub fold: bool,
    /// The group's own cards (a story's, not its subtasks'), by key.
    #[serde(deserialize_with = "null_default")]
    pub cards: Vec<String>,
    /// A story's subtasks that have PRs, each a line over its cards.
    #[serde(deserialize_with = "null_default")]
    pub subs: Vec<Sub>,
}

/// A subtask line of a story's group: "API-2 ↗ · Settle gifts", with its cards under it.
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

/// One count in the header ("2 need you", "1 reviewing").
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

/// The cover over the list when every watched repo failed to read from GitHub.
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

/// The words under a card's state word (shown on hover on the row and in the detail head).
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
}

/// The card's state colour on the wire (`"amber"`, `"red"`, `"blue"`, `"green"`, `"grey"`).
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

/// The row's leading mark on the wire (`"you"`, `"fix"`, `"run"`, else hollow).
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

/// A fold row's leading mark on the wire: a finding's `crit` or `major`, an item's `run` or `act`, else hollow.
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
    /// The mark the toolkit draws: a diamond for critical, ringed amber for major and act, blue for run, else hollow.
    pub fn mark(self) -> Mark {
        match self {
            RowMark::Crit => Mark::Diamond,
            RowMark::Major | RowMark::Act => Mark::Ring(Tone::Amber),
            RowMark::Run => Mark::Ring(Tone::Blue),
            RowMark::Other => Mark::Hollow,
        }
    }
}

/// One inline text piece on the wire (`text`, `code`, or `b` holding pieces).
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
    /// Converts this wire piece into a shared toolkit `prw_ui::inline::Piece`.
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

/// One acceptance criterion from the ticket's `plan.md`.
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

/// One step of an opened card's strip (Review, Fix, Push, Merge).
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
    pub doing: String,
    #[serde(deserialize_with = "null_default")]
    pub url: String,
    #[serde(deserialize_with = "null_default")]
    pub label: String,
}

/// A press a fold row's owner cell offers, as `prw` gives it: the button word it sends back, its words and its tip.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct FoldPress {
    #[serde(rename = "do", deserialize_with = "null_default")]
    pub word: String,
    #[serde(deserialize_with = "null_default")]
    pub words: String,
    #[serde(deserialize_with = "null_default")]
    pub tip: String,
    /// The question the press asks first (Stop), when it is one that cannot be taken back.
    pub ask: Option<PressAsk>,
}

/// The question a press asks before it acts, as `prw` words it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PressAsk {
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub sub: String,
}

/// Who acts on a row of the Not ready fold.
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
    /// Your call with no fix session on it: Start a fix session is offered (unless `holds` says who has it).
    #[serde(deserialize_with = "null_default")]
    pub start: bool,
    /// The session that holds the PR, when one does.
    #[serde(deserialize_with = "null_default")]
    pub holds: String,
}

/// One row of the Not ready fold (or its optional-checks sub-fold).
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

/// Summary line of the Not ready fold.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct FoldLine {
    #[serde(deserialize_with = "null_default")]
    pub state: String,
    pub left: Option<u64>,
    #[serde(deserialize_with = "null_default")]
    pub checks: bool,
}

/// The optional failing checks sub-fold inside Not ready.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct SoftFold {
    #[serde(deserialize_with = "null_default")]
    pub summary: String,
    #[serde(deserialize_with = "null_default")]
    pub rows: Vec<FoldRow>,
}

/// The Not ready fold of an opened card.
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

/// One criterion checked by the private review.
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

/// The criteria block of the Review row.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ReviewCriteria {
    #[serde(deserialize_with = "null_default")]
    pub rows: Vec<ReviewCriterion>,
}

/// The Review row of an opened card.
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
    /// What a running review draws.
    #[serde(flatten)]
    pub run: Run,
}

/// What a running review draws, as `prw` gives it on a My PRs card and on a PR reviews card: the nine steps, the presses
/// beside them and the session that runs it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Run {
    /// The nine steps of a running review, in order.
    #[serde(deserialize_with = "null_default")]
    pub steps: Vec<RunStep>,
    /// The presses beside a running review's steps: Pause (Resume once paused) and Stop.
    #[serde(deserialize_with = "null_default")]
    pub presses: Vec<FoldPress>,
    /// The session that runs the review, for Open terminal: none while it has not started one.
    pub session: Option<Watch>,
}

/// Where a step of a running review is.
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

/// One of the nine steps of a running review.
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

/// One PR of yours in the band.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Card {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub repo: String,
    #[serde(deserialize_with = "null_default")]
    pub number: u32,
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
    pub fact: Option<Fact>,
    #[serde(deserialize_with = "null_default")]
    pub steps: Vec<CardStep>,
    pub fold: Option<CardFold>,
    pub review: Option<CardReview>,
    #[serde(deserialize_with = "null_default")]
    pub auto_fix: bool,
    #[serde(deserialize_with = "null_default")]
    pub auto_push: bool,
    pub ticket: Option<String>,
    #[serde(deserialize_with = "null_default")]
    pub plan: Vec<PlanCriterion>,
    /// The card's review button (Review now, Go first), as `prw` words it; none when it offers none.
    pub go: Option<Go>,
    /// An open finding is not told to the session yet: Send all to my session is offered.
    #[serde(deserialize_with = "null_default")]
    pub send_all: bool,
    /// The session told about the PR and the moves it offers; none with nothing to offer.
    pub tell: Option<Tell>,
    /// The ticket a wait for someone is set on, empty while Jira does not say.
    #[serde(deserialize_with = "null_default")]
    pub wait_ticket: String,
    /// The ticket's session Stop on the card ends, when it can be stopped.
    pub ticket_stop: Option<TicketStop>,
    /// What the finished review did, as `prw` words it for the panel What it did opens; none while no pass is kept.
    pub did: Option<DidPanel>,
}

/// The card's review button: the word `prw` takes back, its words and hover, and whether it is cut off.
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
}

/// The session told about a PR: its name, and the moves `prw` offers on it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Tell {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub session: String,
    #[serde(deserialize_with = "null_default")]
    pub moves: Vec<TellMove>,
    /// The files an earlier session left in the PR's copy.
    #[serde(deserialize_with = "null_default")]
    pub leftovers: Vec<String>,
}

/// One move of the telling row (Stop telling, Tell again, Start a new fix session, Keep, Set aside).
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

/// The ticket whose session Stop on a PR's card ends, and its kept step's version, which the press sends.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct TicketStop {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub version: String,
}

/// The names the window keeps a card's folds under, after the card's key (see `Folds::part`).
pub mod parts {
    pub const READY: &str = "ready";
    pub const SOFT: &str = "soft";
    pub const REVIEW: &str = "review";
    pub const PLAN: &str = "plan";
}

impl Card {
    /// The state colour name as a toolkit `Tone`.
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

    /// The row's leading mark: ringed amber for `you`, red for `fix`, blue for `run`, else hollow.
    pub fn mark(&self) -> Mark {
        match self.mark {
            CardMark::You => Mark::Ring(Tone::Amber),
            CardMark::Fix => Mark::Ring(Tone::Red),
            CardMark::Run => Mark::Ring(Tone::Blue),
            CardMark::Other => Mark::Hollow,
        }
    }

    /// The fact's words as `my_prs.html` writes them.
    pub fn fact_words(&self) -> Option<String> {
        let fact = self.fact.as_ref()?;
        if let Some(ready) = fact.ready.as_deref().filter(|r| !r.is_empty()) {
            return Some(match ready {
                "review" if fact.checks => {
                    "Ready for review · waits for checks and a teammate's approval".to_string()
                }
                "review" => "Ready for review · waits for a teammate's approval".to_string(),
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

    /// The metadata line: "repo · N lines · draft · age" (each optional part omitted when absent).
    pub fn meta(&self) -> String {
        let mut meta = self.repo.clone();
        meta.push_str(&self.meta_tail());
        meta
    }

    pub fn meta_tail(&self) -> String {
        use std::fmt::Write as _;
        let age = self.age.as_deref().filter(|age| !age.is_empty());
        if self.lines.is_none() && !self.draft && age.is_none() {
            return String::new();
        }
        let mut tail = String::from(if self.repo.is_empty() { "" } else { " · " });
        let mut separator = "";
        if let Some(lines) = self.lines {
            let _ = write!(tail, "{lines} lines");
            separator = " · ";
        }
        if self.draft {
            tail.push_str(separator);
            tail.push_str("draft");
            separator = " · ";
        }
        if let Some(age) = age {
            tail.push_str(separator);
            tail.push_str(age);
        }
        tail
    }

    /// The amber call badge text when decisions wait for you on this card.
    pub fn calls_words(&self) -> Option<String> {
        match self.calls {
            0 => None,
            1 => Some("needs your call".to_string()),
            n => Some(format!("needs your call · {n}")),
        }
    }
}

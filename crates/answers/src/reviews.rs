use prw_types::clock;
use prw_types::AskFor;
use serde::{Deserialize, Serialize, Serializer};

use crate::did::DidPanel;
use crate::mineparts::{AutoReviewLine, BlockedLine, LastRead};
use crate::myprs::{Cover, Run};
use crate::slack::SlackThread;
use crate::wire::NullDefault;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RowKind {
    You,
    Run,
    Fix,
    #[default]
    #[serde(other)]
    Idle,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunTone {
    Slow,
    Stuck,
    Paused,
    #[default]
    #[serde(other)]
    Calm,
}

impl Serialize for RunTone {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let word = match self {
            RunTone::Slow => "slow",
            RunTone::Stuck => "stuck",
            RunTone::Paused => "paused",
            RunTone::Calm => "",
        };
        serializer.serialize_str(word)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Checks {
    Green,
    Red,
    #[default]
    #[serde(other)]
    None,
}

impl Serialize for Checks {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let word = match self {
            Checks::Green => "green",
            Checks::Red => "red",
            Checks::None => "",
        };
        serializer.serialize_str(word)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CardTone {
    Blue,
    Green,
    Amber,
    Red,
    Plain,
    #[default]
    #[serde(other)]
    Muted,
}

impl CardTone {
    pub const fn as_str(self) -> &'static str {
        match self {
            CardTone::Blue => "blue",
            CardTone::Green => "green",
            CardTone::Amber => "amber",
            CardTone::Red => "red",
            CardTone::Plain => "plain",
            CardTone::Muted => "",
        }
    }

    pub fn of(word: &str) -> Self {
        match word {
            "blue" => CardTone::Blue,
            "green" => CardTone::Green,
            "amber" => CardTone::Amber,
            "red" => CardTone::Red,
            "plain" => CardTone::Plain,
            _ => CardTone::Muted,
        }
    }
}

impl Serialize for CardTone {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Said {
    #[serde(deserialize_with = "NullDefault::read")]
    pub words: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tone: CardTone,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tip: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CardPill {
    #[serde(deserialize_with = "NullDefault::read")]
    pub words: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tone: CardTone,
    pub url: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tip: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub busy: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub folded: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MorePill {
    #[serde(deserialize_with = "NullDefault::read")]
    pub words: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub less: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tip: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub less_tip: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tone: CardTone,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Approve {
    #[serde(deserialize_with = "NullDefault::read")]
    pub words: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tip: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub head: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CardGo {
    #[serde(rename = "do", deserialize_with = "NullDefault::read")]
    pub does: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub words: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tip: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub off: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub asks: bool,
    #[serde(rename = "askFor", deserialize_with = "NullDefault::read")]
    pub ask_for: AskFor,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CardPress {
    #[serde(rename = "do", deserialize_with = "NullDefault::read")]
    pub does: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub words: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tip: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct QueuedLine {
    #[serde(deserialize_with = "NullDefault::read")]
    pub words: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub spin: bool,
    pub held: Option<Held>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Held {
    #[serde(deserialize_with = "NullDefault::read")]
    pub prompt: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub copy: Said,
    #[serde(deserialize_with = "NullDefault::read")]
    pub mine: Said,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CardRun {
    #[serde(deserialize_with = "NullDefault::read")]
    pub meta: Vec<Said>,
    #[serde(flatten)]
    pub run: Run,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StageAt {
    Review,
    Verdict,
    Merge,
    #[default]
    #[serde(other)]
    Queued,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewStage {
    #[serde(deserialize_with = "NullDefault::read")]
    pub at: StageAt,
    #[serde(deserialize_with = "NullDefault::read")]
    pub verdict: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tone: CardTone,
    #[serde(deserialize_with = "NullDefault::read")]
    pub live: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub done: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewCard {
    #[serde(deserialize_with = "NullDefault::read")]
    pub pills: Vec<CardPill>,
    pub more: Option<MorePill>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub notes: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub line: Vec<Said>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub session: Vec<Said>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub gone: String,
    pub approve: Option<Approve>,
    pub run: Option<CardRun>,
    pub did: Option<DidPanel>,
    pub go: Option<CardGo>,
    pub resume: Option<CardGo>,
    pub queued: Option<QueuedLine>,
    pub quiet: Option<CardPress>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub stops: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub stamp: String,
    #[serde(rename = "autoReview")]
    pub auto_review: Option<AutoReviewLine>,
    #[serde(rename = "mergeAfter")]
    pub merge_after: Option<BlockedLine>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub stage: ReviewStage,
    #[serde(
        default,
        rename = "slackThreads",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub slack_threads: Vec<SlackThread>,
}

impl ReviewCard {
    pub fn pill_line(&self, all: bool) -> Vec<PillItem<'_>> {
        let last_folded = self.pills.iter().rposition(|pill| pill.folded);
        let mut line = Vec::new();
        for (at, pill) in self.pills.iter().enumerate() {
            if all || !pill.folded {
                line.push(PillItem::Pill(pill));
            }
            if last_folded == Some(at) {
                line.extend(self.more.as_ref().map(PillItem::More));
            }
        }
        line
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum PillItem<'a> {
    Pill(&'a CardPill),
    More(&'a MorePill),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PassState {
    #[serde(deserialize_with = "NullDefault::read")]
    pub state: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub since: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewRow {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub repo: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub number: prw_types::PrNumber,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub url: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub author: String,
    #[serde(rename = "authorName", deserialize_with = "NullDefault::read")]
    pub author_name: String,
    pub lines: Option<u32>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub mark: RowKind,
    #[serde(deserialize_with = "NullDefault::read")]
    pub words: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tone: RunTone,
    pub at: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub old: bool,
    #[serde(rename = "lastRead")]
    pub last_read: Option<LastRead>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub checks: Checks,
    pub pass: Option<PassState>,
    pub tag: Option<Said>,
    #[serde(rename = "needsYou", skip_serializing_if = "Option::is_none")]
    pub needs_you: Option<bool>,
    pub card: Option<ReviewCard>,
}

impl ReviewRow {
    pub fn age(&self, now: i64) -> Option<String> {
        let at = self.at.as_deref().and_then(clock::parse)?;
        Some(clock::span((now - at).max(0)))
    }

    pub fn size(&self) -> Option<String> {
        self.lines.map(|lines| format!("{lines} lines"))
    }

    pub fn by(&self) -> Option<&str> {
        [self.author_name.as_str(), self.author.as_str()]
            .into_iter()
            .find(|name| !name.is_empty())
    }

    pub fn label(&self) -> String {
        format!("{}, #{}, {}", self.title, self.number, self.words)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewBand {
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub count: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub needs: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub said: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub empty: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub folded: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub rows: Vec<ReviewRow>,
}

impl ReviewBand {
    pub fn count_words(&self) -> String {
        match self.count {
            0 => String::new(),
            count => count.to_string(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bands {
    #[serde(deserialize_with = "NullDefault::read")]
    pub bands: Vec<ReviewBand>,
    pub loading: Option<String>,
    pub none: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reviews {
    #[serde(deserialize_with = "NullDefault::read")]
    pub band: Bands,
    pub cover: Option<Cover>,
}

impl Reviews {
    pub fn count(&self) -> usize {
        self.band.bands.iter().map(|band| band.count).sum()
    }

    pub fn row_of(&self, key: &str) -> Option<&ReviewRow> {
        let mut rows = self.band.bands.iter().flat_map(|band| &band.rows);
        rows.find(|row| row.key == key)
    }

    pub fn card_of(&self, key: &str) -> Option<&ReviewCard> {
        self.row_of(key)?.card.as_ref()
    }
}

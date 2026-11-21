// The wire types of `GET /api/my-prs`: the My PRs band and its optional offline cover, parsed straight from `prw serve`.
// Kept in `prw-window`, never in `prw-ui`, so the shared toolkit knows nothing of PR Watch's state.
use prw_ui::theme::Tone;
use prw_ui::widgets::Mark;
use serde::{Deserialize, Deserializer};

/// Deserialises `null` as the type's default, so an unset JSON key never fails to parse.
fn null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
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

/// One PR of yours in the band.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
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
        let mut parts = Vec::with_capacity(4);
        if !self.repo.is_empty() {
            parts.push(self.repo.clone());
        }
        if let Some(lines) = self.lines {
            parts.push(format!("{lines} lines"));
        }
        if self.draft {
            parts.push("draft".to_string());
        }
        if let Some(age) = self.age.as_deref().filter(|a| !a.is_empty()) {
            parts.push(age.to_string());
        }
        parts.join(" · ")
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

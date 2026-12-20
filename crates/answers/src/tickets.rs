use std::borrow::Cow;
use std::collections::BTreeMap;

use prw_types::StateVersion;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::mineparts::{BlockedLine, Watch};
use crate::myprs::PlanCriterion;
use crate::wire::NullDefault;

#[derive(Debug, thiserror::Error)]
pub enum TicketsError {
    #[error("{0}")]
    Unreadable(#[from] serde_json::Error),
    #[error("{0}")]
    Failed(String),
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct TicketsAnswerWire {
    ok: Option<bool>,
    #[serde(deserialize_with = "NullDefault::read")]
    message: String,
    #[serde(flatten)]
    tickets: Tickets,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TicketsRead {
    Kept,
    Opened,
    Now,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TicketFlow {
    #[serde(deserialize_with = "NullDefault::read")]
    pub plan: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub build: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub full: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ReadFlags {
    #[serde(deserialize_with = "NullDefault::read")]
    pub kept: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub stale: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub refused: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TicketPoints {
    #[serde(deserialize_with = "NullDefault::read")]
    pub points: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Tickets {
    #[serde(deserialize_with = "NullDefault::read")]
    pub login: bool,
    #[serde(flatten)]
    pub read: ReadFlags,
    #[serde(deserialize_with = "NullDefault::read")]
    pub last_read: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub note: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub count: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub waiting: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub checking: bool,
    #[serde(flatten)]
    pub show_points: TicketPoints,
    #[serde(deserialize_with = "NullDefault::read")]
    pub flow: TicketFlow,
    #[serde(deserialize_with = "NullDefault::read")]
    pub groups: Vec<TicketGroup>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub versions: BTreeMap<String, StateVersion>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub start_full: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub questions: Vec<OtherQuestion>,
}

impl Tickets {
    pub fn parse(body: &str) -> Result<Tickets, TicketsError> {
        let answer: TicketsAnswerWire = serde_json::from_str(body)?;
        if answer.ok == Some(false) {
            let why = match answer.message.as_str() {
                "" => "the tickets could not be read",
                why => why,
            };
            return Err(TicketsError::Failed(why.into()));
        }
        let mut tickets = answer.tickets;
        if !tickets.login {
            tickets.groups.clear();
            tickets.waiting = 0;
        }
        Ok(tickets)
    }

    pub fn lines(&self) -> Vec<TicketLine> {
        self.listed()
            .into_iter()
            .map(|row| TicketLine {
                key: row.key.clone(),
                title: row.title.clone(),
                url: row.url.clone(),
            })
            .collect()
    }

    pub fn keys(&self) -> Vec<&str> {
        self.listed()
            .into_iter()
            .map(|row| row.key.as_str())
            .collect()
    }

    fn listed(&self) -> Vec<&TicketRow> {
        let mut rows = Vec::new();
        for row in self.groups.iter().flat_map(TicketGroup::all_rows) {
            row.collect(&mut rows);
        }
        rows
    }

    pub fn row(&self, key: &str) -> Option<&TicketRow> {
        self.groups
            .iter()
            .flat_map(TicketGroup::all_rows)
            .find_map(|row| row.find(key))
    }

    pub fn row_mut(&mut self, key: &str) -> Option<&mut TicketRow> {
        self.groups
            .iter_mut()
            .flat_map(TicketGroup::all_rows_mut)
            .find_map(|row| row.find_mut(key))
    }

    pub fn place_of(&self, key: &str) -> Option<TicketPlace<'_>> {
        self.groups
            .iter()
            .find_map(|group| group.find_place(None, key))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TicketGroup {
    #[serde(deserialize_with = "NullDefault::read")]
    pub id: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub count: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub note: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub fold: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub open: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub rows: Vec<TicketRow>,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub sprints: Vec<TicketGroup>,
}

impl TicketGroup {
    pub fn all_rows(&self) -> impl Iterator<Item = &TicketRow> {
        self.rows
            .iter()
            .chain(self.sprints.iter().flat_map(|sprint| &sprint.rows))
    }

    pub fn all_rows_mut(&mut self) -> impl Iterator<Item = &mut TicketRow> {
        self.rows
            .iter_mut()
            .chain(self.sprints.iter_mut().flat_map(|sprint| &mut sprint.rows))
    }

    fn find_place<'a>(&'a self, fold: Option<&'a str>, key: &str) -> Option<TicketPlace<'a>> {
        self.rows
            .iter()
            .find_map(|row| {
                let story = (row.key != key).then_some(row.key.as_str());
                (row.key == key || row.subtasks.iter().any(|sub| sub.key == key)).then_some(
                    TicketPlace {
                        fold,
                        group: &self.id,
                        story,
                    },
                )
            })
            .or_else(|| {
                self.sprints
                    .iter()
                    .find_map(|sprint| sprint.find_place(Some(&self.id), key))
            })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TicketRow {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub url: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub status: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tone: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub points: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub priority: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub quiet: Quiet,
    #[serde(deserialize_with = "NullDefault::read")]
    pub ptone: String,
    pub now: Option<OwnerLine>,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub prs: Vec<OwnerLine>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stage: Option<TicketNote>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blocked: Option<BlockedLine>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment: Option<TicketNote>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub later: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub theirs: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub work: Option<Work>,
    pub card: Option<TicketCard>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub stop: bool,
    #[serde(rename = "stopAsk", skip_serializing_if = "Option::is_none")]
    pub stop_ask: Option<StopAsk>,
    pub button: Option<RowButton>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub menu: Vec<RowButton>,
    pub jira: Option<JiraLine>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub map: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<Side>,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub subtasks: Vec<TicketRow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steps: Option<StepsView>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl TicketRow {
    fn first_word(words: &str) -> &str {
        words.split(' ').next().unwrap_or_default()
    }

    pub fn is_story(&self) -> bool {
        !self.subtasks.is_empty()
    }

    pub fn holds(&self, key: &str) -> bool {
        self.key == key || self.subtasks.iter().any(|subtask| subtask.holds(key))
    }

    pub fn opens(&self) -> bool {
        self.is_story() || self.work.is_some() || !self.prs.is_empty()
    }

    pub fn priority_mark(&self) -> &str {
        Self::first_word(&self.priority)
    }

    pub fn points_number(&self) -> &str {
        Self::first_word(&self.points)
    }

    pub fn points_tip(&self) -> String {
        match self.points_number() {
            "1" => "1 story point".into(),
            number => format!("{number} story points"),
        }
    }

    pub fn has_card(&self) -> bool {
        self.work.is_some() || self.card.is_some() || (self.stop && self.stop_ask.is_some())
    }

    pub fn owner(&self) -> Option<Cow<'_, OwnerLine>> {
        match &self.jira {
            Some(line) if line.ask.is_some() || line.stuck => Some(Cow::Owned(OwnerLine {
                kind: String::new(),
                tone: "you".into(),
                label: "You:".into(),
                text: line.text.clone(),
                href: String::new(),
            })),
            _ => self.now.as_ref().map(Cow::Borrowed),
        }
    }

    pub fn version_in(&self, versions: &BTreeMap<String, StateVersion>) -> StateVersion {
        versions.get(&self.key).copied().unwrap_or_default()
    }

    fn find(&self, key: &str) -> Option<&TicketRow> {
        if self.key == key {
            return Some(self);
        }
        self.subtasks.iter().find_map(|sub| sub.find(key))
    }

    fn find_mut(&mut self, key: &str) -> Option<&mut TicketRow> {
        if self.key == key {
            return Some(self);
        }
        self.subtasks.iter_mut().find_map(|sub| sub.find_mut(key))
    }

    fn collect<'a>(&'a self, rows: &mut Vec<&'a TicketRow>) {
        if !self.key.is_empty() && rows.iter().all(|seen| seen.key != self.key) {
            rows.push(self);
        }
        for subtask in &self.subtasks {
            subtask.collect(rows);
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StepsView {
    #[serde(deserialize_with = "NullDefault::read")]
    pub list: Vec<StepView>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub mixed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pr: Option<StepsPr>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub done: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StepView {
    #[serde(deserialize_with = "NullDefault::read")]
    pub by: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub words: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub state: TicketStepState,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TicketStepState {
    Done,
    Working,
    Ticked,
    Open,
    #[default]
    #[serde(other)]
    Other,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StepsPr {
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub url: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quiet {
    #[serde(deserialize_with = "NullDefault::read")]
    pub status: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub priority: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Side {
    #[serde(rename = "type", deserialize_with = "NullDefault::read")]
    pub kind: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub sprint: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub points: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub assignee: String,
    pub parent: Option<Parent>,
    pub doc: Value,
    #[serde(deserialize_with = "NullDefault::read")]
    pub decisions: Vec<Decision>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Parent {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub url: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Decision {
    #[serde(deserialize_with = "NullDefault::read")]
    pub id: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub at: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub says: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub link: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RowButton {
    #[serde(deserialize_with = "NullDefault::read")]
    pub label: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub act: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session: Option<Watch>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct JiraLine {
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub hover: String,
    pub ask: Option<MoveAsk>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub failed: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub waits: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub href: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub stuck: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MoveAsk {
    #[serde(deserialize_with = "NullDefault::read")]
    pub point: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub note: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub carry: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Work {
    #[serde(deserialize_with = "NullDefault::read")]
    pub parts: Vec<WorkPart>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorkPart {
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub state: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StopAsk {
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub sub: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SessionChip {
    #[serde(deserialize_with = "NullDefault::read")]
    pub id: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub cli: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub cli_name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub cli_why: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub continued_from: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub state: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TicketCard {
    #[serde(deserialize_with = "NullDefault::read")]
    pub say: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub owner: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tone: String,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "String::is_empty"
    )]
    pub href: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub criteria: Vec<PlanCriterion>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub empty: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub prs: CardPrs,
    pub term: Option<Watch>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub sessions: Vec<SessionChip>,
    #[serde(rename = "bothProviders", deserialize_with = "NullDefault::read")]
    pub both_providers: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub questions: Vec<CardQuestion>,
    pub dialog: Option<CardDialog>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CardPrs {
    #[serde(deserialize_with = "NullDefault::read")]
    pub full: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OwnerLine {
    #[serde(deserialize_with = "NullDefault::read")]
    pub kind: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tone: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub label: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub href: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TicketNote {
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub reminded: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub yours: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub parked: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub href: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TicketLine {
    pub key: String,
    pub title: String,
    pub url: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TicketPlace<'a> {
    pub fold: Option<&'a str>,
    pub group: &'a str,
    pub story: Option<&'a str>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CardQuestion {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    pub answer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply: Option<String>,
    #[serde(deserialize_with = "StateVersion::deserialize_opt")]
    pub version: Option<StateVersion>,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub drafts: Vec<DraftRef>,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub round: Vec<RoundQuestion>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DraftRef {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RoundQuestion {
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub recommended: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub said: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CardDialog {
    #[serde(deserialize_with = "NullDefault::read")]
    pub id: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub n: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub of: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub choices: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub multi: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OtherQuestion {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub id: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub kind: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub role: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub at: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub blocks: String,
    pub answer: Option<OtherAnswer>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OtherAnswer {
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub link: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub at: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

pub use crate::ticketpress::*;
pub use TicketNote as Note;
pub use TicketPlace as Place;
pub use TicketStepState as StepState;

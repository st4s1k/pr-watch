use crate::blockedline::BlockedLine;
use crate::myprs::{null_default, PlanCriterion};
use crate::sessions::Watch;
use serde::Deserialize;
use std::borrow::Cow;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TicketsRead {
    Kept,
    Opened,
    Now,
}

#[derive(Debug, thiserror::Error)]
pub enum TicketsError {
    #[error("{0}")]
    Unreadable(#[from] serde_json::Error),
    #[error("{0}")]
    Failed(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ReadFlags {
    #[serde(deserialize_with = "null_default")]
    pub kept: bool,
    #[serde(deserialize_with = "null_default")]
    pub stale: bool,
    #[serde(deserialize_with = "null_default")]
    pub refused: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Tickets {
    #[serde(deserialize_with = "null_default")]
    pub login: bool,
    #[serde(flatten)]
    pub read: ReadFlags,
    #[serde(deserialize_with = "null_default")]
    pub last_read: String,
    #[serde(deserialize_with = "null_default")]
    pub note: String,
    #[serde(deserialize_with = "null_default")]
    pub count: usize,
    #[serde(deserialize_with = "null_default")]
    pub waiting: usize,
    #[serde(deserialize_with = "null_default")]
    pub checking: bool,
    #[serde(deserialize_with = "null_default")]
    pub groups: Vec<TicketGroup>,
    #[serde(deserialize_with = "null_default")]
    pub versions: BTreeMap<String, String>,
    #[serde(deserialize_with = "null_default")]
    pub start_full: bool,
    #[serde(deserialize_with = "null_default")]
    pub questions: Vec<OtherQuestion>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct TicketGroup {
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub count: String,
    #[serde(deserialize_with = "null_default")]
    pub note: String,
    #[serde(deserialize_with = "null_default")]
    pub fold: bool,
    #[serde(deserialize_with = "null_default")]
    pub open: bool,
    #[serde(deserialize_with = "null_default")]
    pub rows: Vec<TicketRow>,
    #[serde(deserialize_with = "null_default")]
    pub sprints: Vec<TicketGroup>,
}

impl TicketGroup {
    pub fn all_rows(&self) -> impl Iterator<Item = &TicketRow> {
        self.rows
            .iter()
            .chain(self.sprints.iter().flat_map(|sprint| &sprint.rows))
    }

    fn all_rows_mut(&mut self) -> impl Iterator<Item = &mut TicketRow> {
        self.rows
            .iter_mut()
            .chain(self.sprints.iter_mut().flat_map(|sprint| &mut sprint.rows))
    }

    fn find_place<'a>(&'a self, fold: Option<&'a str>, key: &str) -> Option<Place<'a>> {
        self.rows
            .iter()
            .find_map(|row| {
                let story = (row.key != key).then_some(row.key.as_str());
                (row.key == key || row.subtasks.iter().any(|sub| sub.key == key)).then_some(Place {
                    fold,
                    group: &self.id,
                    story,
                })
            })
            .or_else(|| {
                self.sprints
                    .iter()
                    .find_map(|sprint| sprint.find_place(Some(&self.id), key))
            })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct TicketRow {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub url: String,
    #[serde(deserialize_with = "null_default")]
    pub status: String,
    #[serde(deserialize_with = "null_default")]
    pub tone: String,
    #[serde(deserialize_with = "null_default")]
    pub points: String,
    #[serde(deserialize_with = "null_default")]
    pub priority: String,
    #[serde(deserialize_with = "null_default")]
    pub quiet: Quiet,
    #[serde(deserialize_with = "null_default")]
    pub ptone: String,
    pub now: Option<OwnerLine>,
    #[serde(deserialize_with = "null_default")]
    pub prs: Vec<OwnerLine>,
    pub stage: Option<Note>,
    pub blocked: Option<BlockedLine>,
    pub comment: Option<Note>,
    #[serde(deserialize_with = "null_default")]
    pub later: String,
    #[serde(deserialize_with = "null_default")]
    pub theirs: bool,
    pub work: Option<Work>,
    pub card: Option<TicketCard>,
    #[serde(deserialize_with = "null_default")]
    pub stop: bool,
    #[serde(rename = "stopAsk")]
    pub stop_ask: Option<StopAsk>,
    pub button: Option<RowButton>,
    #[serde(deserialize_with = "null_default")]
    pub menu: Vec<RowButton>,
    pub jira: Option<JiraLine>,
    #[serde(deserialize_with = "null_default")]
    pub map: bool,
    pub side: Option<Side>,
    #[serde(deserialize_with = "null_default")]
    pub subtasks: Vec<TicketRow>,
    pub steps: Option<StepsView>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct StepsView {
    #[serde(deserialize_with = "null_default")]
    pub list: Vec<StepView>,
    #[serde(deserialize_with = "null_default")]
    pub mixed: bool,
    pub pr: Option<StepsPr>,
    #[serde(deserialize_with = "null_default")]
    pub done: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct StepView {
    #[serde(deserialize_with = "null_default")]
    pub by: String,
    #[serde(deserialize_with = "null_default")]
    pub words: String,
    #[serde(deserialize_with = "null_default")]
    pub state: StepState,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StepState {
    Done,
    Working,
    Ticked,
    Open,
    #[default]
    #[serde(other)]
    Other,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct StepsPr {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    #[serde(deserialize_with = "null_default")]
    pub url: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Quiet {
    #[serde(deserialize_with = "null_default")]
    pub status: bool,
    #[serde(deserialize_with = "null_default")]
    pub priority: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Side {
    #[serde(rename = "type", deserialize_with = "null_default")]
    pub kind: String,
    #[serde(deserialize_with = "null_default")]
    pub sprint: String,
    #[serde(deserialize_with = "null_default")]
    pub points: String,
    #[serde(deserialize_with = "null_default")]
    pub assignee: String,
    pub parent: Option<Parent>,
    pub doc: serde_json::Value,
    #[serde(deserialize_with = "null_default")]
    pub decisions: Vec<Decision>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Parent {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub url: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Decision {
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub at: String,
    #[serde(deserialize_with = "null_default")]
    pub says: String,
    #[serde(deserialize_with = "null_default")]
    pub link: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct RowButton {
    #[serde(deserialize_with = "null_default")]
    pub label: String,
    #[serde(deserialize_with = "null_default")]
    pub act: String,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    pub session: Option<Watch>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct JiraLine {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    #[serde(deserialize_with = "null_default")]
    pub hover: String,
    pub ask: Option<MoveAsk>,
    #[serde(deserialize_with = "null_default")]
    pub failed: bool,
    #[serde(deserialize_with = "null_default")]
    pub waits: bool,
    #[serde(deserialize_with = "null_default")]
    pub href: String,
    #[serde(deserialize_with = "null_default")]
    pub stuck: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct MoveAsk {
    #[serde(deserialize_with = "null_default")]
    pub point: String,
    #[serde(deserialize_with = "null_default")]
    pub note: bool,
    #[serde(deserialize_with = "null_default")]
    pub carry: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Work {
    #[serde(deserialize_with = "null_default")]
    pub parts: Vec<WorkPart>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct WorkPart {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub state: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct StopAsk {
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub sub: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SessionChip {
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub cli: String,
    #[serde(deserialize_with = "null_default")]
    pub cli_name: String,
    #[serde(deserialize_with = "null_default")]
    pub cli_why: String,
    #[serde(deserialize_with = "null_default")]
    pub continued_from: String,
    #[serde(deserialize_with = "null_default")]
    pub state: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct TicketCard {
    #[serde(deserialize_with = "null_default")]
    pub say: String,
    #[serde(deserialize_with = "null_default")]
    pub owner: String,
    #[serde(deserialize_with = "null_default")]
    pub tone: String,
    #[serde(deserialize_with = "null_default")]
    pub href: String,
    #[serde(deserialize_with = "null_default")]
    pub criteria: Vec<PlanCriterion>,
    #[serde(deserialize_with = "null_default")]
    pub empty: String,
    #[serde(deserialize_with = "null_default")]
    pub prs: CardPrs,
    pub term: Option<Watch>,
    #[serde(deserialize_with = "null_default")]
    pub sessions: Vec<SessionChip>,
    #[serde(rename = "bothProviders", deserialize_with = "null_default")]
    pub both_providers: bool,
    #[serde(deserialize_with = "null_default")]
    pub questions: Vec<CardQuestion>,
    pub dialog: Option<CardDialog>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CardPrs {
    #[serde(deserialize_with = "null_default")]
    pub full: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct OwnerLine {
    #[serde(deserialize_with = "null_default")]
    pub kind: String,
    #[serde(deserialize_with = "null_default")]
    pub tone: String,
    #[serde(deserialize_with = "null_default")]
    pub label: String,
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    #[serde(deserialize_with = "null_default")]
    pub href: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Note {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    #[serde(deserialize_with = "null_default")]
    pub reminded: String,
    #[serde(deserialize_with = "null_default")]
    pub yours: bool,
    #[serde(deserialize_with = "null_default")]
    pub parked: bool,
    #[serde(deserialize_with = "null_default")]
    pub href: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TicketLine {
    pub key: String,
    pub title: String,
    pub url: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place<'a> {
    pub fold: Option<&'a str>,
    pub group: &'a str,
    pub story: Option<&'a str>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Answer {
    ok: Option<bool>,
    #[serde(deserialize_with = "null_default")]
    message: String,
    #[serde(flatten)]
    tickets: Tickets,
}

impl Tickets {
    pub fn parse(body: &str) -> Result<Tickets, TicketsError> {
        let answer: Answer = serde_json::from_str(body)?;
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

    pub fn place_of(&self, key: &str) -> Option<Place<'_>> {
        self.groups
            .iter()
            .find_map(|group| group.find_place(None, key))
    }
}

fn first_word(words: &str) -> &str {
    words.split(' ').next().unwrap_or_default()
}

impl TicketRow {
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
        first_word(&self.priority)
    }

    pub fn points_number(&self) -> &str {
        first_word(&self.points)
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

    pub fn version_in<'a>(&self, versions: &'a BTreeMap<String, String>) -> &'a str {
        versions.get(&self.key).map_or("0", String::as_str)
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CardQuestion {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    pub answer: Option<String>,
    pub reply: Option<String>,
    #[serde(deserialize_with = "null_default")]
    pub version: String,
    #[serde(deserialize_with = "null_default")]
    pub drafts: Vec<DraftRef>,
    #[serde(deserialize_with = "null_default")]
    pub round: Vec<RoundQuestion>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct DraftRef {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct RoundQuestion {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    #[serde(deserialize_with = "null_default")]
    pub recommended: String,
    #[serde(deserialize_with = "null_default")]
    pub said: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CardDialog {
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub n: usize,
    #[serde(deserialize_with = "null_default")]
    pub of: usize,
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    #[serde(deserialize_with = "null_default")]
    pub choices: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub multi: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct OtherQuestion {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub kind: String,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub role: String,
    #[serde(deserialize_with = "null_default")]
    pub at: String,
    #[serde(deserialize_with = "null_default")]
    pub blocks: String,
    pub answer: Option<OtherAnswer>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct OtherAnswer {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    #[serde(deserialize_with = "null_default")]
    pub link: String,
    #[serde(deserialize_with = "null_default")]
    pub at: String,
}

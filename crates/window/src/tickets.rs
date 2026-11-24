// The wire types of `/api/tickets`: your Jira tickets by sprint and status, as `prw` works them out (`Tab::answer`),
// parsed straight from `prw serve`. Kept in `prw-window`, never in `prw-ui`, so the shared toolkit knows nothing of PR
// Watch's state. The window draws what is here; it never sorts, counts or groups a ticket itself.
use crate::myprs::{null_default, PlanCriterion};
use crate::sessions::Watch;
use serde::Deserialize;
use std::borrow::Cow;
use std::collections::BTreeMap;

/// Which read of the tickets the window asks `prw serve` for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TicketsRead {
    /// The list `prw` kept, with no call to Jira: `GET /api/tickets`.
    Kept,
    /// The tab is open: Jira is read first when the kept list is older than a minute: `POST /api/tickets/read`.
    Opened,
    /// The refresh icon: Jira is read now: `POST /api/tickets/read` with `{"now": true}`.
    Now,
}

/// Why `/api/tickets` gave no tickets.
#[derive(Debug, thiserror::Error)]
pub enum TicketsError {
    /// The body is not the answer's JSON.
    #[error("{0}")]
    Unreadable(#[from] serde_json::Error),
    /// `prw serve` could not read its tickets: `{"ok": false, "message": ...}`.
    #[error("{0}")]
    Failed(String),
}

/// The whole `/api/tickets` answer. Signed out, it holds no group and its note says how to connect Jira.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Tickets {
    /// Whether Jira is signed in.
    #[serde(deserialize_with = "null_default")]
    pub login: bool,
    /// Whether a read of Jira was ever kept.
    #[serde(deserialize_with = "null_default")]
    pub kept: bool,
    /// The words for the kept read: "as of 14:41", or "Jira did not answer 14:46 · as of 14:41".
    #[serde(deserialize_with = "null_default")]
    pub last_read: String,
    /// A line of its own under the header: "Jira refused your login", "No open ticket of yours".
    #[serde(deserialize_with = "null_default")]
    pub note: String,
    /// The last read failed and the list shown is the one before it.
    #[serde(deserialize_with = "null_default")]
    pub stale: bool,
    /// Jira refused the login.
    #[serde(deserialize_with = "null_default")]
    pub refused: bool,
    /// How many of your tickets are not done.
    #[serde(deserialize_with = "null_default")]
    pub count: usize,
    /// How many rows wait for you: the band's count and the tab's badge.
    #[serde(deserialize_with = "null_default")]
    pub waiting: usize,
    /// A check of everything is running now.
    #[serde(deserialize_with = "null_default")]
    pub checking: bool,
    #[serde(deserialize_with = "null_default")]
    pub groups: Vec<TicketGroup>,
    /// The version of each ticket's kept step, by key: a press sends it so `prw` can tell a stale one.
    #[serde(deserialize_with = "null_default")]
    pub versions: BTreeMap<String, String>,
    /// Whether Start's dialog opens on Fully automatic: the choice of the flow's top switch.
    #[serde(deserialize_with = "null_default")]
    pub start_full: bool,
    /// What its sessions need someone else to decide, newest first.
    #[serde(deserialize_with = "null_default")]
    pub questions: Vec<OtherQuestion>,
}

/// A group as `prw` orders them: a sprint's heading or a status fold, a future sprint, Backlog.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct TicketGroup {
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    /// The count, or the sprint's dates and count ("ends Wed 14 Oct · 5").
    #[serde(deserialize_with = "null_default")]
    pub note: String,
    /// Whether the title line folds its rows. Without it the title is a heading and the rows stand under it.
    #[serde(deserialize_with = "null_default")]
    pub fold: bool,
    /// Whether the fold starts open.
    #[serde(deserialize_with = "null_default")]
    pub open: bool,
    #[serde(deserialize_with = "null_default")]
    pub rows: Vec<TicketRow>,
}

/// One ticket or story, with the subtasks under it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct TicketRow {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    /// The ticket's page in Jira.
    #[serde(deserialize_with = "null_default")]
    pub url: String,
    #[serde(deserialize_with = "null_default")]
    pub status: String,
    /// What kind of status it is: "todo", "prog", "rev", "block" or "done".
    #[serde(deserialize_with = "null_default")]
    pub tone: String,
    #[serde(deserialize_with = "null_default")]
    pub points: String,
    /// The priority with Jira's arrow: "↑ High".
    #[serde(deserialize_with = "null_default")]
    pub priority: String,
    #[serde(deserialize_with = "null_default")]
    pub ptone: String,
    /// Who the ticket waits for now.
    pub now: Option<OwnerLine>,
    /// The step the ticket is at, in grey.
    pub stage: Option<Note>,
    /// A new Jira comment by someone else.
    pub comment: Option<Note>,
    /// What a To Do ticket of a future sprint waits for.
    #[serde(deserialize_with = "null_default")]
    pub later: String,
    /// Someone else's ticket, that holds one of yours.
    #[serde(deserialize_with = "null_default")]
    pub theirs: bool,
    /// The five-step bar of the work started on it, or of the subtask a story works.
    pub work: Option<Work>,
    /// What `prw` has on the ticket: its plan. Null for a ticket it is not on.
    pub card: Option<TicketCard>,
    /// Stop is offered: a session of the ticket (or of a subtask) can be ended.
    #[serde(deserialize_with = "null_default")]
    pub stop: bool,
    /// What Stop asks before it ends the session.
    #[serde(rename = "stopAsk")]
    pub stop_ask: Option<StopAsk>,
    /// The row's one button: Start or Resume (`start`), or Give back (`unclaim`).
    pub button: Option<RowButton>,
    /// The row's ⋯ menu: Start in my session (`mine`) or Open terminal (`term`).
    #[serde(deserialize_with = "null_default")]
    pub menu: Vec<RowButton>,
    /// What the row says of its Jira move: the question it asks you, a wait, a failure or no way.
    pub jira: Option<JiraLine>,
    /// The ticket has a step kept, so its Stages map has something to show.
    #[serde(deserialize_with = "null_default")]
    pub map: bool,
    /// What Jira says of the ticket beyond its row: the facts Expand lists, its decisions and its description.
    pub side: Option<Side>,
    #[serde(deserialize_with = "null_default")]
    pub subtasks: Vec<TicketRow>,
}

/// A ticket's facts, its decisions and its description, as Expand shows them under the key and title.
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
    /// The story the ticket is a subtask of.
    pub parent: Option<Parent>,
    /// The description in Jira's own format (ADF), or null for none.
    pub doc: serde_json::Value,
    /// The standing decisions of the story, newest first.
    #[serde(deserialize_with = "null_default")]
    pub decisions: Vec<Decision>,
}

/// The story a subtask is under.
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

/// A decision of the story: when it was made, what it says and the link to where it was decided.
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

/// A button `prw` gives a row: its words, the act it presses (`start`, `unclaim`, `mine`, `term`) and what it says when
/// the pointer rests on it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct RowButton {
    #[serde(deserialize_with = "null_default")]
    pub label: String,
    #[serde(deserialize_with = "null_default")]
    pub act: String,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    /// The session Open terminal (`term`) shows: your own session on the ticket.
    pub session: Option<Watch>,
}

/// What a row says of its Jira move: a question it asks you, a wait, a failure, or that Jira has no way.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct JiraLine {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    /// What Jira offers when it has no way, else empty.
    #[serde(deserialize_with = "null_default")]
    pub hover: String,
    /// The move asked of you: Move and Not now answer it.
    pub ask: Option<MoveAsk>,
    /// A Jira call that failed.
    #[serde(deserialize_with = "null_default")]
    pub failed: bool,
    /// What a story's move waits for.
    #[serde(deserialize_with = "null_default")]
    pub waits: bool,
    /// A page the line links to: the For QA note in Jira, or main's red run.
    #[serde(deserialize_with = "null_default")]
    pub href: String,
    /// Jira has no path for the move.
    #[serde(deserialize_with = "null_default")]
    pub stuck: bool,
}

/// The move `prw` asks of you: which point of the work it is at, and whether its For QA note is still empty.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct MoveAsk {
    #[serde(deserialize_with = "null_default")]
    pub point: String,
    #[serde(deserialize_with = "null_default")]
    pub note: bool,
}

/// The five-step bar of a started ticket: the ticket worked and its parts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Work {
    /// The ticket worked: the row's own, or the subtask of a story.
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    /// Read, Plan, Build, Test and PR, in order.
    #[serde(deserialize_with = "null_default")]
    pub parts: Vec<WorkPart>,
}

/// One part of the bar: its name and how far it got.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct WorkPart {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    /// "done", "run" (at work), "you" (waits for you); any other is still to come.
    #[serde(deserialize_with = "null_default")]
    pub state: String,
}

/// The question Stop asks first: its title and the line that says what goes and what stays.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct StopAsk {
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub sub: String,
}

/// A ticket's card, as far as the window draws it: its plan.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct TicketCard {
    /// The acceptance criteria of its plan, each with its inline code pieces.
    #[serde(deserialize_with = "null_default")]
    pub criteria: Vec<PlanCriterion>,
    /// Why the plan lists no criterion: "No plan yet.", else empty.
    #[serde(deserialize_with = "null_default")]
    pub empty: String,
    /// The card's switches.
    #[serde(deserialize_with = "null_default")]
    pub prs: CardPrs,
    /// The session of PR Watch's that works on the ticket now, for Open terminal; none while no session runs.
    pub term: Option<Watch>,
    /// What its session asks you: each question under its ticket's key, a story's under its subtasks'.
    #[serde(deserialize_with = "null_default")]
    pub questions: Vec<CardQuestion>,
    /// Claude Code's own question dialog, open in the session's window.
    pub dialog: Option<CardDialog>,
}

/// The switches on a ticket's card: Fully automatic.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CardPrs {
    /// Its PRs get Auto-fix and Auto-push at their first push.
    #[serde(deserialize_with = "null_default")]
    pub full: bool,
}

/// The line under a row's title: a dot, who it waits for in its tone, then the words.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct OwnerLine {
    /// "you" waits for you, "run" is at work, "fix" needs a fix; any other is calm.
    #[serde(deserialize_with = "null_default")]
    pub tone: String,
    /// "You:", "Nothing for you now:".
    #[serde(deserialize_with = "null_default")]
    pub label: String,
    #[serde(deserialize_with = "null_default")]
    pub text: String,
}

/// A line of words and, beside it, when `prw` last reminded you of it ("reminded 17:05", else empty).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Note {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    #[serde(deserialize_with = "null_default")]
    pub reminded: String,
}

/// A ticket as the search popup lists it: its key, title and page.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TicketLine {
    pub key: String,
    pub title: String,
    pub url: String,
}

/// Where a ticket stands in the answer: the group that lists it, and its story when it is a subtask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place<'a> {
    pub group: &'a str,
    pub story: Option<&'a str>,
}

/// `ok` and `message` are only in the answer when the read failed.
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
    /// The tickets of an answer. Signed out gives no group. A failed read (`ok` false) is an error with its message,
    /// never "signed out".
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
        for row in self.groups.iter().flat_map(|group| &group.rows) {
            row.collect(&mut rows);
        }
        rows
    }

    /// The row of this key (a story's subtask too).
    pub fn row(&self, key: &str) -> Option<&TicketRow> {
        self.groups
            .iter()
            .flat_map(|group| &group.rows)
            .find_map(|row| row.find(key))
    }

    /// The row of this key (a story's subtask too), to change it before `prw` answers.
    pub fn row_mut(&mut self, key: &str) -> Option<&mut TicketRow> {
        self.groups
            .iter_mut()
            .flat_map(|group| &mut group.rows)
            .find_map(|row| row.find_mut(key))
    }

    /// Where the ticket of this key stands, the first time the answer lists it.
    pub fn place_of(&self, key: &str) -> Option<Place<'_>> {
        self.groups.iter().find_map(|group| {
            group.rows.iter().find_map(|row| {
                let story = (row.key != key).then_some(row.key.as_str());
                (row.key == key || row.subtasks.iter().any(|sub| sub.key == key)).then_some(Place {
                    group: &group.id,
                    story,
                })
            })
        })
    }
}

impl TicketRow {
    /// A story: it has subtasks under it, and a click opens them.
    pub fn is_story(&self) -> bool {
        !self.subtasks.is_empty()
    }

    /// A click opens it: a story shows its subtasks, a started ticket its steps, its plan and Stop.
    pub fn opens(&self) -> bool {
        self.is_story() || self.work.is_some()
    }

    /// A card stands under it while it is open: a started ticket's steps and plan, or the plan `prw` kept.
    pub fn has_card(&self) -> bool {
        self.work.is_some() || self.card.is_some()
    }

    /// The owner line, as the page chooses it: a Jira move asked of you (or one Jira has no path for) is "You:" with
    /// the move's words, else whom the ticket waits for now.
    pub fn owner(&self) -> Option<Cow<'_, OwnerLine>> {
        match &self.jira {
            Some(line) if line.ask.is_some() || line.stuck => Some(Cow::Owned(OwnerLine {
                tone: "you".into(),
                label: "You:".into(),
                text: line.text.clone(),
            })),
            _ => self.now.as_ref().map(Cow::Borrowed),
        }
    }

    /// The version of this ticket's kept step in `versions`, "0.0" for a ticket it has none for.
    pub fn version_in<'a>(&self, versions: &'a BTreeMap<String, String>) -> &'a str {
        versions.get(&self.key).map_or("0.0", String::as_str)
    }

    /// This row, or the subtask under it, of this key.
    fn find(&self, key: &str) -> Option<&TicketRow> {
        if self.key == key {
            return Some(self);
        }
        self.subtasks.iter().find_map(|sub| sub.find(key))
    }

    /// This row, or the subtask under it, of this key.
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

/// A question the ticket's session asks you, under the key of the ticket it asks on.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CardQuestion {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    /// Once your answer went: its line ("Your answer: ..."); none while the question waits.
    pub answer: Option<String>,
    /// The session's reply, when your answer was a question.
    pub reply: Option<String>,
    /// The words you wrote that a send did not carry, kept by `prw`.
    #[serde(deserialize_with = "null_default")]
    pub unsent: String,
    /// The version of the ticket's kept step the question was read at: a press sends it.
    #[serde(deserialize_with = "null_default")]
    pub version: String,
    /// The drafts the question names, each folded under it.
    #[serde(deserialize_with = "null_default")]
    pub drafts: Vec<DraftRef>,
    /// A round of questions, each with its recommended answer. They are answered in the session.
    #[serde(deserialize_with = "null_default")]
    pub round: Vec<RoundQuestion>,
}

/// A draft file a question names: the ticket whose folder holds it, and its name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct DraftRef {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub name: String,
}

/// One question of a round, with the answer `prw` recommends and, once answered, the words of the answer.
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

/// The dialog of Claude Code's AskUserQuestion tool, open in a ticket session's window: the question `n` of `of`, and its
/// choices, each answered by one press. One that takes several choices is answered in the window.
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

/// A question a ticket's session needs someone else to decide, as Questions for others lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct OtherQuestion {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    /// "blocks" or "built" (the ticket is built as it says).
    #[serde(deserialize_with = "null_default")]
    pub kind: String,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    /// Who decides.
    #[serde(deserialize_with = "null_default")]
    pub role: String,
    /// When it was asked, as `YYYY-MM-DDTHH:MM:SSZ`.
    #[serde(deserialize_with = "null_default")]
    pub at: String,
    /// What it blocks, empty for nothing.
    #[serde(deserialize_with = "null_default")]
    pub blocks: String,
    #[serde(deserialize_with = "null_default")]
    pub parts: QuestionParts,
    #[serde(deserialize_with = "null_default")]
    pub copies: Copies,
    /// What you sent back, once you did.
    pub answer: Option<OtherAnswer>,
}

/// The parts of a question for others, in the order they are read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct QuestionParts {
    #[serde(deserialize_with = "null_default")]
    pub why: String,
    #[serde(rename = "case", deserialize_with = "null_default")]
    pub case: String,
    #[serde(deserialize_with = "null_default")]
    pub rules: Vec<QuestionRule>,
    #[serde(deserialize_with = "null_default")]
    pub today: String,
    #[serde(deserialize_with = "null_default")]
    pub choices: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub pick: String,
    #[serde(rename = "pickWhy", deserialize_with = "null_default")]
    pub pick_why: String,
    #[serde(deserialize_with = "null_default")]
    pub checked: String,
}

/// A rule a question rests on: its name, the page it was read at and what it says.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct QuestionRule {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub link: String,
    #[serde(deserialize_with = "null_default")]
    pub says: String,
}

/// The two copies of a question: the short one for any chat and the whole one for Jira, as plain text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Copies {
    #[serde(deserialize_with = "null_default")]
    pub text: CopyText,
    #[serde(deserialize_with = "null_default")]
    pub jira: CopyText,
}

/// One copy of a question; its rich text is the page's, the window copies the plain one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CopyText {
    #[serde(deserialize_with = "null_default")]
    pub plain: String,
}

/// What you answered a question for others: the words, the link to where it was decided and when it went.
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

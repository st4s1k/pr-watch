use std::collections::HashMap;

use prw_core::claimed::story_in;
use prw_core::config::Settings;
use prw_core::jira::{Fail, Jira};
use prw_core::log;
use prw_core::state::State;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::{Registry, Who};
use prw_core::{clock, keep};
use prw_errors::Report;
use serde_json::{json, Value};

use crate::claims::Claims;
use crate::columns::Columns;
use crate::event::StepEvent;
use crate::lefthand::LeftByHand;
use crate::localwork::LocalWork;
use crate::path::{self, Transitions};
use crate::plan::Plan;
use crate::points::{self, Story};
use crate::prs::Pr;
use crate::read;
use crate::read::Read;
use crate::step::{Column, Step};
use crate::storywait::Wait;
use crate::ticket::Ticket;

pub const NONE: &str = "—";
const KIND: &str = "jira-move";
const DEFAULT: [(&str, &str, &str); 5] = [
    ("start", "In Progress", "auto"),
    ("pr", "Pending", "auto"),
    ("merge", "Closed", "auto"),
    ("story", "Ready to Test", "ask"),
    ("hand", "Pending", "auto"),
];
pub const POINTS: [&str; 5] = ["start", "pr", "merge", "story", "hand"];
const WORDS: [(&str, &str); 5] = [
    ("start", "Its session started"),
    ("pr", "Its PR opened"),
    ("merge", "Its PR merged"),
    ("story", "Its last subtask merged"),
    ("hand", "A part by hand is left"),
];
const OWN: &str = "Its PR merged";
const REOPENED: &str = "Reopened";
const STUCK: &str = "Jira has no way";
const PAST: &str = "Nothing is left to move:";

pub type Row = (Option<String>, String);

pub(crate) fn lowered(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or(String::new(), |first| {
        first.to_lowercase().chain(chars).collect()
    })
}

fn issue(key: &str) -> String {
    format!("/rest/api/3/issue/{key}")
}

fn transition<'a>(listed: &'a [Value], status: &str) -> Option<&'a Value> {
    listed
        .iter()
        .find(|one| path::plain(one["to"]["name"].as_str().unwrap_or("")) == path::plain(status))
}

pub use prw_jira::NOT_YET;

const EMPTY_NOTE: &str = "For QA is empty. Write the note, or does it need none?";

enum Qa {
    Can,
    Cannot,
    Empty(String),
}

impl Qa {
    fn read(jira: &Jira, story: &str) -> Result<Qa, Fail> {
        let page = format!("{}/browse/{story}", jira.site());
        for comment in prw_jira::Issue::of(jira, story).comments()? {
            let Some(text) = prw_jira::status_text(&comment) else {
                continue;
            };
            let lines: Vec<String> = text
                .lines()
                .map(|line| line.trim().to_lowercase())
                .filter(|line| !line.is_empty())
                .collect();
            let after = |line: &str, label: &str| {
                line.strip_prefix(label)
                    .map(|rest| rest.trim_start_matches(':').trim().to_string())
            };
            let notes: Vec<String> = lines
                .iter()
                .enumerate()
                .filter_map(|(at, line)| {
                    let said = after(line, "can qa test it").or_else(|| after(line, "for qa"))?;
                    let said = if said.is_empty() {
                        lines.get(at + 1)?.clone()
                    } else {
                        said
                    };
                    Some(said)
                })
                .collect();
            let id = comment["id"].as_str().unwrap_or("");
            let link = format!("{page}?focusedCommentId={id}");
            if notes.iter().all(|note| *note == NOT_YET.to_lowercase()) {
                return Ok(Qa::Empty(link));
            }
            return Ok(if notes.iter().any(|note| note.starts_with("no")) {
                Qa::Cannot
            } else {
                Qa::Can
            });
        }
        Ok(Qa::Empty(page))
    }
}

enum Note {
    Target(String),
    Empty(String),
}

impl Note {
    fn target(self, status: &str) -> String {
        match self {
            Note::Target(target) => target,
            Note::Empty(_) => status.to_string(),
        }
    }
}

struct Mover<'a> {
    jira: &'a Jira,
}

impl Mover<'_> {
    fn to_status(
        &self,
        slot: Slot,
        status: &str,
        why: &str,
        columns: Option<&Columns>,
    ) -> Result<String, Fail> {
        let Slot { key, point } = slot;
        let jira = self.jira;
        let ticket = jira.get(&format!("{}?fields=status,issuetype,project", issue(key)))?;
        let fields = &ticket["fields"];
        let name = fields["status"]["name"]
            .as_str()
            .unwrap_or("its status")
            .to_string();
        let category = fields["status"]["statusCategory"]["key"]
            .as_str()
            .unwrap_or("");
        if path::plain(&name) == path::plain(status) {
            return Ok(format!("Already in {status}"));
        }
        if Columns::passed(columns, &name, category, status) {
            return Ok(format!("{PAST} it is in {name}, past {status}."));
        }
        if point == "start" && category != read::TODO {
            return Ok(format!("Left in {name}: not To Do"));
        }
        self.go(slot, &name, fields, status, why)
    }

    fn go(
        &self,
        slot: Slot,
        name: &str,
        fields: &Value,
        status: &str,
        why: &str,
    ) -> Result<String, Fail> {
        let (jira, key) = (self.jira, slot.key);
        let moves = jira.get(&format!("{}/transitions", issue(key)))?;
        let offered: Vec<Value> = moves["transitions"].as_array().cloned().unwrap_or_default();
        if let Some(chosen) = transition(&offered, status) {
            self.send(key, chosen)?;
            let moved = chosen["to"]["name"].as_str().unwrap_or(status);
            log::action(&format!(
                "{key}: moved to {moved} in Jira, {}",
                lowered(why)
            ));
            return Ok(format!("Moved to {moved}"));
        }
        let (project, kind) = Self::sort(key, fields);
        let transitions = Transitions {
            jira,
            project: &project,
            kind: &kind,
        };
        if let Some(route) = transitions.shortest(name, &offered, status)? {
            return self.walk(slot, name, offered, &route, status, why);
        }
        let targets: Vec<&str> = offered
            .iter()
            .filter_map(|one| one["to"]["name"].as_str())
            .collect();
        let offers = if targets.is_empty() {
            format!("Jira offers no move from {name}.")
        } else {
            format!("Jira offers {} from {name}.", targets.join(", "))
        };
        Ok(format!("{STUCK} from {name} to {status}.\n{offers}"))
    }

    fn sort(key: &str, fields: &Value) -> (String, String) {
        let project = fields["project"]["key"].as_str().map_or_else(
            || key.rsplit_once('-').map_or("", |p| p.0).to_string(),
            String::from,
        );
        let kind = fields["issuetype"]["name"].as_str().unwrap_or("");
        (project, kind.to_string())
    }

    fn way(&self, key: &str, status: &str) -> Result<bool, Fail> {
        let jira = self.jira;
        let ticket = jira.get(&format!("{}?fields=status,issuetype,project", issue(key)))?;
        let fields = &ticket["fields"];
        let moves = jira.get(&format!("{}/transitions", issue(key)))?;
        let offered: Vec<Value> = moves["transitions"].as_array().cloned().unwrap_or_default();
        if transition(&offered, status).is_some() {
            return Ok(true);
        }
        let (project, kind) = Self::sort(key, fields);
        let transitions = Transitions {
            jira,
            project: &project,
            kind: &kind,
        };
        let name = fields["status"]["name"].as_str().unwrap_or("");
        Ok(transitions.shortest(name, &offered, status)?.is_some())
    }

    fn reopen(&self, key: &str) -> Result<String, Fail> {
        let ticket = self
            .jira
            .get(&format!("{}?fields=status,issuetype,project", issue(key)))?;
        let fields = &ticket["fields"];
        let name = fields["status"]["name"].as_str().unwrap_or("its status");
        let category = fields["status"]["statusCategory"]["key"]
            .as_str()
            .unwrap_or("");
        if path::plain(name) == path::plain(REOPENED) {
            return Ok(format!("Already in {REOPENED}"));
        }
        if category != read::DONE {
            return Ok(format!("{key} is not done in Jira: it is in {name}"));
        }
        self.go(
            Slot {
                key,
                point: "reopen",
            },
            name,
            fields,
            REOPENED,
            "you asked for it",
        )
    }

    fn send(&self, key: &str, chosen: &Value) -> Result<(), Fail> {
        prw_jira::Issue::of(self.jira, key).transition(chosen["id"].as_str().unwrap_or(""))
    }

    fn walk(
        &self,
        slot: Slot,
        from: &str,
        offers: Vec<Value>,
        route: &[String],
        status: &str,
        why: &str,
    ) -> Result<String, Fail> {
        let key = slot.key;
        let (mut at, mut offered) = (from.to_string(), Some(offers));
        for step in route {
            let listed = match offered.take() {
                Some(listed) => listed,
                None => self.jira.get(&format!("{}/transitions", issue(key)))?["transitions"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default(),
            };
            let chosen = transition(&listed, step).ok_or_else(|| Fail::Failed {
                status: None,
                line: format!("Jira no longer offers a move from {at} to {step}"),
            })?;
            self.send(key, chosen)?;
            at = chosen["to"]["name"].as_str().unwrap_or(step).to_string();
            let way = if Some(step) != route.last() {
                format!("on its way to {status}, ")
            } else {
                String::new()
            };
            log::action(&format!(
                "{key}: moved to {at} in Jira, {way}{}",
                lowered(why)
            ));
        }
        Ok(format!("Moved to {at}"))
    }
}
#[derive(Default)]
struct Standing {
    status: String,
    category: String,
}

impl Standing {
    fn of(read: &Value, key: &str) -> Self {
        let text = |row: &Value, field: &str| row[field].as_str().unwrap_or("").to_string();
        read::all(read)
            .into_iter()
            .find(|row| row["key"] == key)
            .map(|row| Self {
                status: text(row, "status"),
                category: text(row, "category"),
            })
            .unwrap_or_default()
    }
}

fn reached(columns: Option<&Columns>, at: &Standing, target: &str) -> bool {
    path::plain(&at.status) == path::plain(target)
        || Columns::passed(columns, &at.status, &at.category, target)
}

fn stuck(mut flag: Value, said: &str, from: &str) -> Value {
    flag["state"] = json!("stuck");
    flag["said"] = json!(said);
    flag["from"] = json!(from);
    flag
}

fn words(point: &str) -> &'static str {
    WORDS
        .iter()
        .find(|(name, _)| *name == point)
        .map_or("", |(_, said)| said)
}

fn source(key: &str) -> String {
    format!("{KIND}:{key}")
}

fn column_of(step: Step) -> Option<Column> {
    step.jira()
        .or((step == Step::NotYours).then_some(Column::Merged))
}

#[derive(Clone, Copy)]
struct Slot<'a> {
    key: &'a str,
    point: &'a str,
}

struct Owed {
    issue: String,
    point: &'static str,
    words: &'static str,
}

struct Round<'a> {
    read: &'a Value,
    rows: Vec<&'a Value>,
    prs: HashMap<String, Vec<Pr>>,
}

impl Round<'_> {
    fn row(&self, key: &str) -> Option<&Value> {
        self.rows.iter().copied().find(|row| row["key"] == key)
    }

    fn todo(&self, key: &str) -> bool {
        self.row(key)
            .is_some_and(|row| row["category"] == read::TODO)
    }

    fn yours(&self, key: &str) -> bool {
        self.row(key).is_some_and(|row| row["mine"] == true)
    }

    fn story_of(&self, key: &str) -> Option<&str> {
        self.row(key).and_then(story_in)
    }

    fn owed(
        &self,
        state_dir: &StateDir,
        conn: &Connection,
        key: &str,
        column: Column,
    ) -> Vec<Owed> {
        let owed = |issue: &str, point: &'static str, said: &'static str| Owed {
            issue: issue.to_string(),
            point,
            words: said,
        };
        match column {
            Column::Start if self.todo(key) => std::iter::once(key)
                .chain(self.story_of(key).filter(|story| self.todo(story)))
                .map(|issue| owed(issue, "start", words("start")))
                .collect(),
            Column::Start => Vec::new(),
            Column::PrOpened => vec![owed(key, "pr", words("pr"))],
            Column::Merged => self.merged(state_dir, conn, key),
        }
    }

    fn merged(&self, state_dir: &StateDir, conn: &Connection, key: &str) -> Vec<Owed> {
        let owed = |issue: &str, point: &'static str, said: &'static str| Owed {
            issue: issue.to_string(),
            point,
            words: said,
        };
        let ours = self.prs.get(key).map_or(&[][..], Vec::as_slice);
        let own = Claims::own_task(conn, key).is_some();
        if !points::finished(ours) {
            return if ours.is_empty() && own {
                vec![owed(key, "hand", words("hand"))]
            } else {
                Vec::new()
            };
        }
        let story = self.story_of(key);
        let mut out = Vec::new();
        let local = LocalWork::of(state_dir, key);
        let unfinished = Plan::of(state_dir, key).hand.is_some() && local.is_none();
        if own || unfinished || local.and_then(|local| local.yours()).is_some() {
            out.push(owed(key, "hand", words("hand")));
        } else if story.is_some() {
            out.push(owed(key, "merge", words("merge")));
        } else if Story::around(&self.rows, key, &self.prs).open().is_none() {
            out.push(owed(key, "story", OWN));
        }
        if let Some(story) = story
            .filter(|story| self.yours(story) && Story::of(&self.rows, story, &self.prs).ended())
        {
            out.push(owed(story, "story", words("story")));
        }
        out
    }
}

#[derive(Clone, Copy)]
struct Due<'a> {
    key: &'a str,
    step: Option<Step>,
    column: Column,
    owes: bool,
    last: bool,
}

#[derive(Clone, Copy)]
struct Move<'a> {
    slot: Slot<'a>,
    status: &'a str,
    why: &'a str,
    columns: Option<&'a Columns>,
}

enum Turn {
    Passed,
    At(String),
    Holds(Value),
    Blocked { wait_stands: bool },
    Way,
}

pub struct Moves<'a> {
    pub state_dir: &'a StateDir,
}

struct Check<'a> {
    jira: &'a Jira,
    round: &'a Round<'a>,
    wanted: &'a [(&'static str, Row)],
    full: bool,
    now: i64,
}

impl Moves<'_> {
    pub fn rows(&self) -> Vec<(&'static str, Row)> {
        let block = Settings::of(self.state_dir).setting("tickets");
        let saved = &block["jira_moves"];
        POINTS
            .iter()
            .map(|point| {
                let (_, status, how) = DEFAULT
                    .iter()
                    .find(|(name, ..)| name == point)
                    .copied()
                    .unwrap_or_default();
                let one = &saved[*point];
                let said = one["status"]
                    .as_str()
                    .map(str::trim)
                    .filter(|text| !text.is_empty())
                    .unwrap_or(status);
                let how = one["how"]
                    .as_str()
                    .filter(|how| *how == "auto" || *how == "ask")
                    .unwrap_or(how);
                let off =
                    *point == "start" && block["in_progress_at_start"] == false && one.is_null();
                let status = (said != NONE && !off).then(|| said.to_string());
                (*point, (status, how.to_string()))
            })
            .collect()
    }

    fn flag(conn: &Connection, key: &str) -> Option<Value> {
        keep::Keep::on(conn)
            .note_get(KIND, key)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
    }

    fn put(conn: &Connection, key: &str, flag: &Value) {
        let _ = keep::Keep::on(conn).note_put(KIND, key, &flag.to_string());
    }

    fn clear(&self, conn: &Connection, key: &str) {
        if Self::flag(conn, key).is_some_and(|flag| flag["error"] == true) {
            prw_errors::Record::recovered(self.state_dir, &source(key));
        }
        let _ = keep::Keep::on(conn).note_del(KIND, key);
    }

    fn forget_old(&self, conn: &Connection) {
        for (name, _) in keep::Keep::on(conn).notes(KIND).unwrap_or_default() {
            if name.contains(':') {
                prw_errors::Record::recovered(self.state_dir, &source(&name));
                let _ = keep::Keep::on(conn).note_del(KIND, &name);
            }
        }
    }

    fn due<'r>(&self, conn: &Connection, round: &'r Round) -> Vec<Due<'r>> {
        let theirs = points::foreign(round.read);
        let steps = Ticket::with_steps(conn, &round.rows);
        let finished = |key: &str| round.prs.get(key).is_some_and(|prs| points::finished(prs));
        round
            .rows
            .iter()
            .filter_map(|row| {
                let key = row["key"].as_str()?;
                let step = steps.get(key).and_then(Ticket::step);
                let owes = row["mine"] == true
                    && !theirs.contains(key)
                    && !story_in(row).is_some_and(|story| theirs.contains(story));
                match step {
                    Some(Step::Done) => {
                        let last = owes
                            && finished(key)
                            && round.story_of(key).is_some_and(|story| {
                                Self::last_of(round, &steps, key, story, &finished)
                            });
                        let by_hand = owes
                            && finished(key)
                            && LeftByHand::left(self.state_dir, key).is_some();
                        (last || by_hand).then_some(Due {
                            key,
                            step,
                            column: Column::Merged,
                            owes,
                            last,
                        })
                    }
                    Some(step) if owes => Some(Due {
                        key,
                        step: Some(step),
                        column: column_of(step)?,
                        owes,
                        last: false,
                    }),
                    Some(Step::MovingJira | Step::YourCall) => Some(Due {
                        key,
                        step,
                        column: Column::Merged,
                        owes,
                        last: false,
                    }),
                    Some(_) => None,
                    None => (owes && finished(key)).then_some(Due {
                        key,
                        step,
                        column: Column::Merged,
                        owes,
                        last: false,
                    }),
                }
            })
            .collect()
    }

    fn last_of(
        round: &Round,
        steps: &HashMap<String, Ticket>,
        key: &str,
        story: &str,
        finished: &dyn Fn(&str) -> bool,
    ) -> bool {
        round
            .rows
            .iter()
            .filter_map(|row| row["key"].as_str())
            .filter(|other| *other != key && round.story_of(other) == Some(story))
            .all(|other| match steps.get(other).and_then(Ticket::step) {
                Some(Step::Local | Step::MovingJira | Step::YourCall | Step::Over) => false,
                Some(Step::Done) => !finished(other) || other > key,
                _ => true,
            })
    }

    pub fn follow(
        &self,
        reg: &Registry,
        conn: &mut Connection,
        jira: &Jira,
        read: &Value,
        now: i64,
    ) -> Vec<String> {
        self.forget_old(conn);
        let round = Round {
            read,
            rows: read::all(read),
            prs: Pr::by_ticket_as(conn, false),
        };
        let wanted = self.rows();
        let check = Check {
            jira,
            round: &round,
            wanted: &wanted,
            full: crate::autofix::AutoFix {
                state_dir: self.state_dir,
            }
            .top(),
            now,
        };
        let due = self.due(conn, &round);
        for (name, _) in keep::Keep::on(conn).notes(KIND).unwrap_or_default() {
            if !due.iter().any(|one| one.key == name) {
                self.clear(conn, &name);
            }
        }
        let mut lines = Vec::new();
        for one in &due {
            lines.extend(self.reconcile(reg, conn, &check, one));
        }
        lines
    }

    fn reconcile(
        &self,
        reg: &Registry,
        conn: &mut Connection,
        check: &Check,
        due: &Due,
    ) -> Vec<String> {
        let Due {
            key,
            step,
            column,
            owes,
            last,
        } = *due;
        let step_id = step.map_or("", |step| step.def().id);
        let kept = Self::flag(conn, key);
        let before = kept.clone().filter(|flag| flag["column"] == column.word());
        let mut owed = if owes {
            check.round.owed(self.state_dir, conn, key, column)
        } else {
            Vec::new()
        };
        if step == Some(Step::Done) {
            owed.retain(|one| last && one.point == "story" && one.issue != key);
        }
        let mut lines = Vec::new();
        let (mut holds, mut blocked, mut keeps, mut way) = (None, false, None, false);
        let mut hand_at: Option<String> = None;
        let again = step == Some(Step::YourCall);
        for one in &owed {
            let (turn, said) = self.turn(conn, check, one, before.as_ref(), again);
            lines.extend(said);
            match turn {
                Turn::Passed => {}
                Turn::At(status) => {
                    if one.point == "hand" {
                        hand_at = Some(status);
                    }
                }
                Turn::Holds(flag) => {
                    holds = Some(flag);
                    break;
                }
                Turn::Blocked { wait_stands } => {
                    blocked = true;
                    keeps = Some(wait_stands);
                    break;
                }
                Turn::Way => {
                    way = true;
                    break;
                }
            }
        }
        let declined = before
            .as_ref()
            .map_or(json!([]), |flag| flag["declined"].clone());
        let flag = match keeps {
            Some(wait_stands) => before.filter(|flag| wait_stands || flag["state"] != "waits"),
            None => holds.filter(|_| !way),
        };
        if kept.is_some_and(|flag| flag["error"] == true)
            && !flag.as_ref().is_some_and(|flag| flag["error"] == true)
        {
            prw_errors::Record::recovered(self.state_dir, &source(key));
        }
        match flag {
            Some(mut flag) => {
                flag["column"] = json!(column.word());
                flag["step"] = json!(step_id);
                flag["declined"] = declined;
                Self::put(conn, key, &flag);
            }
            None if declined.as_array().is_some_and(|list| !list.is_empty()) => Self::put(
                conn,
                key,
                &json!({"column": column.word(), "step": step_id, "state": "declined", "declined": declined}),
            ),
            None => self.clear(conn, key),
        }
        let stuck = Self::flag(conn, key).filter(|flag| flag["state"] == "stuck");
        let settled =
            !blocked && Self::flag(conn, key).is_none_or(|flag| flag["state"] == "declined");
        let next = match (step, stuck) {
            (Some(Step::MovingJira), Some(flag)) => {
                let said = flag["said"].as_str().unwrap_or("");
                let why = said.lines().next().unwrap_or("").to_string();
                Some((StepEvent::NoWay, why))
            }
            (Some(Step::YourCall), _) if way => {
                Some((StepEvent::Way, "Jira offers a way again".to_string()))
            }
            (Some(Step::MovingJira | Step::YourCall), _) if settled => {
                Some((StepEvent::InJira, "Jira is at its status".to_string()))
            }
            _ => None,
        };
        if step == Some(Step::Done) || matches!(next, Some((StepEvent::InJira, _))) {
            lines.extend(self.left(reg, conn, check, key, hand_at));
        }
        if let Some((event, why)) = next {
            lines.extend(Self::step_on(reg, conn, key, event, &why, check.now));
        }
        lines
    }

    fn left(
        &self,
        reg: &Registry,
        conn: &mut Connection,
        check: &Check,
        key: &str,
        hand_at: Option<String>,
    ) -> Option<String> {
        let at = Standing::of(check.round.read, key);
        if at.category == read::DONE {
            LeftByHand::clear(self.state_dir, reg, conn, key, check.now);
            return None;
        }
        let left = LeftByHand {
            state_dir: self.state_dir,
            key,
            prs: check.round.prs.get(key).map_or(&[], Vec::as_slice),
        };
        left.keep(reg, conn, &hand_at.unwrap_or(at.status), check.now)
    }

    fn step_on(
        reg: &Registry,
        conn: &mut Connection,
        key: &str,
        event: StepEvent,
        why: &str,
        now: i64,
    ) -> Option<String> {
        let moved = Ticket::of(conn, key).advance((conn, reg), (event, why), Who::Check, now);
        let Ok(prw_core::door::Moved::Moved { from, to, .. }) = moved else {
            return None;
        };
        let line = format!("{key}: {from} → {to}: {why}");
        log::action(&line);
        Some(line)
    }

    fn turn(
        &self,
        conn: &mut Connection,
        check: &Check,
        one: &Owed,
        before: Option<&Value>,
        again: bool,
    ) -> (Turn, Option<String>) {
        let Check {
            jira,
            round,
            wanted,
            full,
            now,
        } = *check;
        let state_dir = self.state_dir;
        let Owed {
            issue,
            point,
            words: why,
        } = one;
        let Some((_, (Some(status), how))) = wanted.iter().find(|(name, _)| name == point) else {
            return (Turn::Passed, None);
        };
        let slot = Slot { key: issue, point };
        let mine = before.filter(|flag| flag["issue"] == issue.as_str() && flag["point"] == *point);
        let id = format!("{issue}:{point}");
        if before.is_some_and(|flag| {
            flag["declined"]
                .as_array()
                .is_some_and(|list| list.iter().any(|one| *one == id.as_str()))
        }) {
            return (Turn::Passed, None);
        }
        let at = Standing::of(round.read, issue);
        let columns = Columns::for_key(state_dir, conn, jira, round.read, issue, now);
        let passed = |target: &str| reached(columns.as_ref(), &at, target);
        if let Some(stuck) = mine.filter(|flag| {
            flag["state"] == "stuck"
                && flag["from"] == at.status.as_str()
                && !flag["target"].as_str().is_some_and(passed)
        }) {
            if again {
                let target = stuck["target"].as_str().unwrap_or("");
                if matches!((Mover { jira }).way(issue, target), Ok(true)) {
                    let line = format!("{issue}: Jira offers a way to {target} again");
                    return (Turn::Way, Some(line));
                }
            }
            return (Turn::Holds(stuck.clone()), None);
        }
        let noted = |target: &str| {
            if *point == "merge" || *point == "story" {
                let story = round.story_of(issue).unwrap_or(issue);
                match Qa::read(jira, story) {
                    Ok(Qa::Cannot) => Ok(Note::Target("Closed".to_string())),
                    Ok(Qa::Empty(link)) if *point == "story" => Ok(Note::Empty(link)),
                    Ok(_) => Ok(Note::Target(target.to_string())),
                    Err(fail) => Err(format!("{issue}: its status comment was not read: {fail}")),
                }
            } else {
                Ok(Note::Target(target.to_string()))
            }
        };
        let flag = |state: &str, target: &str, said: &str| json!({"issue": issue, "point": point, "target": target, "state": state, "said": said, "url": "", "note": false, "from": "", "error": false, "at": now});
        let waiting = if *point == "story" {
            Wait::of(state_dir, conn, round.read, issue, now)
        } else {
            None
        };
        if let Some(wait) = &waiting {
            let target = if passed(status) {
                noted(status).map(|note| note.target(status))
            } else {
                Ok(status.clone())
            };
            match target {
                Ok(target) if passed(&target) => {}
                Ok(_) => return self.waits(wait, flag("waits", status, ""), slot, mine),
                Err(line) => return (Turn::Blocked { wait_stands: true }, Some(line)),
            }
        }
        let mut empty = None;
        let status = match noted(status) {
            Ok(Note::Target(target)) => target,
            Ok(Note::Empty(link)) => {
                empty = Some(link);
                status.clone()
            }
            Err(line) => return (Turn::Blocked { wait_stands: false }, Some(line)),
        };
        if path::plain(&at.status) == path::plain(&status) {
            return (Turn::At(status), None);
        }
        if passed(&status) {
            return (Turn::Passed, None);
        }
        let same =
            mine.is_some_and(|flag| flag["state"] == "asked" && flag["target"] == status.as_str());
        if let Some(link) = empty {
            let mut asked = flag("asked", &status, EMPTY_NOTE);
            (asked["note"], asked["url"]) = (json!(true), json!(link));
            let new = !(same && mine.is_some_and(|flag| flag["note"] == true));
            return (
                Turn::Holds(asked),
                new.then(|| format!("{issue}: asks for its QA note")),
            );
        }
        if same && !full && mine.is_some_and(|flag| flag["note"] != true) {
            return (Turn::Holds(mine.cloned().unwrap_or_default()), None);
        }
        if how == "ask" && !full {
            let said = format!("{}. Move it to {status}?", lowered(why));
            return (
                Turn::Holds(flag("asked", &status, &said)),
                Some(format!("{issue}: asks to move to {status}")),
            );
        }
        let made = Move {
            slot,
            status: &status,
            why,
            columns: columns.as_ref(),
        };
        self.make(conn, check, &made, flag)
    }

    fn waits(
        &self,
        wait: &Wait,
        mut flag: Value,
        slot: Slot,
        before: Option<&Value>,
    ) -> (Turn, Option<String>) {
        let (said, url) = wait.said(flag["at"].as_i64().unwrap_or(0));
        let unread = if let Wait::Unread(fail) = wait {
            let what = format!("{}: main's run of its last merge was not read", slot.key);
            let mut error = Report::new(&source(slot.key), "error", &what);
            error.detail = Some(fail.clone());
            error.fix_hint = Some("It is tried again at the next check.".into());
            error.send(self.state_dir);
            true
        } else {
            false
        };
        let new = before.is_none_or(|one| one["said"] != said.as_str());
        let line = new.then(|| format!("{}: {}", slot.key, lowered(&said)));
        flag["said"] = json!(said);
        flag["url"] = json!(url);
        flag["error"] = json!(unread);
        (Turn::Holds(flag), line)
    }

    fn make(
        &self,
        conn: &mut Connection,
        check: &Check,
        made: &Move,
        flag: impl Fn(&str, &str, &str) -> Value,
    ) -> (Turn, Option<String>) {
        let Check { jira, round, .. } = *check;
        let Move {
            slot,
            status,
            why,
            columns,
        } = *made;
        let Slot { key, point } = slot;
        let what = format!("{key}: its move to {status} in Jira failed");
        if point == "pr" || point == "hand" {
            prw_sessions::worked::Worked::of(self.state_dir).log_live(conn, jira, key);
        }
        match (Mover { jira }).to_status(slot, status, why, columns) {
            Ok(said) if said.starts_with(STUCK) => {
                let from = Standing::of(round.read, key).status;
                (
                    Turn::Holds(stuck(flag("stuck", status, ""), &said, &from)),
                    Some(format!("{key}: {}", said.lines().next().unwrap_or(""))),
                )
            }
            Ok(said) if said.starts_with(PAST) => (Turn::Passed, None),
            Ok(said) => (
                Turn::At(status.to_string()),
                Some(format!("{key}: {}", said.lines().next().unwrap_or(""))),
            ),
            Err(fail) => {
                let mut error = Report::new(&source(key), "error", &what);
                error.detail = Some(fail.to_string());
                error.fix_hint = Some("It is tried again at the next check.".into());
                error.send(self.state_dir);
                let said = format!(
                    "Move to {status} failed: {}; tried again at the next check",
                    fail.to_string().chars().take(200).collect::<String>()
                );
                let mut failed = flag("failed", status, &said);
                failed["error"] = json!(true);
                (Turn::Holds(failed), Some(what))
            }
        }
    }

    pub fn reopen(&self, key: &str) -> Result<String, crate::Error> {
        let refused = |fail: Fail| crate::Error::Refused(fail.to_string());
        let jira = Jira::open(self.state_dir).map_err(refused)?;
        let said = (Mover { jira: &jira }).reopen(key).map_err(refused)?;
        log::action(&format!("{key}: reopen asked in chat: {}", lowered(&said)));
        Ok(said)
    }

    fn owes_one(&self, conn: &Connection, key: &str) -> bool {
        let read = Read::kept(conn);
        let round = Round {
            rows: read::all(&read),
            read: &read,
            prs: Pr::by_ticket_as(conn, false),
        };
        round.owed(self.state_dir, conn, key, Column::Merged).len() <= 1
    }

    pub fn answer(
        &self,
        reg: &Registry,
        conn: &mut Connection,
        key: &str,
        point: &str,
        yes: bool,
    ) -> (bool, String) {
        let Some(mut flag) = Self::flag(conn, key).filter(|flag| {
            (flag["state"] == "asked" || flag["state"] == "stuck") && flag["point"] == point
        }) else {
            return (false, "There is nothing to move.".into());
        };
        let text = |name: &str| flag[name].as_str().unwrap_or("").to_string();
        let (issue, target) = (text("issue"), text("target"));
        if !yes {
            let moving = matches!(
                Ticket::of(conn, key).step(),
                Some(Step::MovingJira | Step::YourCall)
            );
            if moving && self.owes_one(conn, key) {
                let moved = Ticket::of(conn, key).advance(
                    (conn, reg),
                    (StepEvent::NotNow, "you said not now"),
                    Who::You,
                    clock::now(),
                );
                if let Err(why) = moved {
                    return (false, why.to_string());
                }
                self.clear(conn, key);
                return (true, String::new());
            }
            let mut declined = flag["declined"].as_array().cloned().unwrap_or_default();
            declined.push(json!(format!("{issue}:{point}")));
            flag = json!({"column": flag["column"], "step": flag["step"], "state": "declined", "declined": declined});
            Self::put(conn, key, &flag);
            return (true, String::new());
        }
        let jira = match Jira::open(self.state_dir) {
            Ok(jira) => jira,
            Err(fail) => return (false, fail.to_string()),
        };
        let read = Read::kept(conn);
        let columns = Columns::for_key(self.state_dir, conn, &jira, &read, &issue, clock::now());
        let slot = Slot { key: &issue, point };
        match (Mover { jira: &jira }).to_status(slot, &target, "you said move", columns.as_ref()) {
            Ok(said) if said.starts_with(STUCK) => {
                let from = Standing::of(&read, &issue).status;
                Self::put(conn, key, &stuck(flag, &said, &from));
                (true, String::new())
            }
            Ok(said) => {
                let declined = flag["declined"].clone();
                if declined.as_array().is_some_and(|list| !list.is_empty()) {
                    flag = json!({"column": flag["column"], "step": flag["step"], "state": "declined", "declined": declined});
                    Self::put(conn, key, &flag);
                } else {
                    self.clear(conn, key);
                }
                (
                    true,
                    if said.starts_with(PAST) {
                        said
                    } else {
                        String::new()
                    },
                )
            }
            Err(fail) => (
                false,
                format!(
                    "Move to {target} failed: {}",
                    fail.to_string().chars().take(200).collect::<String>()
                ),
            ),
        }
    }

    pub fn line(conn: &Connection, key: &str, step: Option<Step>) -> Option<Value> {
        let flag = Self::flag(conn, key)?;
        let column = match step {
            Some(Step::Done) | None => Column::Merged,
            Some(step) => column_of(step)?,
        };
        if flag["state"] == "declined" || flag["column"] != column.word() {
            return None;
        }
        let words = flag["said"].as_str().unwrap_or("");
        let (text, hover) = words.split_once('\n').unwrap_or((words, ""));
        let asked =
            flag["state"] == "asked" || (flag["state"] == "stuck" && step == Some(Step::YourCall));
        Some(json!({"text": text, "hover": hover,
            "ask": if asked { json!({"point": flag["point"], "note": flag["note"] == true}) } else { Value::Null },
            "failed": text.starts_with("Move to"), "waits": flag["state"] == "waits",
            "href": flag["url"].as_str().filter(|url| !url.is_empty()), "stuck": text.starts_with(STUCK)}))
    }
}

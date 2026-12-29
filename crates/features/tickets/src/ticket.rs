use prw_core::cli::Cli;
use std::collections::HashMap;

use prw_core::config::Settings;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::log::{self, OrLog};
use prw_core::state::State;
use prw_core::table::{Owner, Who};
use prw_pr::reread::Found;
use prw_sessions::lane::{Direct, Lane};
use prw_sessions::lastonticket::LastOnTicket;
use prw_sessions::record::Record;
use prw_store::door::{self, Advance, Kept, Machine, Moved, Refused};
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::{AsRx, Db, SqlError};
use prw_store::story::Story;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::branches::Branches;
use crate::button::Button;
use crate::claims::Claims;
use crate::event::StepEvent;
use crate::flow::TABLE;
use crate::listing::Listing;
use crate::onbase::OnBase;
use crate::points::Story as StoryRows;
use crate::prs::{self, Pr, TicketPrs};
use crate::question::Question;
use crate::reopen::Reopen;
use crate::step::Step;
use crate::who::OnTicket;
use crate::Error;

const JIRA_SAYS: &str = ", Jira still says yours, not done";

const STOPPED_FROM: &str = "ticket-stopped-from";
pub const GATE_NOTE: &str = "ticket-gate";

pub const STALE: &str = "This ticket changed: reload";

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TicketGate {
    pub resume_to: String,
    pub limit: String,
    pub until: i64,
}

impl TicketGate {
    pub fn resume_step(&self) -> Option<Step> {
        Step::parse(&self.resume_to)
    }
}

fn works_on(one: &Record, key: &str) -> bool {
    one.key.to_string() == key && one.kind.on_ticket()
}

pub struct Ticket {
    machine: Machine<Step>,
}

impl Ticket {
    pub fn of(conn: &impl AsRx, key: &str) -> Ticket {
        Self::read(conn, key).unwrap_or_else(|_| Self::from_kept(key, None))
    }

    pub fn read(conn: &impl AsRx, key: &str) -> Result<Ticket, Failure> {
        Ok(Self::from_kept(key, Kept::read(conn, TABLE, key)?))
    }

    pub fn from_kept(key: &str, kept: Option<Kept>) -> Ticket {
        Ticket {
            machine: Machine::of(key, kept),
        }
    }

    pub fn key(&self) -> &str {
        self.machine.key()
    }

    fn kept(&self) -> Option<&Kept> {
        self.machine.row()
    }

    pub fn version(&self) -> i64 {
        self.machine.version()
    }

    pub fn with_steps(conn: &Db, rows: &[&Value]) -> HashMap<String, Ticket> {
        conn.read(|conn| {
            Ok::<_, SqlError>(
                rows.iter()
                    .filter_map(|row| row["key"].as_str())
                    .map(|key| (key.to_string(), Ticket::of(conn, key)))
                    .filter(|(_, ticket)| ticket.has_step())
                    .collect(),
            )
        })
        .unwrap_or_default()
    }

    pub fn unpark_claimed(conn: &mut Db) -> Result<usize, Failure> {
        let claimed = Refused {
            tbl: TABLE,
            event: StepEvent::Claimed.as_str(),
        };
        claimed.unpark(conn)
    }

    pub fn on_prs_card(&self) -> bool {
        self.step().is_some_and(|step| {
            !matches!(
                step,
                Step::Done | Step::Stopped | Step::NotYours | Step::Over
            )
        })
    }

    pub fn has_step(&self) -> bool {
        self.kept().is_some_and(|kept| !kept.state.is_empty())
    }

    pub fn left(&self, conn: &impl AsRx) -> Option<Step> {
        keep::Keep::on(conn)
            .note_get(STOPPED_FROM, self.key())
            .ok()
            .flatten()
            .and_then(|id| Step::parse(&id))
    }

    pub(crate) fn keep_left(&self, conn: &Db, step: Step) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(STOPPED_FROM, self.key(), step.def().id)
    }

    pub(crate) fn forget_left(&self, conn: &Db) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(STOPPED_FROM, self.key())
    }

    pub fn gate(&self, conn: &impl AsRx) -> Result<Option<TicketGate>, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(GATE_NOTE, self.key())?
            .and_then(|text| serde_json::from_str(&text).ok()))
    }

    pub fn keep_gate(&self, conn: &Db, gate: &TicketGate) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(GATE_NOTE, self.key(), &serde_json::json!(gate).to_string())
    }

    pub fn forget_gate(&self, conn: &Db) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(GATE_NOTE, self.key())
    }

    pub fn hold_for_gate(
        &self,
        conn: &mut Db,
        reg: &Registry,
        resume_to: Step,
        held: &prw_sessions::Held,
        now: i64,
    ) -> Result<(), Error> {
        let gate = TicketGate {
            resume_to: resume_to.def().id.to_string(),
            limit: held.limit.to_string(),
            until: held.until,
        };
        if self.step() == Some(Step::WaitingForGate) {
            return self.keep_gate(conn, &gate).map_err(Error::from);
        }
        let why = format!(
            "waiting for {} {}",
            held.limit,
            prw_sessions::Held::until_words(held.until, now)
        );
        self.advance(conn, reg, StepEvent::GateHold, &why, Who::App, now)?;
        self.keep_gate(conn, &gate).map_err(Error::from)
    }

    pub fn leave_gate(
        &self,
        conn: &mut Db,
        reg: &Registry,
        to: Step,
        who: Who,
        version: Option<i64>,
        now: i64,
    ) -> Result<(), Error> {
        let event = match to {
            Step::Plan => StepEvent::Plan,
            Step::PlanReady => StepEvent::NotBuilt,
            Step::Build => StepEvent::BuildIt,
            Step::Test => StepEvent::Test,
            Step::Pr => StepEvent::PrOpened,
            Step::Read
            | Step::Waits
            | Step::Finishing
            | Step::Local
            | Step::MovingJira
            | Step::YourCall
            | Step::Done
            | Step::Over
            | Step::NotYours
            | Step::Stopped
            | Step::WaitingForGate => StepEvent::GateOpen,
        };
        let why = if who == Who::You {
            "resumed by you"
        } else {
            "usage gate reopened"
        };
        let advance = self.machine.advance(event, who).pinned(version).why(why);
        self.send(conn, reg, advance, now).map(drop)
    }

    pub fn is_parked(&self) -> bool {
        self.kept().is_some_and(|kept| kept.parked)
    }

    pub fn why(&self) -> Option<&str> {
        self.kept()
            .map(|kept| kept.why.as_str())
            .filter(|why| !why.is_empty())
    }

    pub fn id(&self) -> &str {
        self.kept().map_or("", |kept| kept.state.as_str())
    }

    pub fn kept_state(&self) -> Option<&str> {
        self.kept().map(|kept| kept.state.as_str())
    }

    pub fn step_word(&self) -> Option<String> {
        self.has_step().then(|| self.id().to_string())
    }

    pub(crate) fn is_working(&self) -> bool {
        matches!(self.step(), Some(Step::Build | Step::Test))
    }

    pub fn step(&self) -> Option<Step> {
        self.machine.state()
    }

    pub fn since(&self) -> Option<i64> {
        self.kept()
            .filter(|kept| !kept.state.is_empty())
            .map(|kept| kept.since)
    }

    pub fn forget(&self, conn: &mut Db) -> Result<bool, Error> {
        door::Kept::forget(conn, TABLE, self.key()).map_err(Error::from)
    }

    pub fn sessions(&self, conn: &Db) -> Result<Vec<Record>, Error> {
        let key = self.key();
        Record::live_that(
            conn,
            |one| works_on(one, key),
            |unread| unread.may_work_on(key),
        )
        .map_err(|why| {
            if matches!(why, prw_sessions::Error::Unread(_)) {
                Error::Sessions(why)
            } else {
                Error::SessionsUnread(why)
            }
        })
    }

    pub fn has_no_session(&self, conn: &Db) -> bool {
        self.sessions(conn).is_ok_and(|live| live.is_empty())
    }

    pub fn sessions_shown(&self, conn: &Db) -> Vec<Record> {
        self.sessions(conn).unwrap_or_default()
    }

    pub fn sessions_in(live: &[Record], key: &str) -> Vec<Record> {
        live.iter()
            .filter(|one| works_on(one, key))
            .cloned()
            .collect()
    }

    pub fn starting(&self, conn: &Db) -> Option<Record> {
        self.sessions_shown(conn)
            .into_iter()
            .find(|one| one.state == "starting")
    }

    pub fn pinned(&self, sent: Option<prw_types::StateVersion>) -> Result<Option<i64>, Error> {
        let Some(sent) = sent else {
            return Ok(None);
        };
        let read = sent.get();
        if read == self.version() {
            Ok(Some(read))
        } else {
            Err(Error::Stale)
        }
    }

    pub fn pr_hold(&self, conn: &Db) -> Option<String> {
        let key = self.key();
        let prs = TicketPrs::read(conn);
        match prs.of(key).first() {
            Some(pr) => Some(format!(
                "{key} already has a PR: {} #{}",
                pr.repo, pr.number
            )),
            None => prs
                .delivered(key)
                .then(|| format!("{key} already has a merged PR")),
        }
    }

    fn send(
        &self,
        conn: &mut Db,
        reg: &Registry,
        advance: Advance<Step>,
        now: i64,
    ) -> Result<Moved, Error> {
        let (event, who) = (advance.event(), advance.who());
        let leaving = if event == StepEvent::Stop {
            match Ticket::of(conn, self.key()).step() {
                Some(Step::WaitingForGate) => self.gate(conn)?.and_then(|gate| gate.resume_step()),
                other => other,
            }
        } else {
            None
        };
        let moved = advance.send(conn, reg, now).map_err(|failure| {
            if failure.is_stale() {
                Error::Stale
            } else {
                Error::from(failure)
            }
        })?;
        if let Some(step) = leaving {
            if let Err(why) = self.keep_left(conn, step) {
                log::action(&format!(
                    "tickets: {}: step left not kept: {why}",
                    self.key()
                ));
            }
        }
        if event != StepEvent::GateHold {
            self.forget_gate(conn).or_log("forget ticket gate");
        }
        if event == StepEvent::BuildIt && matches!(who, Who::Session(_)) {
            crate::mirror::Mirror {
                key: self.key(),
                now,
            }
            .built(conn, who);
        }
        self.close_passed_question(conn, reg, who, now);
        Ok(moved)
    }

    fn close_passed_question(&self, conn: &mut Db, reg: &Registry, who: Who, now: i64) {
        let key = self.key();
        let passed = Question::of(conn, key).state() == Some(Question::Asked)
            && (matches!(who, Who::Session(_)) || Question::ticket_ended(conn, key));
        if !passed {
            return;
        }
        if let Err(why) = Question::close(reg, conn, key, Who::App, now) {
            log::action(&format!("tickets: {key}: question not closed: {why}"));
        }
    }

    pub fn takes(&self, reg: &Registry, event: StepEvent, who: Who) -> bool {
        reg.table(TABLE)
            .is_some_and(|table| table.row(self.kept_state(), event.as_str(), who).is_some())
    }

    pub fn advance(
        &self,
        conn: &mut Db,
        reg: &Registry,
        event: StepEvent,
        why: &str,
        who: Who,
        now: i64,
    ) -> Result<Moved, Error> {
        let job_kind = reg.table(TABLE).and_then(|table| {
            let to = table
                .next_from(self.kept()?.state.as_str())
                .find(|row| row.event == event.as_str())?
                .to;
            match table.state(to)?.owner {
                Owner::Session(kind) => Some(kind.word()),
                Owner::Itself
                | Owner::You
                | Owner::App
                | Owner::Github
                | Owner::Teammates
                | Owner::Nobody => None,
            }
        });
        let advance = self.machine.advance(event, who).why(why).job(job_kind);
        self.send(conn, reg, advance, now)
    }

    pub fn press(
        &self,
        conn: &mut Db,
        reg: &Registry,
        event: StepEvent,
        version: Option<prw_types::StateVersion>,
        now: i64,
    ) -> Result<(), Error> {
        let pinned = self.pinned(version)?;
        self.move_as(conn, reg, event, Who::You, pinned, now)
    }

    pub fn move_as(
        &self,
        conn: &mut Db,
        reg: &Registry,
        event: StepEvent,
        who: Who,
        version: Option<i64>,
        now: i64,
    ) -> Result<(), Error> {
        let why = if who == Who::You {
            "pressed on My tickets"
        } else {
            "Plan by itself"
        };
        let advance = self.machine.advance(event, who).pinned(version).why(why);
        self.send(conn, reg, advance, now).map(|_| ())
    }

    pub fn resume_at(
        &self,
        conn: &mut Db,
        reg: &Registry,
        step: Step,
        version: Option<i64>,
        now: i64,
    ) -> Result<(), Error> {
        let event = match step {
            Step::Plan => StepEvent::Plan,
            Step::Build => StepEvent::ChangeAsked,
            Step::Test => StepEvent::Test,
            Step::Pr => StepEvent::PrOpened,
            Step::Read
            | Step::Waits
            | Step::PlanReady
            | Step::Finishing
            | Step::Local
            | Step::MovingJira
            | Step::YourCall
            | Step::Done
            | Step::Over
            | Step::NotYours
            | Step::Stopped
            | Step::WaitingForGate => StepEvent::Resume,
        };
        self.move_as(conn, reg, event, Who::You, version, now)
    }

    pub fn wait(&self, conn: &mut Db, reg: &Registry, now: i64) -> Option<String> {
        let advance = self
            .machine
            .advance(StepEvent::Wait, Who::App)
            .why("its sibling is not done");
        self.send(conn, reg, advance, now)
            .ok()
            .map(|_| format!("{}: waits for its sibling", self.key()))
    }

    pub fn told(&self, conn: &Db, state_dir: &StateDir) -> Result<bool, Error> {
        Ok(Self::finishes(state_dir) && self.any_last_session(conn)?.is_some())
    }

    pub(crate) fn finishes(state_dir: &StateDir) -> bool {
        Settings::of(state_dir).finishes_in_jira()
    }

    pub(crate) fn on_origin(
        &self,
        state_dir: &StateDir,
        branches: Option<&dyn GitHost>,
    ) -> Result<Option<String>, Error> {
        self.named_on_origin(
            Branches {
                state_dir,
                branches,
            }
            .naming(self.key()),
        )
    }

    fn named_on_origin(&self, named: Result<Vec<String>, Error>) -> Result<Option<String>, Error> {
        let key = self.key();
        let found = named.map_err(|why| {
            Error::Refused(format!(
                "{key}: its branches on origin cannot be read: {why}"
            ))
        })?;
        Ok((!found.is_empty()).then(|| {
            format!(
                "{key}: someone is on it, a branch on origin names it ({})",
                found.join(", ")
            )
        }))
    }

    fn on_it_by_pr(&self, conn: &impl AsRx, prs: &TicketPrs) -> Option<String> {
        let round = prs.of_round(conn, self.key());
        self.by_hand(prs::shown(&round), prs)
    }

    pub fn on_it_before_plan(&self, conn: &impl AsRx) -> Option<String> {
        let prs = TicketPrs::read_in(conn);
        if Reopen::delivered(&prs, self) || Reopen::fixing(conn, self.key()) {
            return self.on_it_now(&prs);
        }
        Claims::held(conn, self.key()).or_else(|| self.on_it_by_pr(conn, &prs))
    }

    pub fn on_it_now(&self, prs: &TicketPrs) -> Option<String> {
        self.by_hand(prs::open(prs.of(self.key())), prs)
    }

    fn by_hand(&self, own: Option<&Pr>, prs: &TicketPrs) -> Option<String> {
        let key = self.key();
        match own {
            Some(pr) => Some(format!("{key}: on it by hand: {} #{}", pr.repo, pr.number)),
            None => OnTicket { prs, key }.teammate_pr(),
        }
    }

    pub fn found(
        &self,
        state_dir: &StateDir,
        conn: &Db,
        prs: &TicketPrs,
        branches: Option<&dyn GitHost>,
        own_pr_counts: bool,
    ) -> Result<Option<String>, Error> {
        self.found_by(conn, prs, own_pr_counts, || {
            Branches {
                state_dir,
                branches,
            }
            .naming(self.key())
        })
    }

    pub(crate) fn found_in(
        &self,
        conn: &Db,
        prs: &TicketPrs,
        listing: &Listing,
    ) -> Result<Option<String>, Error> {
        self.found_by(conn, prs, true, || listing.naming(self.key()))
    }

    fn found_by(
        &self,
        conn: &Db,
        prs: &TicketPrs,
        own_pr_counts: bool,
        on_origin: impl FnOnce() -> Result<Vec<String>, Error>,
    ) -> Result<Option<String>, Error> {
        let key = self.key();
        let by_pr = if own_pr_counts {
            self.on_it_by_pr(conn, prs)
        } else {
            OnTicket { prs, key }.teammate_pr()
        };
        if by_pr.is_some() {
            return Ok(by_pr);
        }
        if !prs.of(key).is_empty() || !(Button { conn, key }).no_session() {
            return Ok(None);
        }
        self.named_on_origin(on_origin())
    }

    pub fn on_it(
        &self,
        state_dir: &StateDir,
        conn: &Db,
        branches: Option<&dyn GitHost>,
    ) -> Result<Option<String>, Error> {
        match Claims::held(conn, self.key()) {
            Some(line) => Ok(Some(line)),
            None => self.found(state_dir, conn, &TicketPrs::read(conn), branches, true),
        }
    }

    pub(crate) fn last_found(&self, conn: &Db) -> Result<LastOnTicket, Error> {
        Record::last_on_ticket_since(conn, self.key(), Reopen::since(conn, self.key()))
            .map_err(Error::SessionsUnread)
    }

    pub fn last_session(&self, conn: &Db) -> Result<Option<Record>, Error> {
        self.last_found(conn)?
            .or_unread()
            .map_err(Error::SessionsUnread)
    }

    pub fn last_session_shown(&self, conn: &Db) -> Option<Record> {
        self.last_session(conn).unwrap_or_default()
    }

    pub fn any_last_session(&self, conn: &Db) -> Result<Option<Record>, Error> {
        Record::last_on_ticket(conn, self.key())
            .and_then(LastOnTicket::or_unread)
            .map_err(Error::SessionsUnread)
    }

    pub fn reread_in(&self, conn: &Db, live: &[Record]) -> Result<Found<StepEvent>, Error> {
        if let Some(one) = Self::sessions_in(live, self.key()).first() {
            return Ok(Found {
                words: format!(
                    "its {} session {} lives{JIRA_SAYS}",
                    one.kind.word(),
                    one.id
                ),
                to: None,
            });
        }
        Ok(match self.any_last_session(conn)? {
            Some(one) => Found {
                words: format!(
                    "its {} session ended and none lives{JIRA_SAYS}",
                    one.kind.word()
                ),
                to: None,
            },
            None => Found {
                words: format!("no plan or build session was ever on it{JIRA_SAYS}"),
                to: Some(StepEvent::Stop),
            },
        })
    }

    pub(crate) fn with_base_line(
        state_dir: &StateDir,
        conn: &mut Db,
        git: Option<&dyn Git>,
        key: &str,
        text: &str,
    ) -> String {
        Self::with_base_line_in(state_dir, &Direct::on(conn), git, key, text)
    }

    pub(crate) fn with_base_line_in(
        state_dir: &StateDir,
        lane: &impl Lane,
        git: Option<&dyn Git>,
        key: &str,
        text: &str,
    ) -> String {
        match OnBase::start_line_in(state_dir, lane, git, key) {
            Some(line) => format!("{text}\n{line}"),
            None => text.to_string(),
        }
    }

    fn of_its_story(&self, conn: &Db) -> Option<Ticket> {
        let own: prw_types::TicketKey = self.key().parse().ok()?;
        let story = Story::of(conn, &own).key;
        (story != own).then(|| Ticket::of(conn, story.as_str()))
    }

    pub(crate) fn hearer(&self, conn: &Db) -> Result<Option<Record>, Error> {
        if let Some(own) = self.last_session(conn)? {
            return Ok(Some(own));
        }
        self.of_its_story(conn)
            .map_or(Ok(None), |story| story.last_session(conn))
    }

    pub(crate) fn tell_cli(&self, conn: &Db) -> Cli {
        self.hearer(conn)
            .unwrap_or_default()
            .map_or(Cli::Claude, |session| session.cli)
    }

    pub(crate) fn merged_hearer(&self, conn: &Db) -> Result<Option<Hearer>, Error> {
        let since = Reopen::since(conn, self.key());
        if since.is_some() {
            if let Some(build) = self.last_build_since(conn, since)? {
                return Ok(Some(Hearer::Build(build)));
            }
            if let Some(session) = self.last_session(conn)? {
                return Ok(Some(Hearer::Plan(session)));
            }
        }
        let story = self.of_its_story(conn);
        let own_then_story = || std::iter::once(self).chain(&story);
        for ticket in own_then_story() {
            if let Some(build) = ticket.last_build_since(conn, None)? {
                return Ok(Some(Hearer::Build(build)));
            }
        }
        for ticket in own_then_story() {
            if let Some(session) = ticket.any_last_session(conn)? {
                return Ok(Some(Hearer::Plan(session)));
            }
        }
        Ok(None)
    }

    fn last_build_since(&self, conn: &Db, since: Option<i64>) -> Result<Option<Record>, Error> {
        Record::last_build_on_ticket_since(conn, self.key(), since).map_err(Error::SessionsUnread)
    }
}

pub(crate) enum Hearer {
    Build(Record),
    Plan(Record),
}

impl Hearer {
    pub(crate) fn cli(self) -> Cli {
        match self {
            Hearer::Build(session) | Hearer::Plan(session) => session.cli,
        }
    }
}

pub(crate) fn build_it_word(cli: Cli) -> String {
    format!(
        "Build it: your user said yes to the plan. Go on with the build, as the {} skill says.",
        cli.skill_name("prw-pr-implement")
    )
}

pub(crate) fn merged_word(key: &str, number: &str, story: &StoryRows, cli: Cli) -> String {
    let head = format!(
        "PR Watch: {key}'s PR #{number} merged. Finish the delivery now by the {} skill's \"After the \
         merge\"",
        cli.skill_name("prw-pr-implement")
    );
    let then = format!("then `step {key} done`.");
    let noted = format!("then `step {key} done --words <file>`, the note's file.");
    if !story.has_subtasks() {
        return format!(
            "{head}. This is the last merge of the story: write its one QA note, about your change. {noted}"
        );
    }
    if let Some(open) = story.open() {
        return format!(
            "{head}. The story's QA note is not yours, because {open} is still open: skip the QA call and `ticket-workflow jira \
             qa`, and leave For QA as it is. {then}"
        );
    }
    let lines: Vec<String> = story
        .merged()
        .iter()
        .map(|(sub, title, prs)| format!("- {sub} {title} ({})", prs.join(", ")))
        .collect();
    format!(
        "{head}. This is the last merge of the story: write its one QA note, about every merged subtask:\n{}\n{noted}",
        lines.join("\n")
    )
}

#[cfg(test)]
#[path = "tests/ticket.rs"]
mod tests;

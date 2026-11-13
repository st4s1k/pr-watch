//! The clicks that start, stop and resume a ticket's work, as methods of the ticket: Start (the repo pick, a checkout
//! of its own, the plan session), Stop, Resume, Build it's session and a word told to its session. Plan and build are
//! one conversation: Build it takes the plan session's Claude id up again as the build kind. Every click is one move
//! of the ticket's step by you, with the version the page showed, written before anything starts. Where it works is
//! work.rs's.
use std::path::PathBuf;

use prw_core::log;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::story::Story;
use prw_core::table::{Registry, Who};
use prw_sessions::end;
use prw_sessions::launch::{self, Started};
use prw_sessions::options::Job;
use prw_sessions::record::{self, Record};
use serde_json::Value;

use crate::event::StepEvent;
use crate::ticket::Ticket;
use crate::work::Work;
use crate::{branches, button, claims, ended, left, prs, read, who};

impl Ticket {
    /// The line saying a branch on origin names this ticket (someone is on it by hand); none when no branch does. A
    /// branch that cannot be looked up is no answer: an error.
    fn on_origin(&self, state_dir: &StateDir) -> Result<Option<String>, String> {
        let key = self.key();
        let found = branches::naming(state_dir, key)
            .map_err(|why| format!("{key}: its branches on origin cannot be read: {why}"))?;
        Ok((!found.is_empty()).then(|| {
            format!(
                "{key}: someone is on it, a branch on origin names it ({})",
                found.join(", ")
            )
        }))
    }

    /// What pr-watch.db shows of someone, not PR Watch, on this ticket: a PR of any state that names it (the ticket's
    /// own PRs included), else an open PR of a teammate that names it. A line names what was found.
    pub fn on_it_by_pr(&self, conn: &Connection) -> Option<String> {
        let key = self.key();
        if let Some(pr) = prs::by_ticket(conn)
            .get(key)
            .and_then(|list| prs::shown(list))
        {
            return Some(format!("{key}: on it by hand: {} #{}", pr.repo, pr.number));
        }
        who::teammate_pr(conn, key)
    }

    /// The one check of "someone is already on it" (dev/specs/ticket-states.md, decision 3), minus the claims: a PR
    /// (`on_it_by_pr`), else a branch on origin that names it. A ticket PR Watch's own session worked on has its own
    /// branch, so with a session of PR Watch's on it only a PR counts. A line names what was found; none when nobody
    /// is on it; an error when a branch cannot be looked up. With `own_pr_counts` false (a give-back) a PR of yours is
    /// no one else on the ticket: only a teammate's PR, else a branch on origin with no PR of yours and no session,
    /// counts.
    pub fn found(
        &self,
        state_dir: &StateDir,
        conn: &Connection,
        own_pr_counts: bool,
    ) -> Result<Option<String>, String> {
        let key = self.key();
        let by_pr = if own_pr_counts {
            self.on_it_by_pr(conn)
        } else {
            who::teammate_pr(conn, key)
        };
        if by_pr.is_some() {
            return Ok(by_pr);
        }
        if prs::by_ticket(conn).contains_key(key) || !button::no_session(conn, key) {
            return Ok(None);
        }
        self.on_origin(state_dir)
    }

    /// `found`, and a claim on it (or on its story) too: what every way into Starting asks first.
    pub fn on_it(&self, state_dir: &StateDir, conn: &Connection) -> Result<Option<String>, String> {
        match claims::held(conn, self.key()) {
            Some(line) => Ok(Some(line)),
            None => self.found(state_dir, conn, true),
        }
    }

    /// Start on this ticket: its repo picked, a checkout of its own, the step read, the plan session launched. A
    /// start that cannot launch leaves nothing kept. On a stopped ticket Start is Resume.
    pub fn start(
        &self,
        state_dir: &StateDir,
        reg: &Registry,
        conn: &mut Connection,
        version: &Value,
        now: i64,
    ) -> Result<String, String> {
        self.start_by(state_dir, reg, conn, version, Who::You, now)
    }

    /// Start as `who`: you, or the app when Plan by itself starts it.
    pub fn start_by(
        &self,
        state_dir: &StateDir,
        reg: &Registry,
        conn: &mut Connection,
        version: &Value,
        who: Who,
        now: i64,
    ) -> Result<String, String> {
        let key = self.key();
        let pinned = self.pinned(version)?;
        match self.step_word().as_deref() {
            None => {}
            Some("stopped") if who == Who::You => {
                return self.resume(state_dir, reg, conn, version, now)
            }
            Some(_) if who == Who::You && ended::of(state_dir, conn, key).is_some() => {
                return ended::resume(state_dir, conn, key)
            }
            Some(state) => return Err(format!("{key} is already {}", state.replace('_', " "))),
        }
        if let Some(line) = claims::held(conn, key) {
            return Err(line);
        }
        if let Some(line) = self.pr_hold(conn) {
            return Err(line); // a PR in any state: not started
        }
        if let Some(line) = who::teammate_pr(conn, key) {
            return Err(line);
        }
        let data = read::kept(conn);
        let rows = read::all(&data);
        let row = rows
            .iter()
            .find(|row| row["key"] == key)
            .ok_or_else(|| format!("{key} is not among your tickets: the check reads Jira"))?;
        if row["mine"] != true {
            return Err(format!("{key} is not yours in Jira"));
        }
        if who == Who::You && row["category"] == read::PROGRESS {
            if let Some(line) = self.on_origin(state_dir)? {
                return Err(line);
            }
        }
        let work = Work::prepare(state_dir, conn, row)?;
        self.move_as((conn, reg), (StepEvent::Read, who), pinned, now)?;
        work.keep(conn, key)?;
        left::keep_sprint(conn, row);
        match work.launch_plan(state_dir, row, false) {
            Ok(said) => {
                log::action(&format!("tickets: {key} started in {}", work.repo));
                Ok(said)
            }
            Err(why) => {
                let _ = self.forget(conn);
                Err(why)
            }
        }
    }

    /// The ticket's step is plan and no session works on it: the conversation it had goes on, or, with none, its plan
    /// session starts. Done for a subtask whose sibling ended and for a ticket you let go.
    pub fn begin_plan(
        &self,
        state_dir: &StateDir,
        conn: &mut Connection,
        row: &Value,
    ) -> Result<String, String> {
        let key = self.key();
        if !self.sessions(conn).is_empty() {
            return Ok(format!("{key}: a session works on it"));
        }
        if let Some(line) = self.on_it(state_dir, conn)? {
            return Err(line);
        }
        if let Some(session) = self.last_session(conn) {
            session.go_on(
                state_dir,
                "Go on with the plan: the ticket is yours to work on again.",
            )?;
            return Ok(format!("{key}: session {} goes on", session.id));
        }
        let work = match Work::of(conn, key) {
            Some(work) => work,
            None => {
                let work = Work::prepare(state_dir, conn, row)?;
                work.keep(conn, key)?;
                left::keep_sprint(conn, row);
                work
            }
        };
        work.launch_plan(state_dir, row, true)
    }

    /// Stop on this ticket: the step stops, its plan and build sessions end. Its branch, folder and plan stay.
    pub fn stop(
        &self,
        state_dir: &StateDir,
        reg: &Registry,
        conn: &mut Connection,
        version: &Value,
        now: i64,
    ) -> Result<String, String> {
        let pinned = self.pinned(version)?;
        self.move_as((conn, reg), (StepEvent::Stop, Who::You), pinned, now)?;
        let ended: Vec<String> = self
            .sessions(conn)
            .iter()
            .filter_map(|session| {
                end::close(conn, state_dir, session)
                    .ok()
                    .map(|()| session.id.clone())
            })
            .collect();
        Ok(format!(
            "{}: stopped, {} session(s) ended",
            self.key(),
            ended.len()
        ))
    }

    /// The session of this ticket that goes on: its build once Build it started one (the plan's record stays, ended),
    /// else its plan; the newest of the kind.
    pub fn last_session(&self, conn: &Connection) -> Option<Record> {
        record::all(conn)
            .ok()?
            .into_iter()
            .filter(|one| one.key == self.key() && one.kind.on_ticket())
            .max_by_key(|one| (one.kind == Kind::Build, one.began))
    }

    /// Resume on a stopped ticket: the step reads again, its conversation goes on (`claude --resume`, the same id).
    pub fn resume(
        &self,
        state_dir: &StateDir,
        reg: &Registry,
        conn: &mut Connection,
        version: &Value,
        now: i64,
    ) -> Result<String, String> {
        let key = self.key();
        let pinned = self.pinned(version)?;
        let session = self
            .last_session(conn)
            .ok_or_else(|| format!("{key} has no session to resume"))?;
        if let Some(line) = self.on_it(state_dir, conn)? {
            return Err(line);
        }
        self.move_as((conn, reg), (StepEvent::Resume, Who::You), pinned, now)?;
        let said = format!("{key}: resumed, session {} goes on", session.id);
        match session.go_on(state_dir, "Go on where you stopped.") {
            Ok(()) => Ok(said),
            Err(why) => {
                let _ = self.move_as((conn, reg), (StepEvent::Stop, Who::You), None, now);
                Err(why)
            }
        }
    }

    /// Build it, after the step moved to Building: the plan session's conversation goes on as the build session.
    pub fn build_session(
        &self,
        state_dir: &StateDir,
        conn: &mut Connection,
    ) -> Result<String, String> {
        let key = self.key();
        let input =
            "Build it: your user said yes to the plan. Go on with the build, as the prw:prw-pr-implement skill says.";
        let Some(session) = self.last_session(conn) else {
            return Ok(format!(
                "{key}: building; no session of PR Watch's is on it to go on"
            ));
        };
        for live in self.sessions(conn) {
            end::close(conn, state_dir, &live)?;
        }
        if session.kind == Kind::Build {
            launch::resume_with(state_dir, &session.id, input)?;
            return Ok(format!("{key}: building, session {} goes on", session.id));
        }
        // the plan's conversation goes on in a session of its own, named for what it is; the plan's record stays ended
        let job = Job {
            kind: Kind::Build,
            repo: session.repo(),
            pr: "",
            ticket: &session.key,
            folder: Some(session.folder.clone())
                .filter(|folder| !folder.is_empty())
                .map(PathBuf::from),
            input,
            short: false,
        };
        let (Started::Started(id) | Started::Has(id)) =
            launch::start_from(state_dir, &job, &session.claude)?;
        Ok(format!(
            "{key}: building, session {id} goes on from {}",
            session.id
        ))
    }

    /// Tell the ticket's session (live: the text goes in; ended: its conversation is taken up again with it). A
    /// subtask with no session of its own is worked by its story's, which hears it.
    pub fn tell(
        &self,
        state_dir: &StateDir,
        conn: &mut Connection,
        text: &str,
    ) -> Result<String, String> {
        let key = self.key();
        let session = self
            .last_session(conn)
            .or_else(|| Ticket::of(conn, &Story::of(conn, key).key).last_session(conn))
            .ok_or_else(|| format!("{key} has no session"))?;
        let text = &prw_sessions::story::added(state_dir, &session, text);
        if Ticket::of(conn, &session.key)
            .sessions(conn)
            .iter()
            .any(|one| one.id == session.id)
        {
            state_dir.send_to_session(&session.host, text)?;
        } else {
            session.go_on(state_dir, text)?;
        }
        Ok(session.id)
    }
}

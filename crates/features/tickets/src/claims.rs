//! Your claims on tickets: you are on a ticket, so PR Watch keeps off it. A claim is kept as a note (`ticket-claim`,
//! {by, at}, plus `own`: the reason, when a session handed the ticket back as your own task with `prw yield`, or said `step done` on a ticket whose plan says `By hand:`); it moves the ticket (and, for a story, its subtasks) at work to Not yours, ends their sessions, makes the
//! session's `step`, `ask` and `question` exit 3, and holds the check back from taking the ticket on again. Letting go
//! brings the tickets back to plan, in the conversation they had, or, with an open PR of yours on them, to PR open, where
//! PR Watch looks after the PR again and starts no plan. A ticket whose PRs all merged or closed is not given back: it
//! stays Not yours until Jira shows Done. An own task with an open PR of yours is given back by the check (`owndone`).

use crate::mysession;
use crate::read::Read;
use crate::Error;
use prw_core::door::Moved;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::{Registry, Who};
use prw_core::{claimed, clock, keep};
use prw_pr::engine::Ctx;
use prw_sessions::record::Record;
use serde_json::{json, Value};

use crate::event::StepEvent;
use crate::prs::{self, Pr};
use crate::read;
use crate::ticket::Ticket;

const BY: Who = Who::You;

/// A Jira key: letters, a dash, digits.
pub fn is_key(key: &str) -> bool {
    key.split_once('-').is_some_and(|(project, number)| {
        project.starts_with(|first: char| first.is_ascii_uppercase())
            && project
                .chars()
                .all(|one| one.is_ascii_uppercase() || one.is_ascii_digit())
            && !number.is_empty()
            && number.chars().all(|one| one.is_ascii_digit())
    })
}

/// Your claims on tickets: who is on one, and the moves that claim it, make it your own task and give it back.
pub struct Claims;

impl Claims {
    /// The claim that holds `key` (its own, or its story's), as a line saying whose it is; none when nobody is on it.
    pub fn held(conn: &Connection, key: &str) -> Option<String> {
        claimed::Claims(conn).held(key)
    }

    /// `key` and the subtasks of it that are yours: what a claim on it reaches.
    fn reach(conn: &Connection, key: &str) -> Vec<String> {
        let data = Read::kept(conn);
        let mut keys = vec![key.to_string()];
        keys.extend(
            read::all(&data)
                .into_iter()
                .filter(|row| row["parent"]["key"] == key && row["mine"] == true)
                .filter_map(|row| row["key"].as_str().map(String::from)),
        );
        keys
    }

    /// You are on `key` (`by`: who ran it): the first claim stays.
    pub fn claim(
        state_dir: &StateDir,
        reg: &Registry,
        conn: &mut Connection,
        key: &str,
        by: &str,
        now: i64,
    ) -> Result<String, Error> {
        Self::keep_claim(state_dir, reg, conn, key, by, None, now)
    }

    /// A session hands `key`, a subtask or a lone ticket with nothing to code, back as your own task: a claim marked with
    /// `why`. A story is refused: a claim on a story reaches its subtasks.
    pub fn own(
        state_dir: &StateDir,
        reg: &Registry,
        conn: &mut Connection,
        key: &str,
        by: &str,
        why: &str,
        now: i64,
    ) -> Result<String, Error> {
        if !is_key(key) {
            return Err(Error::NoJiraKey(key.to_string()));
        }
        if why.trim().is_empty() {
            return Err(Error::Refused(
                "yield needs the reason: prw yield <KEY> \"<why>\"".into(),
            ));
        }
        let data = Read::kept(conn);
        if read::all(&data)
            .iter()
            .any(|row| row["parent"]["key"] == key)
        {
            return Err(Error::Refused(
                "yield takes a subtask or a lone ticket".into(),
            ));
        }
        let said = Self::keep_claim(state_dir, reg, conn, key, by, Some(why), now)?;
        Ok(if said.contains("claimed already") {
            said
        } else {
            format!("{key}: your own task. PR Watch starts nothing on it; this session ends now.")
        })
    }

    /// The reason of the own task kept on `key` itself; none for a plain claim or no claim.
    pub fn own_task(conn: &Connection, key: &str) -> Option<String> {
        Self::own_of(&claimed::Claims(conn).kept(key)?)
    }

    /// The reason in one claim note; the one reader of the note's `own` field.
    fn own_of(claim: &Value) -> Option<String> {
        claim["own"].as_str().map(String::from)
    }

    /// The claims as the lines of `prw claims`: the ticket, the session that holds it, since when, live or ended, and the
    /// reason of a yielded one. `records` are PR Watch's sessions, `running` the names of sessions of yours that run.
    pub fn list(claims: &[(String, Value)], records: &[Record], running: &[String]) -> String {
        if claims.is_empty() {
            return "Nothing is claimed. PR Watch may work on every ticket of yours.\n".into();
        }
        claims
            .iter()
            .map(|(key, claim)| Self::line(key, claim, records, running))
            .collect()
    }

    fn line(key: &str, claim: &Value, records: &[Record], running: &[String]) -> String {
        let by = claim["by"].as_str().unwrap_or("a terminal");
        let named = if by == mysession::BY {
            records
                .iter()
                .filter(|one| one.kind == Kind::Mine && one.key == key)
                .max_by_key(|one| one.began)
                .map_or(by, |one| one.id.as_str())
        } else {
            by
        };
        let at = claim["at"].as_str().unwrap_or("");
        let since = clock::parse(at).map_or_else(|| at.to_string(), clock::long);
        let mut mine = records.iter().filter(|one| one.id == named).peekable();
        // only a PR Watch record proves a session once was: a name with none that runs nowhere is a tool or a terminal
        let state = if mine.clone().any(|one| one.state != "ended")
            || running.iter().any(|one| one == named)
        {
            "live"
        } else if mine.peek().is_some() {
            "ended"
        } else {
            "no session"
        };
        let mut line = format!("{key}  {named}  since {since}  {state}");
        if let Some(why) = Self::own_of(claim) {
            line.push_str(&format!("  yielded: {why}"));
        }
        line.push('\n');
        line
    }

    fn keep_claim(
        state_dir: &StateDir,
        reg: &Registry,
        conn: &mut Connection,
        key: &str,
        by: &str,
        own: Option<&str>,
        now: i64,
    ) -> Result<String, Error> {
        if !is_key(key) {
            return Err(Error::NoJiraKey(key.to_string()));
        }
        if let Some(before) = claimed::Claims(conn).kept(key) {
            return Ok(format!(
                "{key}: claimed already, by {} since {}.",
                before["by"].as_str().unwrap_or(""),
                before["at"].as_str().unwrap_or("")
            ));
        }
        let mut note = json!({"by": by, "at": clock::stamp(now)});
        if let Some(why) = own {
            note["own"] = json!(why);
        }
        keep::Keep::on(conn).note_put(claimed::NOTE, key, &note.to_string())?;
        let reached = Self::reach(conn, key);
        let rows = Read::kept(conn);
        let rows = read::all(&rows);
        let steps = Ticket::with_steps(conn, &rows);
        // only a step the table gives a way to Not yours is sent the claim: Done, over or Stopped gets no move, so the
        // door has nothing to refuse and park
        let at_work = reached
            .iter()
            .filter_map(|one| steps.get(one))
            .filter(|ticket| ticket.takes(reg, StepEvent::Claimed, BY));
        for ticket in at_work {
            let why = match own {
                Some(why) => format!("{key} is your own task: {why}"),
                None => format!("you claimed {key}"),
            };
            if let Ok(Moved::Moved { .. }) =
                ticket.advance((conn, reg), (StepEvent::Claimed, &why), BY, now)
            {
                for session in ticket.sessions(conn) {
                    let _ = prw_sessions::end::End::of(state_dir).close(conn, &session);
                }
            }
        }
        let all_prs = Pr::by_ticket(conn);
        let mut ctx = Ctx {
            conn,
            reg,
            state_dir,
            now,
            auto_fix: false,
            auto_push: false,
            auto_merge: false,
        };
        for pr in reached.iter().filter_map(|one| all_prs.get(one)).flatten() {
            if pr.open() {
                pr.leave_fixing(&mut ctx, &claimed_why(key));
            }
        }
        Ok(format!(
        "{key}: claimed. PR Watch starts nothing on it; its own session on it stops before its next step."
    ))
    }

    /// You give `key` back (`prw unclaim-ticket`).
    pub fn unclaim(
        state_dir: &StateDir,
        reg: &Registry,
        conn: &mut Connection,
        key: &str,
        now: i64,
    ) -> Result<String, Error> {
        GiveBack {
            state_dir,
            reg,
            by: BY,
            now,
        }
        .key(conn, key)
    }
}

/// What the card of a PR that a claim on `key` took out of Fixing says.
fn claimed_why(key: &str) -> String {
    format!("you claimed {key}")
}

/// What a give-back finds of yours on a ticket.
pub(crate) enum Yours<'a> {
    /// An open PR: the ticket goes to PR open.
    Open(&'a Pr),
    /// PRs that all merged or closed: nothing to give back, the ticket stays Not yours until Jira shows Done.
    Ended,
    /// No PR in any state: the ticket is planned again.
    Nothing,
}

impl<'a> Yours<'a> {
    /// What a give-back of `key` finds in `prs`, the ticket's PRs.
    pub(crate) fn of(conn: &Connection, key: &str, prs: &'a [Pr]) -> Self {
        match prs::open(prs) {
            Some(pr) => Self::Open(pr),
            None if prs.is_empty() && !Pr::delivered(conn, key) => Self::Nothing,
            None => Self::Ended,
        }
    }
}

/// The move that gives a ticket back, by you or by the check (an own task with an open PR of yours, `owndone`).
pub(crate) struct GiveBack<'a> {
    pub state_dir: &'a StateDir,
    pub reg: &'a Registry,
    pub by: Who<'a>,
    pub now: i64,
}

impl GiveBack<'_> {
    /// `key` is given back: its tickets at Not yours with no PR of yours are back in plan, their sessions going on;
    /// one with an open PR of yours goes to PR open and starts no plan; one whose PRs all ended stays. A teammate's
    /// PR or a branch on origin refuses, and so does `key` itself with every PR ended.
    pub(crate) fn key(&self, conn: &mut Connection, key: &str) -> Result<String, Error> {
        let (state_dir, reg, by, now) = (self.state_dir, self.reg, self.by, self.now);
        if !is_key(key) {
            return Err(Error::NoJiraKey(key.to_string()));
        }
        if claimed::Claims(conn).kept(key).is_none() {
            return Ok(format!("{key}: nobody claimed it."));
        }
        let data = Read::kept(conn);
        let rows = read::all(&data);
        let steps = Ticket::with_steps(conn, &rows);
        let at_not_yours = |one: &str| {
            steps
                .get(one)
                .is_some_and(|ticket| ticket.id() == "not_yours")
        };
        let all_prs = Pr::by_ticket(conn);
        let prs_of = |one: &str| all_prs.get(one).map_or(&[][..], Vec::as_slice);
        if at_not_yours(key) && matches!(Yours::of(conn, key, prs_of(key)), Yours::Ended) {
            return Err(Error::Refused(format!(
                "{key}: its PRs all merged or closed. It stays Not yours until Jira shows Done."
            )));
        }
        for one in Claims::reach(conn, key) {
            if at_not_yours(&one) {
                if let Some(line) = Ticket::of(conn, &one).found(state_dir, conn, false)? {
                    return Err(Error::Refused(line));
                }
            }
        }
        keep::Keep::on(conn).note_del(claimed::NOTE, key)?;
        let mut ctx = Ctx {
            conn,
            reg,
            state_dir,
            now,
            auto_fix: false,
            auto_push: false,
            auto_merge: false,
        };
        for one in Claims::reach(ctx.conn, key) {
            for pr in prs_of(&one).iter().filter(|pr| pr.open()) {
                pr.back_to_fixing(&mut ctx, &claimed_why(key));
            }
        }
        let mut kept_prs = Vec::new();
        for one in Claims::reach(conn, key) {
            let row = rows
                .iter()
                .find(|row| row["key"] == one.as_str() && row["mine"] == true);
            let (Some(row), Some(ticket), true) = (
                row,
                steps.get(&one),
                at_not_yours(&one) && Claims::held(conn, &one).is_none(),
            ) else {
                continue;
            };
            match Yours::of(conn, &one, prs_of(&one)) {
                Yours::Open(pr) => {
                    let why = if by == Who::Check {
                        format!("a PR of yours opened: #{}", pr.number)
                    } else {
                        format!("you gave {key} back")
                    };
                    if let Ok(Moved::Moved { .. }) =
                        ticket.advance((conn, reg), (StepEvent::PrOpened, &why), by, now)
                    {
                        kept_prs.push(format!("#{}", pr.number));
                    }
                    continue;
                }
                Yours::Ended => continue,
                Yours::Nothing => {}
            }
            let why = format!("you let {key} go");
            if let Ok(Moved::Moved { .. }) =
                ticket.advance((conn, reg), (StepEvent::BackOnIt, &why), by, now)
            {
                let _ = ticket.begin_plan(state_dir, conn, row);
            }
        }
        if !kept_prs.is_empty() {
            return Ok(format!(
                "{key}: given back. PR Watch looks after {}.",
                kept_prs.join(", ")
            ));
        }
        Ok(format!("{key}: let go. PR Watch may start on it again."))
    }
}

#[cfg(test)]
#[path = "tests/claims.rs"]
mod tests;

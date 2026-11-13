//! Your claims on tickets: you are on a ticket, so PR Watch keeps off it. A claim is kept as a note (`ticket-claim`,
//! {by, at}, plus `own`: the reason, when a session handed the ticket back as your own task with `prw own`); it moves the ticket (and, for a story, its subtasks) at work to Not yours, ends their sessions, makes the
//! session's `step`, `ask` and `question` exit 3, and holds the check back from taking the ticket on again. Letting go
//! brings the tickets back to plan, in the conversation they had, or, with an open PR of yours on them, to PR open, where
//! PR Watch looks after the PR again and starts no plan. A ticket whose PRs all merged or closed is not given back: it
//! stays Not yours until Jira shows Done. An own task with an open PR of yours is given back by the check (`owndone`).

use prw_core::door::Moved;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::{Registry, Who};
use prw_core::{claimed, clock, keep};
use prw_pr::engine::Ctx;
use prw_pr::pr::Pr as PrState;
use prw_pr::request::PullRequest;
use prw_sessions::record;
use serde_json::json;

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

/// The claim that holds `key` (its own, or its story's), as a line saying whose it is; none when nobody is on it.
pub fn held(conn: &Connection, key: &str) -> Option<String> {
    claimed::held(conn, key)
}

/// `key` and the subtasks of it that are yours: what a claim on it reaches.
fn reach(conn: &Connection, key: &str) -> Vec<String> {
    let data = read::kept(conn);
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
    (key, by): (&str, &str),
    now: i64,
) -> Result<String, String> {
    keep_claim(state_dir, reg, conn, (key, by), None, now)
}

/// A session hands `key`, a subtask or a lone ticket with nothing to code, back as your own task: a claim marked with
/// `why`. A story is refused: a claim on a story reaches its subtasks.
pub fn own(
    state_dir: &StateDir,
    reg: &Registry,
    conn: &mut Connection,
    (key, by, why): (&str, &str, &str),
    now: i64,
) -> Result<String, String> {
    if !is_key(key) {
        return Err(format!("{key} is no Jira key"));
    }
    if why.trim().is_empty() {
        return Err("own needs the reason: prw own <KEY> \"<why>\"".into());
    }
    let data = read::kept(conn);
    if read::all(&data)
        .iter()
        .any(|row| row["parent"]["key"] == key)
    {
        return Err("own takes a subtask or a lone ticket".into());
    }
    let said = keep_claim(state_dir, reg, conn, (key, by), Some(why), now)?;
    Ok(if said.contains("claimed already") {
        said
    } else {
        format!("{key}: your own task. PR Watch starts nothing on it; this session ends now.")
    })
}

/// The reason of the own task kept on `key` itself; none for a plain claim or no claim.
pub fn own_task(conn: &Connection, key: &str) -> Option<String> {
    claimed::kept(conn, key)?["own"].as_str().map(String::from)
}

fn keep_claim(
    state_dir: &StateDir,
    reg: &Registry,
    conn: &mut Connection,
    (key, by): (&str, &str),
    own: Option<&str>,
    now: i64,
) -> Result<String, String> {
    if !is_key(key) {
        return Err(format!("{key} is no Jira key"));
    }
    if let Some(before) = claimed::kept(conn, key) {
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
    keep::note_put(conn, claimed::NOTE, key, &note.to_string()).map_err(|failure| failure.line)?;
    let reached = reach(conn, key);
    let rows = read::kept(conn);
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
                let _ = prw_sessions::end::close(conn, state_dir, &session);
            }
        }
    }
    let all_prs = prs::by_ticket(conn);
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

/// What the card of a PR that a claim on `key` took out of Fixing says.
fn claimed_why(key: &str) -> String {
    format!("you claimed {key}")
}

impl Pr {
    /// A claim took this PR's ticket: a card in Fixing moves to Your call, naming `why`, and its fix session ends. A
    /// card whose fix session is gone would stay in Fixing with no owner.
    fn leave_fixing(&self, ctx: &mut Ctx, why: &str) {
        let named = self.key();
        let Ok(Some(card)) = PullRequest::read(ctx, &named) else {
            return;
        };
        if !card.is_fixing() {
            return;
        }
        let _ = card.enter(ctx, PrState::YourCall, Who::App, why);
        for session in record::live(ctx.conn).unwrap_or_default() {
            if session.pr == named && session.kind == Kind::Fix {
                let _ = prw_sessions::end::close(ctx.conn, ctx.state_dir, &session);
            }
        }
    }

    /// The claim `why` on this PR's ticket is given back: a card it took out of Fixing goes back, where its fix
    /// session starts again.
    fn back_to_fixing(&self, ctx: &mut Ctx, why: &str) {
        let Ok(Some(card)) = PullRequest::read(ctx, &self.key()) else {
            return;
        };
        if card.is_your_call() && card.kept().why == why {
            let _ = card.fix_again(ctx, Who::App, "you gave the ticket back");
        }
    }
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
            None if prs.is_empty() && !prs::delivered(conn, key) => Self::Nothing,
            None => Self::Ended,
        }
    }
}

/// You give `key` back (`prw unclaim-ticket`).
pub fn unclaim(
    state_dir: &StateDir,
    reg: &Registry,
    conn: &mut Connection,
    key: &str,
    now: i64,
) -> Result<String, String> {
    GiveBack {
        state_dir,
        reg,
        by: BY,
        now,
    }
    .key(conn, key)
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
    pub(crate) fn key(&self, conn: &mut Connection, key: &str) -> Result<String, String> {
        let (state_dir, reg, by, now) = (self.state_dir, self.reg, self.by, self.now);
        if !is_key(key) {
            return Err(format!("{key} is no Jira key"));
        }
        if claimed::kept(conn, key).is_none() {
            return Ok(format!("{key}: nobody claimed it."));
        }
        let data = read::kept(conn);
        let rows = read::all(&data);
        let steps = Ticket::with_steps(conn, &rows);
        let at_not_yours = |one: &str| {
            steps
                .get(one)
                .is_some_and(|ticket| ticket.id() == "not_yours")
        };
        let all_prs = prs::by_ticket(conn);
        let prs_of = |one: &str| all_prs.get(one).map_or(&[][..], Vec::as_slice);
        if at_not_yours(key) && matches!(Yours::of(conn, key, prs_of(key)), Yours::Ended) {
            return Err(format!(
                "{key}: its PRs all merged or closed. It stays Not yours until Jira shows Done."
            ));
        }
        for one in reach(conn, key) {
            if at_not_yours(&one) {
                if let Some(line) = Ticket::of(conn, &one).found(state_dir, conn, false)? {
                    return Err(line);
                }
            }
        }
        keep::note_del(conn, claimed::NOTE, key).map_err(|failure| failure.line)?;
        let mut ctx = Ctx {
            conn,
            reg,
            state_dir,
            now,
            auto_fix: false,
            auto_push: false,
            auto_merge: false,
        };
        for one in reach(ctx.conn, key) {
            for pr in prs_of(&one).iter().filter(|pr| pr.open()) {
                pr.back_to_fixing(&mut ctx, &claimed_why(key));
            }
        }
        let mut kept_prs = Vec::new();
        for one in reach(conn, key) {
            let row = rows
                .iter()
                .find(|row| row["key"] == one.as_str() && row["mine"] == true);
            let (Some(row), Some(ticket), true) = (
                row,
                steps.get(&one),
                at_not_yours(&one) && held(conn, &one).is_none(),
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
mod tests {
    use super::*;

    #[test]
    fn a_jira_key_is_letters_a_dash_and_digits() {
        assert!(is_key("ABC-5121"));
        assert!(is_key("A1-2"));
        assert!(!is_key("abc-1"));
        assert!(!is_key("ABC-"));
        assert!(!is_key("ABC1"));
        assert!(!is_key("nonsense"));
    }
}

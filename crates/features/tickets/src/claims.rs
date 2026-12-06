use crate::claimer::Claimer;
use crate::read::Read;
use crate::Error;
use prw_core::branches::Branches;
use prw_core::claim::{Claim, Holder};
use prw_core::claudelink::ClaudeLink;
use prw_core::door::Moved;
use prw_core::git::Git;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::prreads::PrReads;
use prw_core::sessions::Sessions;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::{Registry, Who};
use prw_core::ticketboard::TicketBoard;
use prw_core::{claimed, clock, keep, log};
use prw_pr::autofix;
use prw_pr::engine::Ctx;
use prw_sessions::listed::Listed;
use prw_sessions::messenger::Messenger;
use prw_sessions::record::Record;
use std::fmt::Write as _;

use crate::event::StepEvent;
use crate::prs::{self, Pr};
use crate::read;
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;

const BY: Who = Who::You;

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

pub struct Claims<'a> {
    pub state_dir: &'a StateDir,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn ClaudeLink,
    pub notifier: &'a dyn Notifier,
    pub jira: Option<&'a dyn TicketBoard>,
    pub git: Option<&'a dyn Git>,
    pub branches: Option<&'a dyn Branches>,
    pub reads: Option<&'a dyn PrReads>,
}

impl Claims<'_> {
    pub fn held(conn: &Connection, key: &str) -> Option<String> {
        claimed::Claims(conn).held(key)
    }

    pub(crate) fn reach(conn: &Connection, key: &str) -> Vec<String> {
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

    pub fn claim(
        &self,
        reg: &Registry,
        conn: &mut Connection,
        key: &str,
        holder: Holder,
        now: i64,
    ) -> Result<String, Error> {
        self.keep_claim(reg, conn, key, holder, now)
    }

    pub fn own(
        &self,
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
        let holder = Holder::Own {
            by: by.to_string(),
            why: why.to_string(),
        };
        let said = self.keep_claim(reg, conn, key, holder, now)?;
        Ok(if said.contains("claimed already") {
            said
        } else {
            format!("{key}: your own task. PR Watch starts nothing on it; this session ends now.")
        })
    }

    pub fn own_task(conn: &Connection, key: &str) -> Option<String> {
        claimed::Claims(conn).kept(key)?.own().map(String::from)
    }

    pub fn list(claims: &[(String, Claim)], records: &[Record], running: &[String]) -> String {
        if claims.is_empty() {
            return "Nothing is claimed. PR Watch may work on every ticket of yours.\n".into();
        }
        claims
            .iter()
            .map(|(key, claim)| Self::line(key, claim, records, running))
            .collect()
    }

    fn line(key: &str, claim: &Claim, records: &[Record], running: &[String]) -> String {
        let named = Claimer {
            key,
            claim,
            records,
            running: &[],
        }
        .name();
        let at = claim.at.as_str();
        let since = clock::parse(at).map_or_else(|| at.to_string(), clock::long);
        let mut mine = records.iter().filter(|one| one.id == named).peekable();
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
        if let Some(why) = claim.own() {
            let _ = write!(line, "  yielded: {why}");
        }
        line.push('\n');
        line
    }

    fn keep_claim(
        &self,
        reg: &Registry,
        conn: &mut Connection,
        key: &str,
        holder: Holder,
        now: i64,
    ) -> Result<String, Error> {
        let Self {
            state_dir,
            sessions,
            programs,
            ..
        } = *self;
        if !is_key(key) {
            return Err(Error::NoJiraKey(key.to_string()));
        }
        if let Some(before) = claimed::Claims(conn).kept(key) {
            return Ok(format!(
                "{key}: claimed already, by {} since {}.",
                before.name(),
                before.at
            ));
        }
        let claim = Claim {
            holder,
            at: clock::stamp(now),
        };
        keep::Keep::on(conn).note_put(claimed::NOTE, key, &claim.note().to_string())?;
        let own = claim.own();
        let reached = Self::reach(conn, key);
        for one in &reached {
            keep::Keep::on(conn).note_del(autofix::TAKEN, one)?;
        }
        let rows = Read::kept(conn);
        let rows = read::all(&rows);
        let steps = Ticket::with_steps(conn, &rows);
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
                    let _ = prw_sessions::end::End::of(state_dir, sessions, programs, self.jira)
                        .close(conn, &session);
                }
            }
        }
        let all_prs = Pr::by_ticket(conn);
        let mut ctx = Ctx {
            conn,
            reg,
            state_dir,
            now,
            auto_work: prw_core::check::AutoWork {
                fix: false,
                push: false,
            },
            auto_branch: prw_core::check::AutoBranch {
                merge: false,
                rebase: false,
            },
        };
        for pr in reached.iter().filter_map(|one| all_prs.get(one)).flatten() {
            if pr.open() {
                keep::Keep::on(ctx.conn).note_del(autofix::TAKEN, &pr.key())?;
                pr.leave_fixing(&mut ctx, sessions, programs, self.jira, &claimed_why(key));
            }
        }
        Ok(format!(
        "{key}: claimed. PR Watch starts nothing on it; its own session on it stops before its next step."
    ))
    }

    pub fn unclaim(
        &self,
        reg: &Registry,
        conn: &mut Connection,
        key: &str,
        now: i64,
    ) -> Result<String, Error> {
        self.give_back(reg, conn, key, now, true)
    }

    pub(crate) fn release(
        &self,
        reg: &Registry,
        conn: &mut Connection,
        key: &str,
        now: i64,
    ) -> Result<String, Error> {
        self.give_back(reg, conn, key, now, false)
    }

    fn give_back(
        &self,
        reg: &Registry,
        conn: &mut Connection,
        key: &str,
        now: i64,
        take: bool,
    ) -> Result<String, Error> {
        GiveBack {
            state_dir: self.state_dir,
            sessions: self.sessions,
            programs: self.programs,
            claude: self.claude,
            notifier: self.notifier,
            jira: self.jira,
            git: self.git,
            branches: self.branches,
            reads: self.reads,
            reg,
            by: BY,
            now,
            take,
        }
        .key(conn, key)
    }
}

fn claimed_why(key: &str) -> String {
    format!("you claimed {key}")
}

pub(crate) enum Yours<'a> {
    Open(&'a Pr),
    Ended,
    Nothing,
}

impl<'a> Yours<'a> {
    pub(crate) fn of(conn: &Connection, key: &str, prs: &'a [Pr]) -> Self {
        match prs::open(prs) {
            Some(pr) => Self::Open(pr),
            None if prs.is_empty() && !Pr::delivered(conn, key) => Self::Nothing,
            None => Self::Ended,
        }
    }
}

pub(crate) struct GiveBack<'a> {
    pub state_dir: &'a StateDir,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn ClaudeLink,
    pub notifier: &'a dyn Notifier,
    pub jira: Option<&'a dyn TicketBoard>,
    pub git: Option<&'a dyn Git>,
    pub branches: Option<&'a dyn Branches>,
    pub reads: Option<&'a dyn PrReads>,
    pub reg: &'a Registry,
    pub by: Who<'a>,
    pub now: i64,
    pub take: bool,
}

impl GiveBack<'_> {
    pub(crate) fn key(&self, conn: &mut Connection, key: &str) -> Result<String, Error> {
        let (state_dir, reg, by, now) = (self.state_dir, self.reg, self.by, self.now);
        if !is_key(key) {
            return Err(Error::NoJiraKey(key.to_string()));
        }
        let Some(claim) = claimed::Claims(conn).kept(key) else {
            return Ok(format!("{key}: nobody claimed it."));
        };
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
                if let Some(line) =
                    Ticket::of(conn, &one).found(state_dir, conn, self.branches, false)?
                {
                    return Err(Error::Refused(line));
                }
            }
        }
        let take = self.take && claim.own().is_none();
        let running_holder = if take {
            Record::all(conn).ok().and_then(|records| {
                let running = Listed::with_mine(&records);
                Claimer {
                    key,
                    claim: &claim,
                    records: &records,
                    running: &running,
                }
                .running_session()
                .cloned()
            })
        } else {
            None
        };
        keep::Keep::on(conn).note_del(claimed::NOTE, key)?;
        let freed: Vec<String> = Claims::reach(conn, key)
            .into_iter()
            .filter(|one| Claims::held(conn, one).is_none())
            .collect();
        let open_prs: Vec<Pr> = freed
            .iter()
            .flat_map(|one| prs_of(one).iter().filter(|pr| pr.open()).cloned())
            .collect();
        if take {
            if Claims::held(conn, key).is_none() {
                keep::Keep::on(conn).note_put(autofix::TAKEN, key, &now.to_string())?;
            }
            for pr in &open_prs {
                keep::Keep::on(conn).note_put(autofix::TAKEN, &pr.key(), &now.to_string())?;
                keep::Keep::on(conn).note_del(autofix::HELD_BY, &pr.key())?;
            }
        }
        let mut ctx = Ctx {
            conn,
            reg,
            state_dir,
            now,
            auto_work: prw_core::check::AutoWork {
                fix: false,
                push: false,
            },
            auto_branch: prw_core::check::AutoBranch {
                merge: false,
                rebase: false,
            },
        };
        for pr in &open_prs {
            pr.back_to_fixing(&mut ctx, &claimed_why(key));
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
                let _ = TicketRun {
                    state_dir,
                    sessions: self.sessions,
                    programs: self.programs,
                    claude: self.claude,
                    notifier: self.notifier,
                    jira: self.jira,
                    git: self.git,
                    branches: self.branches,
                    reads: self.reads,
                }
                .begin_plan(conn, &one, row);
            }
        }
        if let Some(session) = running_holder {
            let text = Self::take_message(key, &open_prs);
            if let Err(why) = Messenger::of(state_dir, self.claude).send(&session, &text) {
                log::action(&format!("{key}: {} was not told: {why}", session.name));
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

    fn take_message(key: &str, open_prs: &[Pr]) -> String {
        let prs: Vec<String> = open_prs
            .iter()
            .map(|pr| format!("#{}", pr.number))
            .collect();
        if prs.is_empty() {
            format!(
                "PR Watch claimed {key} back. PR Watch plans it again. \
                 Run `prw claim-ticket {key}` to take it back."
            )
        } else {
            let list = prs.join(", ");
            format!(
                "PR Watch claimed {key} ({list}) back. PR Watch looks after \
                 {list} again and refuses your PR commands. Run `prw claim-ticket {key}` to take it back."
            )
        }
    }
}

#[cfg(test)]
#[path = "tests/claims.rs"]
mod tests;

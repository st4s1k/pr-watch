use prw_core::cli::Cli;
use std::collections::BTreeSet;

use prw_core::config::Settings;
use prw_core::log::{self, OrLog};
use prw_core::session::Kind;
use prw_pr::waits::Mark;
use prw_sessions::options::{Job, Pass};
use prw_sessions::record::Record;
use prw_sessions::sender::{Sender, Sent};
use prw_sessions::{end::End, launch};
use prw_store::keep;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use prw_types::{SessionId, TicketKey};
use serde_json::{json, Value};

use crate::failedstart::FailedStart;
use crate::plan::Plan;
use crate::prs::{self, Pr};
use crate::read;
use crate::rules::ended::source;
use crate::rules::parts::{GivenUp, Kept, Next, NoSession};
use crate::step::Step;
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;
use crate::work::Work;
use crate::Error;

const NOTE: &str = "ticket-part";
const GO_ON: [Step; 4] = [Step::PlanReady, Step::Build, Step::Test, Step::Pr];
const BUILDING: [Step; 3] = [Step::Build, Step::Test, Step::Pr];
pub(crate) fn build_it(cli: Cli) -> String {
    format!(
        "Build it: your user said yes to the plan. Go on with your part's build, as the {} skill says.",
        cli.skill_name("prw-pr-implement")
    )
}

pub fn unit(key: &str, repo: &str) -> String {
    format!("{key}@{repo}")
}

fn newest<'a>(found: &'a [Pr], repo: &str) -> Option<&'a Pr> {
    found
        .iter()
        .filter(|pr| pr.repo == repo)
        .max_by_key(|pr| pr.number)
}

fn brief(key: &str, repo: &str, change: &str, first: &Work, folder: &str) -> String {
    format!(
        "You build one part of {key} in {repo}: {change}. PR Watch's session on {key} in {} planned the ticket and \
         builds the rest; its plan is $WORK/plan.md: read it, never write it, never run `ticket-workflow step`. Your folder: \
         {folder}. Your notes: $WORK/notes-{repo}.md, with a `Base:` line naming your base branch. Your part's tests \
         are your own. Reach its PR with `ticket-workflow change`. Build only on PR Watch's word Build it. Then open your PR with \
         `ticket-workflow pr-staged {key}@{repo} --title \"<title>\" --message-file $WORK/commit-{repo}.md --body-file \
         $WORK/description-{repo}.md`.",
        first.repo
    )
}

struct Needed {
    key: String,
    repo: String,
    change: String,
    first: Work,
}

impl Needed {
    fn of(state_dir: &StateDir, conn: &Db, key: &str, round: &[Pr]) -> Vec<Self> {
        let Some(first) = Work::of(conn, key).filter(|work| !work.repo.is_empty()) else {
            return Vec::new();
        };
        let also = Plan::of(state_dir, key).also;
        if also.is_empty() {
            return Vec::new();
        }
        let settings = Settings::of(state_dir);
        let watched = |repo: &str| {
            repo.parse()
                .is_ok_and(|name| settings.repo(&name).is_some())
        };
        also.into_iter()
            .filter(|(repo, _)| {
                *repo != first.repo && watched(repo) && newest(round, repo).is_none()
            })
            .map(|(repo, change)| Self {
                key: key.into(),
                repo,
                change,
                first: first.clone(),
            })
            .collect()
    }

    fn unit(&self) -> String {
        unit(&self.key, &self.repo)
    }
}

pub struct Parts<'a> {
    pub run: &'a TicketRun<'a>,
}

impl Parts<'_> {
    fn kept(conn: &Db, unit: &str) -> Option<Kept> {
        let text = keep::Keep::on(conn).note_get(NOTE, unit).ok().flatten()?;
        serde_json::from_str(&text).ok()
    }

    fn keep_it(conn: &mut Db, unit: &str, now: &Kept) {
        keep::Keep::on(conn)
            .note_put(NOTE, unit, &json!(now).to_string())
            .or_log("parts note");
    }

    fn live_parts(conn: &Db) -> Vec<(String, String, Record)> {
        Record::live(conn)
            .unwrap_or_default()
            .into_iter()
            .filter(|one| one.kind == Kind::Build)
            .filter_map(|one| {
                let ticket = one.key.ticket()?.to_string();
                let repo = one.key.part_repo()?.to_string();
                Some((ticket, repo, one))
            })
            .collect()
    }

    fn ends(conn: &Db, ticket: &str, repo: &str, found: &[Pr]) -> String {
        let on = Ticket::of(conn, ticket);
        if !on.step().is_some_and(|step| GO_ON.contains(&step)) {
            return format!(
                "its ticket stopped before the push ({})",
                on.step_word().unwrap_or_default().replace('_', " ")
            );
        }
        if Work::of(conn, ticket).is_some_and(|work| work.repo == repo) {
            return format!("the ticket's session works in {repo} now");
        }
        let round = prs::of_round(conn, ticket, found);
        match newest(&round, repo) {
            Some(pr) if pr.merged => format!("its PR #{} merged", pr.number),
            Some(pr) if pr.open() => format!("its PR #{} is open", pr.number),
            _ => String::new(),
        }
    }

    #[cfg(test)]
    fn end_parts(&self, conn: &mut Db) -> Vec<String> {
        self.end_parts_on(conn, &prw_pr::pictureshelf::PictureShelf::new())
    }

    fn end_parts_on(
        &self,
        conn: &mut Db,
        shelf: &prw_pr::pictureshelf::PictureShelf,
    ) -> Vec<String> {
        let all = Pr::by_ticket_on(conn, shelf);
        let mut lines = Vec::new();
        for (ticket, repo, session) in Self::live_parts(conn) {
            let why = Self::ends(
                conn,
                &ticket,
                &repo,
                all.get(&ticket).map_or(&[], Vec::as_slice),
            );
            if why.is_empty() {
                continue;
            }
            if End::of(self.run.state_dir, self.run.sessions, self.run.programs)
                .close(conn, &session)
                .is_ok()
            {
                let session_key = session.key.to_string();
                let mut now = Self::kept(conn, &session_key).unwrap_or_default();
                now.ended.clone_from(&why);
                Self::keep_it(conn, &session_key, &now);
                let line = format!("{ticket}: its part in {repo} ended: {why}");
                log::action(&line);
                lines.push(line);
            }
        }
        lines
    }

    fn start(&self, conn: &mut Db, part: &Needed) -> Result<Option<SessionId>, Error> {
        let TicketRun {
            state_dir,
            git,
            branches,
            ..
        } = *self.run;
        let Needed {
            key,
            repo,
            change,
            first,
        } = part;
        let Some(folder) = Work::checkout(state_dir, git, branches, repo, key)? else {
            return Ok(None);
        };
        let unit = part.unit();
        Work {
            repo: repo.clone(),
            folder: folder.clone(),
            branch: first.branch.clone(),
        }
        .keep(conn, &unit)?;
        let input = brief(key, repo, change, first, &folder);
        let job = Job {
            kind: Kind::Build,
            repo,
            pr: "",
            ticket: &unit,
            folder: Some(folder.into()),
            input: &input,
            short: false,
            pass: Pass::Full,
            model: None,
        };
        Ok(match self.run.launcher().start(&job)? {
            launch::Started::Started(id) => Some(id),
            launch::Started::Has(_) => None,
        })
    }

    fn begin_one(&self, conn: &mut Db, step: Step, part: &Needed, now: i64) -> Option<String> {
        let Needed { key, repo, .. } = part;
        let unit = part.unit();
        let kept = Self::kept(conn, &unit);
        let failed = FailedStart { unit: &unit };
        let run = match Ticket::of(conn, key).last_session(conn) {
            Ok(last) => last.map_or(0, |session| session.began),
            Err(why) => return Some(format!("{key}: its part in {repo} did not start: {why}")),
        };
        let gone = NoSession {
            key,
            repo,
            kept: kept.as_ref(),
            run,
            step,
            failed_at: failed.at(conn),
            now,
        };
        match gone.next() {
            Next::Nothing => None,
            Next::GiveUp(given_up) => {
                self.give_up(conn, &unit, &given_up);
                log::action(&given_up.what);
                Some(given_up.what)
            }
            Next::Begin(begun) => match self.start(conn, part) {
                Ok(Some(id)) => {
                    failed.clear(conn);
                    self.runs(conn, &unit, &begun);
                    let line = format!("{key}: its plan names a change in {repo}: PR Watch starts its session there ({id})");
                    log::action(&line);
                    Some(line)
                }
                Ok(None) => None,
                Err(why) => {
                    failed.keep(conn, now);
                    let held = why.usage_hold();
                    let why = why.to_string();
                    if let Some(given_up) = gone.not_started(&why).filter(|_| !held) {
                        self.give_up(conn, &unit, &given_up);
                    }
                    Some(format!("{key}: its part in {repo} did not start: {why}"))
                }
            },
        }
    }

    fn give_up(&self, conn: &mut Db, unit: &str, given_up: &GivenUp) {
        Self::keep_it(conn, unit, &given_up.kept);
        given_up.report.report(self.run.state_dir);
    }

    fn runs(&self, conn: &mut Db, unit: &str, kept: &Kept) {
        Self::keep_it(conn, unit, kept);
        prw_errors::Record::recovered(self.run.state_dir, &source(unit));
    }

    fn stuck(conn: &Db, part: &Needed) -> Option<Kept> {
        Self::kept(conn, &part.unit()).filter(|kept| kept.stuck)
    }

    fn lives(conn: &Db, part: &Needed) -> bool {
        Self::live_parts(conn)
            .iter()
            .any(|(ticket, repo, _)| *ticket == part.key && *repo == part.repo)
    }

    pub(crate) fn left(&self, conn: &Db, key: &str, round: &[Pr]) -> bool {
        Needed::of(self.run.state_dir, conn, key, round)
            .iter()
            .any(|part| Self::stuck(conn, part).is_none() || Self::lives(conn, part))
    }

    #[cfg(test)]
    fn begin_parts(&self, conn: &mut Db, data: &Value) -> Vec<String> {
        self.begin_parts_on(
            conn,
            &prw_pr::pictureshelf::PictureShelf::new(),
            data,
            prw_types::clock::now(),
        )
    }

    fn begin_parts_on(
        &self,
        conn: &mut Db,
        shelf: &prw_pr::pictureshelf::PictureShelf,
        data: &Value,
        now: i64,
    ) -> Vec<String> {
        let all = Pr::by_ticket_on(conn, shelf);
        let mut lines = Vec::new();
        for row in read::all(data) {
            let key = row["key"].as_str().unwrap_or_default();
            let ticket = Ticket::of(conn, key);
            let Some(step) = ticket.step().filter(|step| GO_ON.contains(step)) else {
                continue;
            };
            if step != Step::Pr && !ticket.sessions(conn).is_ok_and(|live| !live.is_empty()) {
                continue;
            }
            let round = prs::of_round(conn, key, all.get(key).map_or(&[][..], Vec::as_slice));
            for part in Needed::of(self.run.state_dir, conn, key, &round) {
                if !Self::lives(conn, &part) {
                    lines.extend(self.begin_one(conn, step, &part, now));
                } else if let Some(kept) = Self::stuck(conn, &part) {
                    let kept = Kept {
                        stuck: false,
                        ..kept
                    };
                    self.runs(conn, &part.unit(), &kept);
                }
            }
        }
        lines
    }

    fn tell_parts(&self, conn: &mut Db) -> Vec<String> {
        let mut lines = Vec::new();
        for (ticket, repo, session) in Self::live_parts(conn) {
            let session_key = session.key.to_string();
            let mut now = Self::kept(conn, &session_key).unwrap_or_default();
            let building = Ticket::of(conn, &ticket)
                .step()
                .is_some_and(|step| BUILDING.contains(&step));
            if now.built || !building {
                continue;
            }
            let text = Ticket::with_base_line(
                self.run.state_dir,
                conn,
                self.run.git,
                &session_key,
                &build_it(session.cli),
            );
            let sent = session
                .host
                .as_ref()
                .ok_or_else(|| prw_core::session::ClientError::NotRunning(String::new()))
                .and_then(|host| {
                    Sender::new(self.run.state_dir, self.run.sessions).to_host(host, &text)
                });
            match sent {
                Ok(Sent::NotNow(_)) => {}
                Ok(Sent::Typed) => {
                    now.built = true;
                    Self::keep_it(conn, &session_key, &now);
                    lines.push(format!("{ticket}: Build it: its part in {repo} was told"));
                }
                Err(why) => lines.push(format!(
                    "{ticket}: its part in {repo} did not get Build it: {why}"
                )),
            }
        }
        lines
    }

    fn order(&self, conn: &mut Db, ticket: &str, found: &[Pr]) -> Vec<String> {
        let Some(first) = Plan::of(self.run.state_dir, ticket).first else {
            return Vec::new();
        };
        let round = prs::of_round(conn, ticket, found);
        let head = newest(&round, &first);
        if head.is_some_and(|head| !head.open()) {
            return Vec::new();
        }
        let after = head.map_or_else(|| first.clone(), Pr::key);
        let mut lines = Vec::new();
        for pr in round.iter().filter(|pr| pr.repo != first && pr.open()) {
            let key = pr.key();
            if keep::Keep::on(conn)
                .note_get(keep::WAITS_FOR_PR, &key)
                .ok()
                .flatten()
                .as_deref()
                == Some(after.as_str())
            {
                continue;
            }
            if Mark::put_after(conn, &key, &after).is_ok() {
                let line = format!("{key}: merges after {after}");
                log::action(&line);
                lines.push(line);
            }
        }
        lines
    }

    pub(crate) fn clear(conn: &mut Db, ticket: &str) {
        let units: Vec<String> = keep::Keep::on(conn)
            .notes(NOTE)
            .unwrap_or_default()
            .into_iter()
            .map(|(unit, _)| unit)
            .filter(|unit| {
                unit != ticket
                    && TicketKey::parse_unit(unit).is_ok_and(|(one, _)| one.as_str() == ticket)
            })
            .collect();
        for unit in units {
            keep::Keep::on(conn)
                .note_del(NOTE, &unit)
                .or_log("clear parts note");
        }
    }

    pub(crate) fn has(conn: &Db, ticket: &str) -> bool {
        keep::Keep::on(conn)
            .notes(NOTE)
            .unwrap_or_default()
            .iter()
            .any(|(unit, _)| {
                unit != ticket
                    && TicketKey::parse_unit(unit).is_ok_and(|(one, _)| one.as_str() == ticket)
            })
    }

    pub fn follow_on(
        &self,
        conn: &mut Db,
        data: &Value,
        shelf: &prw_pr::pictureshelf::PictureShelf,
        now: i64,
    ) -> Vec<String> {
        let mut lines = self.end_parts_on(conn, shelf);
        lines.extend(self.begin_parts_on(conn, shelf, data, now));
        lines.extend(self.tell_parts(conn));
        let tickets: BTreeSet<String> = keep::Keep::on(conn)
            .notes(NOTE)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(unit, _)| {
                TicketKey::parse_unit(&unit)
                    .ok()
                    .map(|(one, _)| one.to_string())
            })
            .collect();
        let all = Pr::by_ticket_on(conn, shelf);
        for ticket in tickets {
            let found = all.get(&ticket).map_or(&[][..], Vec::as_slice);
            lines.extend(self.order(conn, &ticket, found));
        }
        lines
    }
}

#[cfg(test)]
#[path = "tests/parts.rs"]
mod tests;

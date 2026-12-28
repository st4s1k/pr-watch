use prw_core::cli::Cli;
use std::collections::BTreeSet;

use prw_core::config::Settings;
use prw_core::log::{self, OrLog};
use prw_core::session::Kind;
use prw_pr::waits::Mark;
use prw_sessions::lane::Direct;
use prw_sessions::options::{Job, Pass};
use prw_sessions::sender::{Sender, Sent};
use prw_sessions::{end::End, launch};
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use prw_types::{SessionId, TicketKey};
use serde_json::{json, Value};

use crate::failedstart::FailedStart;
use crate::livepart::LivePart;
use crate::plan::Plan;
use crate::prs::{self, Pr, TicketPrs};
use crate::read;
use crate::rules::ended::source;
use crate::rules::parts::{GivenUp, Kept, Next, NoSession};
use crate::step::Step;
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;
use crate::unread::Unread;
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
    pub(crate) fn kept(conn: &Db, unit: &str) -> Result<Option<Kept>, Unread> {
        let text = keep::Keep::on(conn)
            .note_get(NOTE, unit)
            .map_err(Unread::PartNotes)?;
        Ok(text.and_then(|text| serde_json::from_str(&text).ok()))
    }

    fn waits(unread: &Unread, ticket: &str, repo: &str) -> String {
        unread.line(&format!("{ticket}'s part in {repo} waits"))
    }

    pub(crate) fn keep_it(conn: &mut Db, unit: &str, now: &Kept) {
        keep::Keep::on(conn)
            .note_put(NOTE, unit, &json!(now).to_string())
            .or_log("parts note");
    }

    fn ends(conn: &Db, ticket: &str, repo: &str, prs: &TicketPrs) -> String {
        let on = Ticket::of(conn, ticket);
        if !on.step().is_some_and(|step| GO_ON.contains(&step)) {
            return format!(
                "its ticket stopped before the push ({})",
                on.step_word().unwrap_or_default().replace('_', " ")
            );
        }
        if Work::of(conn, ticket).is_some_and(|work| work.repo == repo) {
            return LivePart::works_there_now(repo);
        }
        let round = prs.of_round(conn, ticket);
        match newest(&round, repo) {
            Some(pr) if pr.merged => format!("its PR #{} merged", pr.number),
            Some(pr) if pr.open() => format!("its PR #{} is open", pr.number),
            _ => String::new(),
        }
    }

    #[cfg(test)]
    fn end_parts(&self, conn: &mut Db) -> Vec<String> {
        let live = LivePart::all(conn).unwrap();
        self.end_parts_on(conn, &TicketPrs::read(conn), live)
    }

    fn end_parts_on(&self, conn: &mut Db, prs: &TicketPrs, live: Vec<LivePart>) -> Vec<String> {
        let end = End::of(self.run.state_dir, self.run.sessions, self.run.programs);
        let mut lines = Vec::new();
        for part in live {
            let why = Self::ends(conn, &part.ticket, &part.repo, prs);
            if why.is_empty() {
                continue;
            }
            let session_key = part.session.key.to_string();
            if let Err(unread) = Self::kept(conn, &session_key) {
                lines.push(Self::waits(&unread, &part.ticket, &part.repo));
                continue;
            }
            if let Ok(Some(line)) = part.end_in(&Direct::on(conn), &end, &why) {
                lines.push(line);
            }
        }
        lines
    }

    fn start(&self, conn: &mut Db, part: &Needed) -> Result<Option<SessionId>, Error> {
        self.start_as_in(&Direct::on(conn), part, false)
    }

    fn start_as_in(
        &self,
        lane: &impl prw_sessions::lane::Lane,
        part: &Needed,
        by_hand: bool,
    ) -> Result<Option<SessionId>, Error> {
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
        let Some(taken) =
            lane.read(|conn| Work::checkout(state_dir, conn, git, branches, repo, key))??
        else {
            return Ok(None);
        };
        let folder = taken.folder.clone();
        let unit = part.unit();
        let kept = Work {
            repo: repo.clone(),
            folder: folder.clone(),
            branch: first.branch.clone(),
        };
        let unit_c = unit.clone();
        lane.write(move |conn| kept.keep(conn, &unit_c))??;
        drop(taken);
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
        Ok(match self.run.launcher_for(by_hand).start(&job)? {
            launch::Started::Started(id) => Some(id),
            launch::Started::Has(_) => None,
        })
    }

    pub(crate) fn resume_by_hand_in(
        &self,
        lane: &impl prw_sessions::lane::Lane,
        key: &str,
    ) -> Result<String, Error> {
        let state_dir = self.run.state_dir;
        let needed = lane.read(|conn| {
            let prs = TicketPrs::read(conn);
            let round = prs.of_round(conn, key);
            let mut due = Vec::new();
            for part in Needed::of(state_dir, conn, key, &round) {
                if !Self::lives(conn, &part).unwrap_or(false) {
                    due.push(part);
                }
            }
            due
        })?;
        let mut started = Vec::new();
        for part in needed {
            let unit = part.unit();
            let repo = part.repo.clone();
            if let Some(id) = self.start_as_in(lane, &part, true)? {
                let unit_c = unit.clone();
                lane.write(move |conn| {
                    FailedStart { unit: &unit_c }.clear(conn);
                })
                .or_log("clear part failed start");
                started.push(format!("{repo} ({id})"));
            }
        }
        if started.is_empty() {
            Ok(format!("{key}: resumed"))
        } else {
            Ok(format!("{key}: resumed, started {}", started.join(", ")))
        }
    }

    fn begin_one(
        &self,
        reg: &Registry,
        conn: &mut Db,
        step: Step,
        part: &Needed,
        kept: Option<&Kept>,
        now: i64,
    ) -> Option<String> {
        let Needed { key, repo, .. } = part;
        let unit = part.unit();
        let failed = FailedStart { unit: &unit };
        let run = match Ticket::of(conn, key).last_session(conn) {
            Ok(last) => last.map_or(0, |session| session.began),
            Err(why) => return Some(format!("{key}: its part in {repo} did not start: {why}")),
        };
        let gone = NoSession {
            key,
            repo,
            kept,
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
                    if let Some(held) = why.gate_hold() {
                        let said = prw_sessions::Held::row_words(held.until, now);
                        if step == Step::Pr {
                            Ticket::of(conn, key)
                                .hold_for_gate(conn, reg, step, held, now)
                                .or_log("hold ticket for gate");
                        }
                        return Some(format!("{key}: its part in {repo}: {said}"));
                    }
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

    fn lives(conn: &Db, part: &Needed) -> Result<bool, Unread> {
        Ok(LivePart::all(conn)?
            .iter()
            .any(|live| live.ticket == part.key && live.repo == part.repo))
    }

    pub(crate) fn left(&self, conn: &Db, key: &str, round: &[Pr]) -> Result<bool, Unread> {
        for part in Needed::of(self.run.state_dir, conn, key, round) {
            let given_up = Self::kept(conn, &part.unit())?.is_some_and(|kept| kept.stuck);
            if !given_up || Self::lives(conn, &part)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    #[cfg(test)]
    fn begin_parts(&self, conn: &mut Db, data: &Value) -> Vec<String> {
        let mut reg = Registry::default();
        crate::step::register(&mut reg);
        let prs = TicketPrs::read(conn);
        self.begin_parts_on(&reg, conn, &prs, data, prw_types::clock::now())
    }

    fn begin_parts_on(
        &self,
        reg: &Registry,
        conn: &mut Db,
        prs: &TicketPrs,
        data: &Value,
        now: i64,
    ) -> Vec<String> {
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
            let round = prs.of_round(conn, key);
            for part in Needed::of(self.run.state_dir, conn, key, &round) {
                lines.extend(
                    self.follow_part(reg, conn, step, &part, now)
                        .unwrap_or_else(|unread| Some(Self::waits(&unread, key, &part.repo))),
                );
            }
        }
        lines
    }

    fn follow_part(
        &self,
        reg: &Registry,
        conn: &mut Db,
        step: Step,
        part: &Needed,
        now: i64,
    ) -> Result<Option<String>, Unread> {
        let unit = part.unit();
        let kept = Self::kept(conn, &unit)?;
        if !Self::lives(conn, part)? {
            return Ok(self.begin_one(reg, conn, step, part, kept.as_ref(), now));
        }
        if let Some(kept) = kept.filter(|kept| kept.stuck) {
            let kept = Kept {
                stuck: false,
                ..kept
            };
            self.runs(conn, &unit, &kept);
        }
        Ok(None)
    }

    fn tell_parts(&self, conn: &mut Db) -> Vec<String> {
        let live = match LivePart::all(conn) {
            Ok(live) => live,
            Err(unread) => return vec![unread.line("no part is told Build it")],
        };
        let mut lines = Vec::new();
        for LivePart {
            ticket,
            repo,
            session,
        } in live
        {
            let building = Ticket::of(conn, &ticket)
                .step()
                .is_some_and(|step| BUILDING.contains(&step));
            if !building {
                continue;
            }
            let session_key = session.key.to_string();
            let before = match Self::kept(conn, &session_key) {
                Ok(kept) => kept.unwrap_or_default(),
                Err(unread) => {
                    lines.push(Self::waits(&unread, &ticket, &repo));
                    continue;
                }
            };
            if before.built {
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
                    let now = Kept {
                        built: true,
                        ..before
                    };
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

    pub(crate) fn clear(conn: &mut Db, ticket: &str) -> Result<(), Error> {
        Ok(keep::Keep::on(conn).note_del_under(NOTE, &unit(ticket, ""))?)
    }

    pub(crate) fn has(conn: &Db, ticket: &str) -> Result<bool, Unread> {
        let kept = keep::Keep::on(conn)
            .notes_under(NOTE, &unit(ticket, ""))
            .map_err(Unread::PartNotes)?;
        Ok(!kept.is_empty())
    }

    fn tickets(conn: &Db) -> Result<BTreeSet<TicketKey>, Unread> {
        Ok(keep::Keep::on(conn)
            .notes(NOTE)
            .map_err(Unread::PartNotes)?
            .into_iter()
            .filter_map(|(unit, _)| Some(TicketKey::parse_unit(&unit).ok()?.0))
            .collect())
    }

    pub fn follow_on(
        &self,
        reg: &Registry,
        conn: &mut Db,
        data: &Value,
        shelf: &prw_pr::pictureshelf::PictureShelf,
        now: i64,
    ) -> Vec<String> {
        let (prs, live) = match Self::all_read(conn, shelf) {
            Ok(read) => read,
            Err(unread) => return vec![unread.line("the parts of your tickets wait")],
        };
        let mut lines = self.end_parts_on(conn, &prs, live);
        lines.extend(self.begin_parts_on(reg, conn, &prs, data, now));
        lines.extend(self.tell_parts(conn));
        match Self::tickets(conn) {
            Ok(tickets) => {
                for ticket in tickets {
                    lines.extend(self.order(conn, ticket.as_str(), prs.of(ticket.as_str())));
                }
            }
            Err(unread) => lines.push(unread.line("no PR is put after another")),
        }
        lines
    }

    fn all_read(
        conn: &Db,
        shelf: &prw_pr::pictureshelf::PictureShelf,
    ) -> Result<(TicketPrs, Vec<LivePart>), Unread> {
        let prs = TicketPrs::read_checked_on(conn, shelf).map_err(Unread::PullRequests)?;
        Self::tickets(conn)?;
        Ok((prs, LivePart::all(conn)?))
    }
}

#[cfg(test)]
#[path = "tests/parts.rs"]
mod tests;

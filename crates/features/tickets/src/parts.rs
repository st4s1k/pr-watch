use prw_core::cli::Cli;
use std::collections::BTreeSet;

use prw_core::config::Settings;
use prw_core::log::{self, OrLog};
use prw_core::session::Kind;
use prw_pr::waits::Mark;
use prw_sessions::launch::Launcher;
use prw_sessions::options::{Job, Pass};
use prw_sessions::record::Record;
use prw_sessions::sender::{Sender, Sent};
use prw_sessions::{end::End, launch};
use prw_store::keep;
use prw_store::store::Db;
use prw_types::TicketKey;
use serde_json::{json, Value};

use crate::plan::Plan;
use crate::prs::{self, Pr};
use crate::read;
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;
use crate::work::Work;

const NOTE: &str = "ticket-part";
const START: [&str; 3] = ["plan_ready", "build", "test"];
const GO_ON: [&str; 4] = ["plan_ready", "build", "test", "pr"];
const BUILDING: [&str; 3] = ["build", "test", "pr"];
pub(crate) fn build_it(cli: Cli) -> String {
    format!(
        "Build it: your user said yes to the plan. Go on with your part's build, as the {} skill says.",
        cli.skill_name("prw-pr-implement")
    )
}

pub fn unit(key: &str, repo: &str) -> String {
    format!("{key}@{repo}")
}

#[derive(Default)]
struct Kept {
    built: bool,
    ended: String,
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

pub struct Parts<'a> {
    pub run: &'a TicketRun<'a>,
}

impl Parts<'_> {
    fn kept(conn: &Db, unit: &str) -> Option<Kept> {
        let text = keep::Keep::on(conn).note_get(NOTE, unit).ok().flatten()?;
        let value: Value = serde_json::from_str(&text).ok()?;
        Some(Kept {
            built: value["built"] == true,
            ended: value["ended"].as_str().unwrap_or_default().into(),
        })
    }

    fn keep_it(conn: &mut Db, unit: &str, now: &Kept) {
        keep::Keep::on(conn)
            .note_put(
                NOTE,
                unit,
                &json!({"built": now.built, "ended": now.ended}).to_string(),
            )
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
        let step = Ticket::of(conn, ticket).step_word().unwrap_or_default();
        if !GO_ON.contains(&step.as_str()) {
            return format!(
                "its ticket stopped before the push ({})",
                step.replace('_', " ")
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

    fn begin_one(
        &self,
        conn: &mut Db,
        key: &str,
        repo: &str,
        change: &str,
        first: &Work,
    ) -> Option<String> {
        let state_dir = self.run.state_dir;
        let unit = unit(key, repo);
        if Self::kept(conn, &unit).is_some_and(|before| before.ended.is_empty()) {
            return None;
        }
        let folder = match Work::checkout(state_dir, self.run.git, self.run.branches, repo, key) {
            Ok(Some(folder)) => folder,
            Ok(None) => return None,
            Err(why) => return Some(format!("{key}: its part in {repo} did not start: {why}")),
        };
        if (Work {
            repo: repo.into(),
            folder: folder.clone(),
            branch: first.branch.clone(),
        })
        .keep(conn, &unit)
        .is_err()
        {
            return None;
        }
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
        match Launcher::of(
            state_dir,
            self.run.sessions,
            self.run.programs,
            self.run.claude,
            self.run.notifier,
        )
        .start(&job)
        {
            Ok(launch::Started::Started(id)) => {
                Self::keep_it(
                    conn,
                    &unit,
                    &Kept {
                        built: false,
                        ended: String::new(),
                    },
                );
                let line = format!("{key}: its plan names a change in {repo}: PR Watch starts its session there ({id})");
                log::action(&line);
                Some(line)
            }
            Ok(launch::Started::Has(_)) => None,
            Err(why) => Some(format!("{key}: its part in {repo} did not start: {why}")),
        }
    }

    #[cfg(test)]
    fn begin_parts(&self, conn: &mut Db, data: &Value) -> Vec<String> {
        self.begin_parts_on(conn, &prw_pr::pictureshelf::PictureShelf::new(), data)
    }

    fn begin_parts_on(
        &self,
        conn: &mut Db,
        shelf: &prw_pr::pictureshelf::PictureShelf,
        data: &Value,
    ) -> Vec<String> {
        let state_dir = self.run.state_dir;
        let all = Pr::by_ticket_on(conn, shelf);
        let settings = Settings::of(state_dir);
        let mut lines = Vec::new();
        for row in read::all(data) {
            let key = row["key"].as_str().unwrap_or_default();
            let step = Ticket::of(conn, key).step_word().unwrap_or_default();
            let Some(first) = Work::of(conn, key).filter(|work| !work.repo.is_empty()) else {
                continue;
            };
            if !START.contains(&step.as_str()) || Ticket::of(conn, key).sessions(conn).is_empty() {
                continue;
            }
            let found = prs::of_round(conn, key, all.get(key).map_or(&[][..], Vec::as_slice));
            for (repo, change) in Plan::of(state_dir, key).also {
                if repo == first.repo
                    || repo
                        .parse()
                        .ok()
                        .and_then(|name| settings.repo(&name))
                        .is_none()
                    || newest(&found, &repo).is_some()
                    || Self::live_parts(conn)
                        .iter()
                        .any(|(ticket, one, _)| ticket == key && *one == repo)
                {
                    continue;
                }
                lines.extend(self.begin_one(conn, key, &repo, &change, &first));
            }
        }
        lines
    }

    fn tell_parts(&self, conn: &mut Db) -> Vec<String> {
        let mut lines = Vec::new();
        for (ticket, repo, session) in Self::live_parts(conn) {
            let session_key = session.key.to_string();
            let mut now = Self::kept(conn, &session_key).unwrap_or_default();
            let step = Ticket::of(conn, &ticket).step_word().unwrap_or_default();
            if now.built || !BUILDING.contains(&step.as_str()) {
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
                .note_get("after", &key)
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
    ) -> Vec<String> {
        let mut lines = self.end_parts_on(conn, shelf);
        lines.extend(self.begin_parts_on(conn, shelf, data));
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

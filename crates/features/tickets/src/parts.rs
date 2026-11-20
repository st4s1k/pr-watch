//! A ticket's parts: PR Watch's own session in each other watched repo its plan names (`Also in: <repo>: <change>`,
//! `plan.rs`), beside the ticket's own session, same ticket. A part is a build session whose key is `<KEY>@<repo>`, so
//! every place that matches a ticket's sessions by its plain key leaves it alone. After each check, for each ticket whose
//! plan is ready and whose own session runs, each such repo PR Watch watches gets a part (once; a part PR Watch ended
//! because its ticket stopped starts again when the ticket works again). A part is told "Build it" once the ticket is
//! building, ends when its ticket stops, when its own PR is open or merged, or when the ticket's own session works in
//! its repo. With `Merges first: <repo>`, each other repo's open PR of the ticket waits (`prw_pr::waits`) for that
//! repo's newest PR to merge. A part opens its PR with `prw pr-staged <KEY>@<repo>` (`firstpr.rs`).
use prw_core::config::Settings;
use std::collections::BTreeSet;

use prw_core::session::client::Client;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{keep, log, paths};
use prw_pr::waits::Mark;
use prw_sessions::launch::Launcher;
use prw_sessions::options::Job;
use prw_sessions::record::Record;
use prw_sessions::{end::End, launch};
use serde_json::{json, Value};

use crate::plan::Plan;
use crate::prs::Pr;
use crate::read;
use crate::ticket::Ticket;
use crate::work::Work;

const NOTE: &str = "ticket-part";
/// The steps whose plan starts parts.
const START: [&str; 3] = ["plan_ready", "build", "test"];
/// The steps a part goes on in: its ticket still works (a PR open ends the ticket's session, not its parts).
const GO_ON: [&str; 4] = ["plan_ready", "build", "test", "pr"];
/// The steps after Build it.
const BUILDING: [&str; 3] = ["build", "test", "pr"];
const BUILD_IT: &str =
    "Build it: your user said yes to the plan. Go on with your part's build, as the prw:prw-pr-implement skill says.";

/// `<KEY>@<repo>`, the key of a part's record, notes and session.
pub fn unit(key: &str, repo: &str) -> String {
    format!("{key}@{repo}")
}

/// What PR Watch kept of a part: whether it was told Build it, and why PR Watch ended its session ("" while it goes on
/// or when it ended by itself).
#[derive(Default)]
struct Kept {
    built: bool,
    ended: String,
}

/// The newest PR of yours for the ticket in `repo`.
fn newest<'a>(found: &'a [Pr], repo: &str) -> Option<&'a Pr> {
    found
        .iter()
        .filter(|pr| pr.repo == repo)
        .max_by_key(|pr| pr.number.parse::<u64>().unwrap_or(0))
}

/// The part's first prompt: its change, the session that planned the ticket, and where its notes and PR go.
fn brief(key: &str, repo: &str, change: &str, first: &Work, folder: &str) -> String {
    format!(
        "You build one part of {key} in {repo}: {change}. PR Watch's session on {key} in {} planned the ticket and \
         builds the rest; its plan is $WORK/plan.md: read it, never write it, never run `prw step`. Your folder: \
         {folder}. Your notes: $WORK/notes-{repo}.md, with a `Base:` line naming your base branch. Your part's tests \
         are your own. Reach its PR with `prw change`. Build only on PR Watch's word Build it. Then open your PR with \
         `prw pr-staged {key}@{repo} --title \"<title>\" --message-file $WORK/commit-{repo}.md --body-file \
         $WORK/description-{repo}.md`.",
        first.repo
    )
}

/// The parts of tickets: ended, started and told after each check.
pub struct Parts;

impl Parts {
    fn kept(conn: &Connection, unit: &str) -> Option<Kept> {
        let text = keep::Keep::on(conn).note_get(NOTE, unit).ok().flatten()?;
        let value: Value = serde_json::from_str(&text).ok()?;
        Some(Kept {
            built: value["built"] == true,
            ended: value["ended"].as_str().unwrap_or_default().into(),
        })
    }

    fn keep_it(conn: &mut Connection, unit: &str, now: &Kept) {
        let _ = keep::Keep::on(conn).note_put(
            NOTE,
            unit,
            &json!({"built": now.built, "ended": now.ended}).to_string(),
        );
    }

    /// The live part sessions: `(ticket, repo, record)`.
    fn live_parts(conn: &Connection) -> Vec<(String, String, Record)> {
        Record::live(conn)
            .unwrap_or_default()
            .into_iter()
            .filter(|one| one.kind == Kind::Build)
            .filter_map(|one| {
                let (ticket, repo) = one.key.split_once('@')?;
                Some((ticket.to_string(), repo.to_string(), one.clone()))
            })
            .collect()
    }

    /// Why the part's session ends now, "" while it goes on.
    fn ends(conn: &Connection, ticket: &str, repo: &str, found: &[Pr]) -> String {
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
        match newest(found, repo) {
            Some(pr) if pr.merged => format!("its PR #{} merged", pr.number),
            Some(pr) if pr.open() => format!("its PR #{} is open", pr.number),
            _ => String::new(),
        }
    }

    /// A part whose reason came: its session ends and the notes keep why.
    fn end_parts(state_dir: &StateDir, conn: &mut Connection) -> Vec<String> {
        let all = Pr::by_ticket(conn);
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
            if End::of(state_dir).close(conn, &session).is_ok() {
                let mut now = Self::kept(conn, &session.key).unwrap_or_default();
                now.ended = why.clone();
                Self::keep_it(conn, &session.key, &now);
                let line = format!("{ticket}: its part in {repo} ended: {why}");
                log::action(&line);
                lines.push(line);
            }
        }
        lines
    }

    /// The part in `repo` of `key`, started (or taken up again once PR Watch had ended it): its line, none when nothing
    /// started.
    fn begin_one(
        state_dir: &StateDir,
        conn: &mut Connection,
        key: &str,
        repo: &str,
        change: &str,
        first: &Work,
    ) -> Option<String> {
        let unit = unit(key, repo);
        let before = Self::kept(conn, &unit);
        if before
            .as_ref()
            .is_some_and(|before| before.ended.is_empty())
        {
            return None; // it ended by itself: nothing starts it again
        }
        let folder = match Work::checkout(state_dir, repo, key) {
            Ok(Some(folder)) => folder,
            Ok(None) => return None,
            Err(why) => return Some(format!("{key}: its part in {repo} did not start: {why}")),
        };
        if (Work {
            repo: repo.into(),
            folder: folder.clone(),
            branch: String::new(),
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
        };
        match Launcher::of(state_dir).start(&job) {
            Ok(launch::Started::Started(id)) => {
                Self::keep_it(
                    conn,
                    &unit,
                    &Kept {
                        built: before.is_some_and(|before| before.built),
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

    /// Each ticket whose plan is ready and whose session runs: a part in each other watched repo its plan names.
    fn begin_parts(state_dir: &StateDir, conn: &mut Connection, data: &Value) -> Vec<String> {
        let all = Pr::by_ticket(conn);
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
            let found = all.get(key).map_or(&[][..], Vec::as_slice);
            for (repo, change) in Plan::of(state_dir, key).also {
                if repo == first.repo
                    || settings.repo(&repo).is_none()
                    || newest(found, &repo).is_some()
                    || Self::live_parts(conn)
                        .iter()
                        .any(|(ticket, one, _)| ticket == key && *one == repo)
                {
                    continue;
                }
                lines.extend(Self::begin_one(
                    state_dir, conn, key, &repo, &change, &first,
                ));
            }
        }
        lines
    }

    /// Each live part of a building ticket is told Build it, once: told again at the next check when it did not take.
    fn tell_parts(state_dir: &StateDir, conn: &mut Connection) -> Vec<String> {
        let mut lines = Vec::new();
        for (ticket, repo, session) in Self::live_parts(conn) {
            let mut now = Self::kept(conn, &session.key).unwrap_or_default();
            let step = Ticket::of(conn, &ticket).step_word().unwrap_or_default();
            if now.built || !BUILDING.contains(&step.as_str()) {
                continue;
            }
            let text = Ticket::with_base_line(state_dir, conn, &session.key, BUILD_IT);
            match Client::new(state_dir).send(&session.host, &text) {
                Ok(()) => {
                    now.built = true;
                    Self::keep_it(conn, &session.key, &now);
                    lines.push(format!("{ticket}: Build it: its part in {repo} was told"));
                }
                Err(why) => lines.push(format!(
                    "{ticket}: its part in {repo} did not get Build it: {why}"
                )),
            }
        }
        lines
    }

    /// With the plan's `Merges first: <repo>`: each other repo's open PR of the ticket waits for that repo's newest PR to
    /// merge ("<repo>" while it has none yet); none when that PR merged or closed before another opened.
    fn order(state_dir: &StateDir, conn: &mut Connection, ticket: &str) -> Vec<String> {
        let Some(first) = Plan::of(state_dir, ticket).first else {
            return Vec::new();
        };
        let all = Pr::by_ticket(conn);
        let found = all.get(ticket).map_or(&[][..], Vec::as_slice);
        let head = newest(found, &first);
        if head.is_some_and(|head| !head.open()) {
            return Vec::new();
        }
        let after = head.map_or_else(|| first.clone(), Pr::key);
        let mut lines = Vec::new();
        for pr in found.iter().filter(|pr| pr.repo != first && pr.open()) {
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

    /// The check's turn: parts ended, started and told; then the order of the PRs of each ticket that has parts.
    pub fn follow(state_dir: &StateDir, conn: &mut Connection, data: &Value) -> Vec<String> {
        let mut lines = Self::end_parts(state_dir, conn);
        lines.extend(Self::begin_parts(state_dir, conn, data));
        lines.extend(Self::tell_parts(state_dir, conn));
        let tickets: BTreeSet<String> = keep::Keep::on(conn)
            .notes(NOTE)
            .unwrap_or_default()
            .into_iter()
            .map(|(unit, _)| paths::ticket_of(&unit).to_string())
            .collect();
        for ticket in tickets {
            lines.extend(Self::order(state_dir, conn, &ticket));
        }
        lines
    }
}

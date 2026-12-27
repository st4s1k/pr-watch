use crate::Error;
use prw_core::config::Settings;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use prw_core::cli::provider::Provider;
use prw_core::jira::adf;
use prw_core::log::{self, OrLog};
use prw_core::notifier::Notifier;
use prw_core::session::Kind;
use prw_core::ticketboard::{TicketBoard, TicketScope};
use prw_errors::Report;
use prw_jira::Filing;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use prw_types::{clock, TicketKey};
use serde_json::{json, Value};

use crate::button::Button;
use crate::children::Children;
use crate::prs::TicketPrs;
use crate::read;
use crate::rules::triage::{TriagePlan, TriageStage, TriageStory, TriageSub, TriageWordRow};
use crate::sorting::{SortAsk, SortEnd, SortTurn, Sorting};
use crate::ticket::Ticket;
use crate::ticketclaims::TicketClaims;
use crate::unread::Unread;
use crate::Instructions;

const KEY: &str = "tickets-triage";
const SOURCE: &str = "tickets:triage";
const WHAT: &str = "My tickets' sorting of a story's subtasks failed";

fn key(row: &Value) -> &str {
    row["key"].as_str().unwrap_or("")
}

pub(crate) struct TriageParts<'a> {
    pub(crate) state_dir: &'a StateDir,
    pub(crate) claude: &'a dyn Provider,
    pub(crate) notifier: &'a dyn Notifier,
    pub(crate) sorting: &'a Sorting,
}

struct TriageRead<'a> {
    data: &'a Value,
    now: i64,
    shelf: &'a prw_pr::pictureshelf::PictureShelf,
}

pub struct Triage;

impl Triage {
    fn stage_of(row: &Value) -> TriageStage {
        if read::done(row) {
            TriageStage::Done
        } else if row["category"] == read::PROGRESS {
            TriageStage::Progress
        } else {
            TriageStage::Open
        }
    }

    fn sub_snapshot(row: &Value, stage: TriageStage, unstarted: bool) -> TriageSub<'_> {
        TriageSub {
            key: key(row),
            title: row["title"].as_str().unwrap_or(""),
            description: String::new(),
            stage,
            unassigned: row["assignee"].as_str().is_none_or(str::is_empty),
            mine: row["mine"] == true,
            unstarted,
        }
    }

    fn stories<'a>(conn: &Db, prs: &TicketPrs, rows: &[&'a Value]) -> Vec<TriageStory<'a>> {
        let candidates: Vec<&Value> = rows
            .iter()
            .copied()
            .filter(|head| {
                TriagePlan::is_candidate_head(
                    head["mine"] == true,
                    head["subtask"] == true,
                    Self::stage_of(head),
                )
            })
            .collect();
        if candidates.is_empty() {
            return Vec::new();
        }
        let steps = Ticket::with_steps(conn, rows);
        let Ok(claims) = TicketClaims::read(conn) else {
            return Vec::new();
        };
        let children = Children::of(rows);
        let nobody = |row: &Value| {
            let one = key(row);
            !steps.contains_key(one)
                && !claims.held(one)
                && Button { conn, key: one }.nobody(prs, prs.has_any(one))
        };
        let mut all = Vec::new();
        for head in candidates {
            let started = !nobody(head);
            let mut subs = Vec::new();
            let mut ok = true;
            let mut open_unstarted = 0usize;
            for one in children.under(key(head)) {
                let stage = Self::stage_of(one);
                let free = nobody(one);
                if !started && (stage == TriageStage::Progress || !free) {
                    ok = false;
                    break;
                }
                let unstarted = stage == TriageStage::Open && free;
                if unstarted {
                    open_unstarted += 1;
                }
                subs.push(Self::sub_snapshot(one, stage, unstarted));
            }
            if ok && (!started || open_unstarted >= 2) {
                all.push(TriageStory {
                    key: key(head),
                    title: head["title"].as_str().unwrap_or(""),
                    description: String::new(),
                    subs,
                    started,
                });
            }
        }
        all
    }

    fn kept(conn: &Db) -> Value {
        keep::Keep::on(conn)
            .serve_get(KEY)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| json!({}))
    }

    pub fn after(conn: &Db) -> HashMap<String, Vec<String>> {
        TriagePlan::after_map(&Self::kept(conn))
    }

    pub fn add_after(conn: &mut Db, key: &str, siblings: &[&str], now: i64) {
        let mut all = Self::kept(conn);
        let mut after: Vec<String> = all[key]["after"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| item.as_str().map(String::from))
            .collect();
        for sib in siblings {
            if !after.iter().any(|one| one == sib) {
                after.push((*sib).to_string());
            }
        }
        if !all[key].is_object() {
            all[key] = json!({});
        }
        all[key]["after"] = json!(after);
        all[key]["at"] = json!(clock::stamp(now));
        Self::put(conn, &all);
    }

    fn put(conn: &mut Db, answers: &Value) {
        keep::Keep::on(conn)
            .serve_put(KEY, &answers.to_string())
            .or_log("triage answers");
    }

    fn sort(
        parts: &TriageParts<'_>,
        story: &TriageStory<'_>,
        due: &[&TriageSub<'_>],
        pick: &prw_core::cli::pick::Pick,
    ) -> Result<(), Error> {
        let state_dir = parts.state_dir;
        let settings = Settings::of(state_dir);
        let cli = pick.cli;
        let rules = Instructions { state_dir }.for_triage(cli)?;
        let filing = Filing::of(state_dir).ok();
        let folder = filing
            .as_ref()
            .and_then(|tickets| tickets.existing(story.key));
        let reads: Vec<PathBuf> = folder.iter().cloned().collect();
        let folder_text = folder.as_ref().map(|dir| dir.display().to_string());
        let text = TriagePlan::prompt(story, due, &rules, folder_text.as_deref());
        let (mut raw_model, mut raw_effort) = settings.model_of(cli, "planning");
        if !pick.model.is_empty() {
            raw_model.clone_from(&pick.model);
        }
        if !pick.effort.is_empty() {
            raw_effort.clone_from(&pick.effort);
        }
        let flags =
            prw_core::cli::models::Models::of(cli, state_dir).flags(&raw_model, &raw_effort);
        let ask = SortAsk {
            story: story.key.to_string(),
            keys: due.iter().map(|one| one.key.to_string()).collect(),
            siblings: story.subs.iter().map(|one| one.key.to_string()).collect(),
        };
        let no_tools = reads.is_empty() && !rules.contains("the skill ");
        let turn = SortTurn {
            cli,
            prompt: text,
            folder: state_dir.turn_scratch(),
            reads,
            flags,
            no_tools,
        };
        parts.sorting.start(ask, turn).map_err(|why| Error::Io {
            step: "the sorting turn",
            why,
        })
    }

    fn sorted(conn: &mut Db, end: SortEnd, now: i64) -> Result<String, Error> {
        let SortEnd { ask, reply } = end;
        let reply = reply?;
        if reply.trim().is_empty() {
            return Err(Error::Refused(format!(
                "{}: the sorting turn gave no answer; it is asked again later",
                ask.story
            )));
        }
        let keys: Vec<&str> = ask.keys.iter().map(String::as_str).collect();
        let siblings: HashSet<&str> = ask.siblings.iter().map(String::as_str).collect();
        let answers = TriagePlan::parsed(&reply, &keys, &siblings);
        let mut all = Self::kept(conn);
        for (one, answer) in answers.as_object().into_iter().flatten() {
            all[one] = answer.clone();
            all[one]["at"] = json!(clock::stamp(now));
        }
        Self::put(conn, &all);
        let line = answers
            .as_object()
            .into_iter()
            .flatten()
            .map(|(one, answer)| TriagePlan::said(one, answer))
            .collect::<Vec<_>>()
            .join(", ");
        Ok(format!("{}: sorted its subtasks: {line}", ask.story))
    }

    fn assign(
        conn: &mut Db,
        prs: &TicketPrs,
        board: &dyn TicketBoard,
        data: &Value,
        now: i64,
    ) -> (Vec<String>, Option<String>) {
        let me: Option<prw_types::AccountId> = data["meId"].as_str().and_then(|id| id.parse().ok());
        let mut all = Self::kept(conn);
        let untouched = Self::stories(conn, prs, &read::all(data));
        let todo: Vec<TicketKey> = TriagePlan::assign_todo(&untouched, &all)
            .into_iter()
            .filter_map(|one| one.parse().ok())
            .collect();
        let (mut lines, mut failure) = (Vec::new(), None);
        if let Some(me) = me.as_ref() {
            for one in &todo {
                let done = board
                    .read_ticket(one, TicketScope::Assignee)
                    .and_then(|issue| {
                        if issue.assignee.is_none() {
                            board.assign_ticket(one, me)?;
                            lines.push(format!("{one}: assigned to you"));
                        }
                        Ok(())
                    });
                match done {
                    Ok(()) => all[one.as_str()]["assigned"] = json!(clock::stamp(now)),
                    Err(fail) => failure = failure.or(Some(format!("{one}: {fail}"))),
                }
            }
        }
        Self::put(conn, &all);
        (lines, failure)
    }

    #[cfg(test)]
    pub(crate) fn follow(
        parts: &TriageParts<'_>,
        conn: &mut Db,
        board: &dyn TicketBoard,
        data: &Value,
        now: i64,
    ) -> Vec<String> {
        let shelf = prw_pr::pictureshelf::PictureShelf::new();
        Self::follow_with(
            parts,
            conn,
            board,
            &TriageRead {
                data,
                now,
                shelf: &shelf,
            },
            true,
        )
    }

    pub fn follow_on(
        run: &crate::ticketrun::TicketRun<'_>,
        conn: &mut Db,
        board: &dyn TicketBoard,
        data: &Value,
        now: i64,
        shelf: &prw_pr::pictureshelf::PictureShelf,
    ) -> Vec<String> {
        let parts = TriageParts {
            state_dir: run.state_dir,
            claude: run.claude,
            notifier: run.notifier,
            sorting: run.sorting,
        };
        Self::follow_with(&parts, conn, board, &TriageRead { data, now, shelf }, true)
    }

    pub fn finish_on(
        run: &crate::ticketrun::TicketRun<'_>,
        conn: &mut Db,
        board: &dyn TicketBoard,
        data: &Value,
        now: i64,
    ) -> Vec<String> {
        let parts = TriageParts {
            state_dir: run.state_dir,
            claude: run.claude,
            notifier: run.notifier,
            sorting: run.sorting,
        };
        let shelf = prw_pr::pictureshelf::PictureShelf::new();
        let input = TriageRead {
            data,
            now,
            shelf: &shelf,
        };
        Self::follow_with(&parts, conn, board, &input, false)
    }

    fn start_next(
        parts: &TriageParts<'_>,
        conn: &mut Db,
        prs: &TicketPrs,
        input: &TriageRead<'_>,
    ) -> Result<(), Error> {
        let TriageParts {
            state_dir,
            claude,
            notifier,
            ..
        } = *parts;
        let pick =
            prw_core::cli::pick::Pick::for_state(state_dir, &Settings::of(state_dir), Kind::Plan);
        let Ok(active_pick) = prw_sessions::handover::Handover::before_start(
            conn,
            state_dir,
            pick,
            Kind::Plan,
            input.now,
            claude,
            notifier,
        ) else {
            return Ok(());
        };
        let rows = read::all(input.data);
        let answers = Self::kept(conn);
        let next = Self::stories(conn, prs, &rows)
            .into_iter()
            .find(|story| !TriagePlan::due_for(story, &answers).is_empty());
        let Some(mut story) = next else {
            return Ok(());
        };
        let desc = |k: &str| {
            rows.iter()
                .find(|row| key(row) == k)
                .map_or_else(String::new, |row| adf::plain(&row["descriptionDoc"]))
        };
        story.description = desc(story.key);
        for sub in &mut story.subs {
            sub.description = desc(sub.key);
        }
        let due = TriagePlan::due_for(&story, &answers);
        Self::sort(parts, &story, &due, &active_pick)
    }

    fn follow_with(
        parts: &TriageParts<'_>,
        conn: &mut Db,
        board: &dyn TicketBoard,
        input: &TriageRead<'_>,
        next_check: bool,
    ) -> Vec<String> {
        let TriageRead { data, now, shelf } = *input;
        let state_dir = parts.state_dir;
        let mut lines = Vec::new();
        let mut failure = None;
        let ended = parts.sorting.ended();
        let answered = ended.is_some();
        if let Some(end) = ended {
            match Self::sorted(conn, end, now) {
                Ok(line) => lines.push(line),
                Err(why) => failure = Some(why.to_string()),
            }
        }
        let prs = Unread::or_waits(
            TicketPrs::read_checked_on(conn, shelf).map_err(Unread::PullRequests),
            "sorting subtasks",
        );
        if let Some(prs) = &prs {
            if next_check && !parts.sorting.busy() {
                if let Err(why) = Self::start_next(parts, conn, prs, input) {
                    failure = failure.or(Some(why.to_string()));
                }
            }
            let (assigned, broke) = Self::assign(conn, prs, board, data, now);
            lines.extend(assigned);
            failure = failure.or(broke);
        }
        match failure {
            Some(why) => {
                let mut error = Report::new(SOURCE, "warning", WHAT);
                error.detail = Some(why.chars().take(200).collect());
                error.fix_hint = Some("My tickets sorts again at the next read of Jira.".into());
                error.send(state_dir);
            }
            None if prs.is_some() && (answered || !parts.sorting.busy()) => {
                prw_errors::Record::recovered(state_dir, SOURCE);
            }
            None => {}
        }
        for line in &lines {
            log::action(&format!("tickets: {line}"));
        }
        lines
    }

    pub fn words(conn: &Db, prs: &TicketPrs, data: &Value) -> HashMap<String, String> {
        let answers = Self::kept(conn);
        let rows = read::all(data);
        let word_rows: Vec<TriageWordRow<'_>> = rows
            .iter()
            .map(|row| TriageWordRow {
                key: key(row),
                unassigned: row["assignee"].as_str().is_none_or(str::is_empty),
            })
            .collect();
        let untouched = Self::stories(conn, prs, &rows);
        TriagePlan::words(&word_rows, &untouched, &answers)
    }
}

#[cfg(test)]
#[path = "tests/triage.rs"]
mod tests;

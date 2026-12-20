use crate::Error;
use prw_core::config::Settings;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;

use prw_core::cli::provider::Provider;
use prw_core::jira::adf;
use prw_core::log::{self, OrLog};
use prw_core::notifier::Notifier;
use prw_core::session::Kind;
use prw_core::ticketboard::{TicketBoard, TicketScope};
use prw_core::turn::Turn;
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
use crate::ticket::Ticket;
use crate::ticketclaims::TicketClaims;
use crate::Instructions;

const KEY: &str = "tickets-triage";
const SOURCE: &str = "tickets:triage";
const WHAT: &str = "My tickets' sorting of a story's subtasks failed";
const LIMIT: Duration = Duration::from_secs(180);

fn key(row: &Value) -> &str {
    row["key"].as_str().unwrap_or("")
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

    fn sub_snapshot(row: &Value, stage: TriageStage, nobody: bool) -> TriageSub<'_> {
        TriageSub {
            key: key(row),
            title: row["title"].as_str().unwrap_or(""),
            description: String::new(),
            stage,
            unassigned: row["assignee"].as_str().is_none_or(str::is_empty),
            nobody,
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
        let claims = TicketClaims::read(conn);
        let children = Children::of(rows);
        let nobody = |row: &Value| {
            let one = key(row);
            !steps.contains_key(one)
                && !claims.held(one)
                && Button { conn, key: one }.nobody(prs, prs.has_any(one))
        };
        let mut all = Vec::new();
        for head in candidates {
            if !nobody(head) {
                continue;
            }
            let mut subs = Vec::new();
            let mut ok = true;
            for one in children.under(key(head)) {
                let stage = Self::stage_of(one);
                if stage == TriageStage::Progress || !nobody(one) {
                    ok = false;
                    break;
                }
                subs.push(Self::sub_snapshot(one, stage, true));
            }
            if ok {
                all.push(TriageStory {
                    key: key(head),
                    title: head["title"].as_str().unwrap_or(""),
                    description: String::new(),
                    stage: Self::stage_of(head),
                    mine: true,
                    subtask: false,
                    nobody: true,
                    subs,
                });
            }
        }
        TriagePlan::untouched(all)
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

    fn put(conn: &mut Db, answers: &Value) {
        keep::Keep::on(conn)
            .serve_put(KEY, &answers.to_string())
            .or_log("triage answers");
    }

    fn sort(
        state_dir: &StateDir,
        conn: &mut Db,
        claude: &dyn Provider,
        story: &TriageStory<'_>,
        due: &[&TriageSub<'_>],
        pick: &prw_core::cli::pick::Pick,
        now: i64,
    ) -> Result<String, Error> {
        let settings = Settings::of(state_dir);
        let cli = pick.cli;
        let rules = Instructions { state_dir }.for_triage(cli)?;
        let filing = Filing::of(state_dir).ok();
        let folder = filing
            .as_ref()
            .and_then(|tickets| tickets.existing(story.key));
        let reads: Vec<PathBuf> = filing
            .iter()
            .map(|tickets| tickets.dir().to_path_buf())
            .collect();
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
        let reply = claude.turn(&Turn {
            cli,
            name: "PR Watch · sorting subtasks",
            prompt: &text,
            folder: state_dir,
            reads: &reads,
            flags: &flags,
            limit: LIMIT,
            no_tools: false,
        })?;
        if reply.trim().is_empty() {
            return Err(Error::Refused(format!(
                "{}: the sorting turn gave no answer; it is asked again later",
                story.key
            )));
        }
        let keys: Vec<&str> = due.iter().map(|one| one.key).collect();
        let siblings: HashSet<&str> = story.subs.iter().map(|one| one.key).collect();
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
        Ok(format!("{}: sorted its subtasks: {line}", story.key))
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
    pub fn follow(
        state_dir: &StateDir,
        conn: &mut Db,
        board: &dyn TicketBoard,
        claude: &dyn Provider,
        notifier: &dyn Notifier,
        data: &Value,
        now: i64,
    ) -> Vec<String> {
        let shelf = prw_pr::pictureshelf::PictureShelf::new();
        Self::follow_with(
            state_dir,
            conn,
            board,
            claude,
            notifier,
            &TriageRead {
                data,
                now,
                shelf: &shelf,
            },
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
        Self::follow_with(
            run.state_dir,
            conn,
            board,
            run.claude,
            run.notifier,
            &TriageRead { data, now, shelf },
        )
    }

    fn follow_with(
        state_dir: &StateDir,
        conn: &mut Db,
        board: &dyn TicketBoard,
        claude: &dyn Provider,
        notifier: &dyn Notifier,
        input: &TriageRead<'_>,
    ) -> Vec<String> {
        let TriageRead { data, now, shelf } = *input;
        let mut lines = Vec::new();
        let mut failure = None;
        let pick =
            prw_core::cli::pick::Pick::for_state(state_dir, &Settings::of(state_dir), Kind::Plan);
        let active = prw_sessions::handover::Handover::before_start(
            conn,
            state_dir,
            pick,
            Kind::Plan,
            now,
            claude,
            notifier,
        )
        .ok();
        let rows = read::all(data);
        let answers = Self::kept(conn);
        let mut prs = TicketPrs::read_on(conn, shelf);
        let next = active.and_then(|active_pick| {
            Self::stories(conn, &prs, &rows)
                .into_iter()
                .find_map(|story| {
                    let count = TriagePlan::due_subs(&story.subs, &answers).len();
                    (count > 0).then_some((story, active_pick.clone()))
                })
        });
        if let Some((mut story, active_pick)) = next {
            let desc = |k: &str| {
                rows.iter()
                    .find(|row| key(row) == k)
                    .map_or_else(String::new, |row| adf::plain(&row["descriptionDoc"]))
            };
            story.description = desc(story.key);
            for sub in &mut story.subs {
                sub.description = desc(sub.key);
            }
            let due = TriagePlan::due_subs(&story.subs, &answers);
            match Self::sort(state_dir, conn, claude, &story, &due, &active_pick, now) {
                Ok(line) => lines.push(line),
                Err(why) => failure = Some(why.to_string()),
            }
            prs = TicketPrs::read_on(conn, shelf);
        }
        let (assigned, broke) = Self::assign(conn, &prs, board, data, now);
        lines.extend(assigned);
        match failure.or(broke) {
            Some(why) => {
                let mut error = Report::new(SOURCE, "warning", WHAT);
                error.detail = Some(why.chars().take(200).collect());
                error.fix_hint = Some("My tickets sorts again at the next read of Jira.".into());
                error.send(state_dir);
            }
            None => prw_errors::Record::recovered(state_dir, SOURCE),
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

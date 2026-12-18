use crate::Error;
use prw_core::config::Settings;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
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
use crate::ticket::Ticket;
use crate::ticketclaims::TicketClaims;
use crate::Instructions;

const KEY: &str = "tickets-triage";
const SOURCE: &str = "tickets:triage";
const WHAT: &str = "My tickets' sorting of a story's subtasks failed";
const LIMIT: Duration = Duration::from_secs(180);
const SORTING: &str = "Sorting · yours or someone else's";
const UNSURE: &str = "Unsure if yours: assign it in Jira if it is";
const ASK: &str = "You sort the subtasks of {story}, a story of the person you work for that nobody has worked on.\n\n\
Story: {title}\n{description}\n\nSubtasks to sort:\n{due}\n\nAll its subtasks, for \"after\":\n{siblings}\n\n\
{folder}For each subtask to sort say whose work it is: \"you\" (the person you work for), \"other\" (someone else: name who \
in \"who\", such as devops or another team) or \"unsure\". Also say in \"after\" which of its subtasks it needs done \
first (a tests subtask after the code it tests); an empty list for none. Your team's rules for this come from the \
person's instructions below, never your own guess.\n\n{rules}\n\n\
Answer with JSON only: {\"KEY\": {\"for\": \"you|other|unsure\", \"who\": \"devops\", \"after\": [\"KEY\"]}}";

const FOLDER: &str = "Its ticket folder, the one place to read its notes: {dir}\n\n";

struct Story<'a> {
    head: &'a Value,
    subs: Vec<&'a Value>,
}

fn key(row: &Value) -> &str {
    row["key"].as_str().unwrap_or("")
}

fn due<'a>(story: &Story<'a>, answers: &Value) -> Vec<&'a Value> {
    story
        .subs
        .iter()
        .copied()
        .filter(|one| {
            !read::done(one)
                && one["assignee"].as_str().is_none_or(str::is_empty)
                && answers[key(one)].is_null()
        })
        .collect()
}

fn describe(row: &Value) -> String {
    format!(
        "- {}: {}\n  {}",
        key(row),
        row["title"].as_str().unwrap_or(""),
        adf::plain(&row["descriptionDoc"])
    )
}

fn prompt(story: &Story, due: &[&Value], rules: &str, folder: Option<&Path>) -> String {
    let folder = folder.map_or(String::new(), |dir| {
        FOLDER.replace("{dir}", &dir.display().to_string())
    });
    let siblings: Vec<String> = story
        .subs
        .iter()
        .map(|one| format!("- {}: {}", key(one), one["title"].as_str().unwrap_or("")))
        .collect();
    let due: Vec<String> = due.iter().map(|one| describe(one)).collect();
    ASK.replace("{story}", key(story.head))
        .replace("{title}", story.head["title"].as_str().unwrap_or(""))
        .replace("{description}", &adf::plain(&story.head["descriptionDoc"]))
        .replace("{due}", &due.join("\n"))
        .replace("{siblings}", &siblings.join("\n"))
        .replace("{rules}", rules)
        .replace("{folder}", &folder)
}

fn parsed(text: &str, keys: &[&str], siblings: &HashSet<&str>) -> Value {
    let said: Value = text
        .find('{')
        .zip(text.rfind('}'))
        .and_then(|(from, to)| serde_json::from_str(text.get(from..=to)?).ok())
        .unwrap_or(Value::Null);
    let mut found = serde_json::Map::new();
    for one in keys {
        let answer = &said[*one];
        let who = answer["who"].as_str().unwrap_or("").trim();
        let after: Vec<&str> = answer["after"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|other| other != one && siblings.contains(other))
            .collect();
        found.insert(
            one.to_string(),
            match answer["for"].as_str() {
                Some(whose @ ("you" | "other" | "unsure")) => {
                    json!({"for": whose, "who": who.chars().take(40).collect::<String>(), "after": after})
                }
                _ => json!({"for": "unsure", "who": "", "after": [], "why": "the answer did not say"}),
            },
        );
    }
    Value::Object(found)
}

fn said(key: &str, answer: &Value) -> String {
    let whose = match answer["for"].as_str() {
        Some("you") => "for you".to_string(),
        Some("other") => format!(
            "for {}",
            Some(answer["who"].as_str().unwrap_or(""))
                .filter(|who| !who.is_empty())
                .unwrap_or("someone else")
        ),
        _ => "unsure".into(),
    };
    format!("{key} {whose}")
}

pub struct Triage;

impl Triage {
    fn kept(conn: &Db) -> Value {
        keep::Keep::on(conn)
            .serve_get(KEY)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| json!({}))
    }

    pub fn after(conn: &Db) -> HashMap<String, Vec<String>> {
        Self::kept(conn)
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(key, one)| {
                let list: Vec<String> = one["after"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|one| one.as_str().map(String::from))
                    .collect();
                (!list.is_empty()).then(|| (key.clone(), list))
            })
            .collect()
    }

    fn put(conn: &mut Db, answers: &Value) {
        keep::Keep::on(conn)
            .serve_put(KEY, &answers.to_string())
            .or_log("triage answers");
    }

    fn untouched<'a>(conn: &Db, prs: &TicketPrs, rows: &[&'a Value]) -> Vec<Story<'a>> {
        let steps = Ticket::with_steps(conn, rows);
        let claims = TicketClaims::read(conn);
        let children = Children::of(rows);
        let nobody = |row: &Value| {
            let one = key(row);
            !steps.contains_key(one)
                && !claims.held(one)
                && Button { conn, key: one }.nobody(prs, prs.has_any(one))
        };
        rows.iter()
            .filter(|row| row["mine"] == true && row["subtask"] == false && !read::done(row))
            .map(|head| Story {
                head,
                subs: children.under(key(head)).to_vec(),
            })
            .filter(|story| {
                nobody(story.head)
                    && story
                        .subs
                        .iter()
                        .all(|one| nobody(one) && one["category"] != read::PROGRESS)
            })
            .collect()
    }

    fn sort(
        state_dir: &StateDir,
        conn: &mut Db,
        claude: &dyn Provider,
        story: &Story,
        due: &[&Value],
        pick: &prw_core::cli::pick::Pick,
        now: i64,
    ) -> Result<String, Error> {
        let settings = Settings::of(state_dir);
        let cli = pick.cli;
        let rules = Instructions { state_dir }.for_triage(cli)?;
        let filing = Filing::of(state_dir).ok();
        let folder = filing
            .as_ref()
            .and_then(|tickets| tickets.existing(key(story.head)));
        let reads: Vec<PathBuf> = filing
            .iter()
            .map(|tickets| tickets.dir().to_path_buf())
            .collect();
        let text = prompt(story, due, &rules, folder.as_deref());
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
                key(story.head)
            )));
        }
        let keys: Vec<&str> = due.iter().map(|one| key(one)).collect();
        let siblings: HashSet<&str> = story.subs.iter().map(|one| key(one)).collect();
        let answers = parsed(&reply, &keys, &siblings);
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
            .map(|(one, answer)| said(one, answer))
            .collect::<Vec<_>>()
            .join(", ");
        Ok(format!("{}: sorted its subtasks: {line}", key(story.head)))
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
        let todo: Vec<TicketKey> = Self::untouched(conn, prs, &read::all(data))
            .iter()
            .flat_map(|story| story.subs.iter())
            .map(|one| key(one))
            .filter(|one| all[*one]["for"] == "you" && all[*one]["assigned"].is_null())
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

    pub fn follow(
        state_dir: &StateDir,
        conn: &mut Db,
        board: &dyn TicketBoard,
        claude: &dyn Provider,
        notifier: &dyn Notifier,
        data: &Value,
        now: i64,
    ) -> Vec<String> {
        if std::env::var_os("TT_NO_TRIAGE").is_some() {
            return Vec::new();
        }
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
        let mut prs = TicketPrs::read(conn);
        let next = active.and_then(|active_pick| {
            Self::untouched(conn, &prs, &rows)
                .into_iter()
                .find_map(|story| {
                    let left = due(&story, &answers);
                    (!left.is_empty()).then_some((story, left, active_pick.clone()))
                })
        });
        if let Some((story, left, active_pick)) = next {
            match Self::sort(state_dir, conn, claude, &story, &left, &active_pick, now) {
                Ok(line) => lines.push(line),
                Err(why) => failure = Some(why.to_string()),
            }
            prs = TicketPrs::read(conn);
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
        let mut shown = HashMap::new();
        for row in rows
            .iter()
            .filter(|row| row["assignee"].as_str().is_none_or(str::is_empty))
        {
            let text = match (
                answers[key(row)]["for"].as_str(),
                answers[key(row)]["who"].as_str(),
            ) {
                (Some("other"), who) => format!(
                    "For {}",
                    who.filter(|who| !who.is_empty()).unwrap_or("someone else")
                ),
                (Some("unsure"), _) => UNSURE.to_string(),
                _ => continue,
            };
            shown.insert(key(row).to_string(), text);
        }
        for story in Self::untouched(conn, prs, &rows) {
            for one in due(&story, &answers) {
                shown.insert(key(one).to_string(), SORTING.to_string());
            }
        }
        shown
    }
}

#[cfg(test)]
#[path = "tests/triage.rs"]
mod tests;

//! A story of yours that nobody has worked on gets its open subtasks with no assignee sorted at once, after each read of
//! Jira, not at its Start (the maintainer, 2026-10-28: "if a ticket is on me, and it hasn't been worked on, assign
//! relevant subtask on me"). Untouched: no claim, step, session, PR or branch names the story or a subtask, and no
//! subtask is in progress. Each such subtask gets ONE answer from one `claude -p` turn, kept in `pr-watch.db`
//! (`tickets-triage`): "you", "other" (who: devops, another team) or "unsure", and the subtasks it needs first ("after").
//! Code acts on it: "you" is assigned to you (one Jira write, its status left alone), "other" shows as "For <who>",
//! "unsure" says so on its row. A subtask that has an assignee gets no turn and no write. Your team's rules come from
//! Your instructions, never from code. One story is asked per check, so a check stays short.
use crate::Error;
use prw_core::config::Settings;
use std::collections::{HashMap, HashSet};
use std::time::Duration;

use prw_core::jira::{adf, Jira};
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::turn::{self, Turn};
use prw_core::{clock, keep, log};
use prw_errors::Report;
use serde_json::{json, Value};

use crate::button::Button;
use crate::claims::Claims;
use crate::instructions::Instructions;
use crate::prs::Pr;
use crate::read;
use crate::ticket::Ticket;

const KEY: &str = "tickets-triage";
const SOURCE: &str = "tickets:triage";
const WHAT: &str = "My tickets' sorting of a story's subtasks failed";
const LIMIT: Duration = Duration::from_secs(180);
const SORTING: &str = "Sorting · yours or someone else's";
const UNSURE: &str = "Unsure if yours: assign it in Jira if it is";
const ASK: &str = "You sort the subtasks of {story}, a story of the person you work for that nobody has worked on.\n\n\
Story: {title}\n{description}\n\nSubtasks to sort:\n{due}\n\nAll its subtasks, for \"after\":\n{siblings}\n\n\
For each subtask to sort say whose work it is: \"you\" (the person you work for), \"other\" (someone else: name who \
in \"who\", such as devops or another team) or \"unsure\". Also say in \"after\" which of its subtasks it needs done \
first (a tests subtask after the code it tests); an empty list for none. Your team's rules for this come from the \
person's instructions below, never your own guess.\n\n{rules}\n\n\
Answer with JSON only: {\"KEY\": {\"for\": \"you|other|unsure\", \"who\": \"devops\", \"after\": [\"KEY\"]}}";

/// A story nobody has worked on, with all its subtasks, whoever's they are.
struct Story<'a> {
    head: &'a Value,
    subs: Vec<&'a Value>,
}

fn key(row: &Value) -> &str {
    row["key"].as_str().unwrap_or("")
}

/// The subtasks of `story` to sort: open, with no assignee and no answer yet.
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

fn prompt(story: &Story, due: &[&Value], rules: &str) -> String {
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
}

/// {key: {"for", "who", "after"}} of the JSON in `text`: a key missing, a bad "for" or text that does not read is
/// "unsure" with its "why"; "after" keeps the other subtasks' keys only.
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

/// The sorting of a story's subtasks, kept and acted on.
pub struct Triage;

impl Triage {
    /// The kept answers: {SUBTASK: {"for", "who", "after", "at", "why"?, "assigned"?}}.
    fn kept(conn: &Connection) -> Value {
        keep::Keep::on(conn)
            .serve_get(KEY)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| json!({}))
    }

    /// {SUBTASK: the siblings it needs done first}, from the sorting of its story ("after").
    pub fn after(conn: &Connection) -> HashMap<String, Vec<String>> {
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

    fn put(conn: &mut Connection, answers: &Value) {
        let _ = keep::Keep::on(conn).serve_put(KEY, &answers.to_string());
    }

    /// The stories of yours, open, that nobody has worked on: no step, claim, session, PR or branch on the story or one of
    /// its subtasks, and no subtask in progress.
    fn untouched<'a>(conn: &Connection, rows: &[&'a Value]) -> Vec<Story<'a>> {
        let steps = Ticket::with_steps(conn, rows);
        let nobody = |row: &Value| {
            let one = key(row);
            !steps.contains_key(one)
                && Claims::held(conn, one).is_none()
                && Button { conn, key: one }.nobody(Pr::has_any(conn, one))
        };
        rows.iter()
            .filter(|row| row["mine"] == true && row["subtask"] == false && !read::done(row))
            .map(|head| Story {
                head,
                subs: rows
                    .iter()
                    .copied()
                    .filter(|one| one["parent"]["key"] == head["key"])
                    .collect(),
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

    /// The one turn on `story`'s `due` subtasks: its answers kept and said; an error when the turn gave none.
    fn sort(
        state_dir: &StateDir,
        conn: &mut Connection,
        story: &Story,
        due: &[&Value],
        now: i64,
    ) -> Result<String, Error> {
        let rules = Instructions { state_dir }.for_triage()?;
        let text = prompt(story, due, &rules);
        let (model, effort) = Settings::of(state_dir).model_of("planning");
        let reply = turn::ask(&Turn {
            name: "PR Watch · sorting subtasks",
            prompt: &text,
            folder: state_dir,
            model: (&model, &effort),
            limit: LIMIT,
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

    /// Each "you" answer not assigned yet, of a story still untouched: assigned to you when Jira says nobody has it (one
    /// PUT), and kept as assigned either way. A call that fails keeps nothing: the next read tries again.
    fn assign(
        conn: &mut Connection,
        jira: &Jira,
        data: &Value,
        now: i64,
    ) -> (Vec<String>, Option<String>) {
        let me = data["meId"].as_str().unwrap_or("");
        let mut all = Self::kept(conn);
        let todo: Vec<String> = Self::untouched(conn, &read::all(data))
            .iter()
            .flat_map(|story| story.subs.iter())
            .map(|one| key(one))
            .filter(|one| all[*one]["for"] == "you" && all[*one]["assigned"].is_null())
            .map(String::from)
            .collect();
        let (mut lines, mut failure) = (Vec::new(), None);
        for one in todo.iter().filter(|_| !me.is_empty()) {
            let path = format!("/rest/api/3/issue/{one}");
            let done = jira
                .get(&format!("{path}?fields=assignee"))
                .and_then(|issue| {
                    if issue["fields"]["assignee"].is_null() {
                        jira.put(&format!("{path}/assignee"), &json!({"accountId": me}))?;
                        lines.push(format!("{one}: assigned to you"));
                    }
                    Ok(())
                });
            match done {
                Ok(()) => all[one.as_str()]["assigned"] = json!(clock::stamp(now)),
                Err(fail) => failure = failure.or(Some(format!("{one}: {fail}"))),
            }
        }
        Self::put(conn, &all);
        (lines, failure)
    }

    /// After a read of Jira: the next untouched story's subtasks to sort get their one turn (none while a limit of the
    /// Usage tab holds), then each "you" is assigned. Never raises: a failure goes to Errors until it works.
    pub fn follow(
        state_dir: &StateDir,
        conn: &mut Connection,
        jira: &Jira,
        data: &Value,
        now: i64,
    ) -> Vec<String> {
        let mut lines = Vec::new();
        let mut failure = None;
        let waiting = prw_sessions::usage::SessionUsage::held(conn, state_dir, Kind::Plan, now)
            .map_or(true, |held| held.is_some());
        let rows = read::all(data);
        let answers = Self::kept(conn);
        let next = if waiting {
            None
        } else {
            Self::untouched(conn, &rows).into_iter().find_map(|story| {
                let left = due(&story, &answers);
                (!left.is_empty()).then_some((story, left))
            })
        };
        if let Some((story, left)) = next {
            match Self::sort(state_dir, conn, &story, &left, now) {
                Ok(line) => lines.push(line),
                Err(why) => failure = Some(why.to_string()),
            }
        }
        let (assigned, broke) = Self::assign(conn, jira, data, now);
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

    /// {subtask: its row's words}: SORTING for those waiting for their turn, "For <who>" for another's, UNSURE.
    pub fn words(conn: &Connection, data: &Value) -> HashMap<String, String> {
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
        for story in Self::untouched(conn, &rows) {
            for one in due(&story, &answers) {
                shown.insert(key(one).to_string(), SORTING.to_string());
            }
        }
        shown
    }
}
